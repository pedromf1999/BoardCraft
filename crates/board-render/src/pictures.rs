//! The pictures on the graphics card.
//!
//! In memory they stay compressed, as they are in the file. Each has a small
//! copy on the card, and a larger one only while it is seen that large.
//! Opening happens in the background, so the window never waits for it.

use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use board_core::picture::{self, Pyramid};
use egui::{Context, TextureId};
use egui_wgpu::{RenderState, wgpu};

/// The longest side of the small copy every picture keeps.
const SMALL: u32 = 256;
/// The longest side a texture may have on any graphics card.
const LARGEST: u32 = 8192;
/// How long a large copy stays after it was last needed.
const KEEP: Duration = Duration::from_secs(30);
/// The most pixels being opened at once, counting whole pictures. A single
/// larger picture is still opened, on its own.
const PIXELS_AT_ONCE: u64 = 80_000_000;

/// A picture on the board: the element's id, and which of its pictures.
pub(crate) type Id = (i64, Part);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Part {
    /// The picture itself, one page of it, in colour or in grey.
    Page { page: u32, grayscale: bool },
    /// The icon of the website it came from.
    Icon,
}

/// A picture, and how many times to halve it.
type Key = (Id, u32);

pub(crate) struct Request<'a> {
    pub id: Id,
    pub file: &'a Arc<[u8]>,
    /// How it is seen, or `None` when it is out of sight.
    pub seen: Option<Seen>,
}

#[derive(Clone, Copy)]
pub(crate) struct Seen {
    /// Pixels on the screen for each pixel of the picture.
    pub scale: f64,
    /// Its longest side on the screen.
    pub size: f64,
}

/// What to draw for a picture now.
pub(crate) enum Shown {
    Texture { id: TextureId, full_size: [u32; 2] },
    Opening,
    Broken,
}

pub(crate) struct Pictures {
    render: RenderState,
    entries: HashMap<Id, Entry>,
    wanted: Vec<Job>,
    done: Receiver<Done>,
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Entry {
    /// The picture's size, once its first bytes were read. `None` inside
    /// when they make no sense.
    size: Option<Option<[u32; 2]>>,
    /// Pixels for each unit of its size.
    detail: u32,
    small: Option<Copy>,
    large: Option<Copy>,
    broken: bool,
}

struct Copy {
    texture: TextureId,
    halvings: u32,
    needed: Instant,
}

struct Job {
    key: Key,
    file: Arc<[u8]>,
    pixels: u64,
    /// Larger is sooner.
    urgency: f64,
}

struct Done {
    key: Key,
    texture: Option<wgpu::Texture>,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
}

#[derive(Default)]
struct Queue {
    /// The most urgent one last.
    jobs: Vec<Job>,
    /// Taken by a thread, and not yet received back.
    taken: HashSet<Key>,
    pixels: u64,
    closed: bool,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Pictures {
    pub fn new(render: &RenderState, ctx: &Context) -> Self {
        let shared = Arc::new(Shared::default());
        let (sender, done) = channel();
        // One core is left for the window.
        let cores = thread::available_parallelism().map_or(2, usize::from);
        for _ in 0..(cores - 1).clamp(1, 8) {
            let (shared, sender) = (shared.clone(), sender.clone());
            let (render, ctx) = (render.clone(), ctx.clone());
            thread::spawn(move || work(&shared, &sender, &render, &ctx));
        }
        Self {
            render: render.clone(),
            entries: HashMap::new(),
            wanted: Vec::new(),
            done,
            shared,
        }
    }

    /// Takes in what was opened since the last frame, and lets go of large
    /// copies nobody has needed for a while. Call it before `show`.
    pub fn begin_frame(&mut self) {
        let received: Vec<Done> = self.done.try_iter().collect();
        if !received.is_empty() {
            let mut queue = self.shared.lock();
            for done in &received {
                queue.taken.remove(&done.key);
            }
        }
        for Done { key, texture } in received {
            self.receive(key, texture);
        }
        let old: Vec<TextureId> = self
            .entries
            .values_mut()
            .filter_map(|entry| Some(entry.large.take_if(|c| c.needed.elapsed() > KEEP)?.texture))
            .collect();
        self.free(old);
        self.wanted.clear();
    }

    fn receive(&mut self, (id, halvings): Key, texture: Option<wgpu::Texture>) {
        let entry = self.entries.entry(id).or_default();
        let Some(texture) = texture else {
            entry.broken = true;
            return;
        };
        let id = self
            .render
            .renderer
            .write()
            .register_native_texture_with_sampler_options(
                &self.render.device,
                &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                wgpu::SamplerDescriptor {
                    label: Some("board picture"),
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    ..Default::default()
                },
            );
        let copy = Copy {
            texture: id,
            halvings,
            needed: Instant::now(),
        };
        let is_small = entry
            .size
            .flatten()
            .is_some_and(|size| halvings >= small_halvings(size.map(|side| side * entry.detail)));
        let place = if is_small {
            &mut entry.small
        } else {
            &mut entry.large
        };
        let old = place.replace(copy);
        self.free(old.map(|copy| copy.texture));
    }

    fn free(&self, textures: impl IntoIterator<Item = TextureId>) {
        let mut textures = textures.into_iter().peekable();
        if textures.peek().is_some() {
            let mut renderer = self.render.renderer.write();
            for texture in textures {
                renderer.free_texture(&texture);
            }
        }
    }

    /// The best copy there is, asking for a better one when needed.
    pub fn show(&mut self, request: &Request<'_>) -> Shown {
        let entry = self.entries.entry(request.id).or_default();
        let size = *entry.size.get_or_insert_with(|| {
            entry.detail = picture::detail(request.file);
            picture::size_of(request.file, page_of(request.id).0)
        });
        let Some(size) = size.filter(|_| !entry.broken) else {
            return Shown::Broken;
        };
        let detail = entry.detail;
        let full_size = size;
        let size = size.map(|side| side * detail);
        let mut want = |halvings: u32, urgency: f64| {
            self.wanted.push(Job {
                key: (request.id, halvings),
                file: request.file.clone(),
                pixels: u64::from(size[0]) * u64::from(size[1]),
                urgency,
            });
        };
        let small = small_halvings(size);
        if entry.small.is_none() {
            // The largest on the screen first: that is where one looks.
            want(small, request.seen.map_or(0.0, |seen| 2.0 + seen.size));
        }
        if let Some(Seen { scale, .. }) = request.seen {
            let needed = halvings_for(scale / f64::from(detail)).max(least_halvings(size));
            if needed < small {
                match &mut entry.large {
                    Some(large) if large.halvings <= needed => large.needed = Instant::now(),
                    // Small copies come first: they are something to see.
                    _ => want(needed, 1.0),
                }
            }
        }
        match entry.large.as_ref().or(entry.small.as_ref()) {
            Some(copy) => Shown::Texture {
                id: copy.texture,
                full_size,
            },
            None => Shown::Opening,
        }
    }

    /// Hands what `show` asked for to the background.
    pub fn end_frame(&mut self) {
        self.wanted.sort_by(|a, b| {
            a.urgency
                .total_cmp(&b.urgency)
                .then(b.pixels.cmp(&a.pixels))
        });
        let mut queue = self.shared.lock();
        let taken = std::mem::take(&mut queue.taken);
        self.wanted.retain(|job| !taken.contains(&job.key));
        queue.taken = taken;
        std::mem::swap(&mut queue.jobs, &mut self.wanted);
        if !queue.jobs.is_empty() {
            self.shared.changed.notify_all();
        }
    }

    /// When `begin_frame` next has something to let go of, if nothing
    /// happens until then.
    pub fn next_release(&self) -> Option<Duration> {
        self.entries
            .values()
            .filter_map(|entry| Some(KEEP.saturating_sub(entry.large.as_ref()?.needed.elapsed())))
            .min()
    }

    /// Nothing is being opened, or waiting to be.
    pub fn is_idle(&self) -> bool {
        let queue = self.shared.lock();
        queue.jobs.is_empty() && queue.taken.is_empty()
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.changed.notify_all();
        let textures: Vec<TextureId> = self
            .entries
            .values()
            .flat_map(|entry| [&entry.small, &entry.large])
            .flatten()
            .map(|copy| copy.texture)
            .collect();
        self.free(textures);
    }
}

/// The page to open, and whether in grey.
fn page_of((_, part): Id) -> (u32, bool) {
    match part {
        Part::Page { page, grayscale } => (page, grayscale),
        Part::Icon => (0, false),
    }
}

/// Halvings until the longest side fits in `limit`.
fn halvings_to_fit(size: [u32; 2], limit: u32) -> u32 {
    let longest = size[0].max(size[1]);
    (0..32).find(|times| longest >> times <= limit).unwrap_or(0)
}

fn small_halvings(size: [u32; 2]) -> u32 {
    halvings_to_fit(size, SMALL)
}

fn least_halvings(size: [u32; 2]) -> u32 {
    halvings_to_fit(size, LARGEST)
}

/// Halvings that still leave a pixel of the picture for each on the screen.
fn halvings_for(scale: f64) -> u32 {
    if scale >= 1.0 {
        0
    } else {
        (1.0 / scale).log2().floor().min(31.0) as u32
    }
}

fn work(shared: &Shared, sender: &Sender<Done>, render: &RenderState, ctx: &Context) {
    while let Some(job) = next_job(shared) {
        // A file that upsets the decoder is a broken picture, and must not
        // stop the others from opening.
        let texture = catch_unwind(AssertUnwindSafe(|| {
            let (page, grayscale) = page_of(job.key.0);
            let pyramid = picture::open(&job.file, page, job.key.1, grayscale)?;
            Some(upload(render, &pyramid))
        }))
        .unwrap_or(None);
        shared.lock().pixels -= job.pixels;
        shared.changed.notify_all();
        let done = Done {
            key: job.key,
            texture,
        };
        if sender.send(done).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

fn next_job(shared: &Shared) -> Option<Job> {
    let mut queue = shared.lock();
    loop {
        if queue.closed {
            return None;
        }
        let room = PIXELS_AT_ONCE.saturating_sub(queue.pixels);
        let alone = queue.pixels == 0;
        let next = queue
            .jobs
            .iter()
            .rposition(|job| alone || job.pixels <= room);
        if let Some(at) = next {
            let job = queue.jobs.remove(at);
            queue.taken.insert(job.key);
            queue.pixels += job.pixels;
            return Some(job);
        }
        queue = shared
            .changed
            .wait(queue)
            .unwrap_or_else(PoisonError::into_inner);
    }
}

fn upload(render: &RenderState, pyramid: &Pyramid) -> wgpu::Texture {
    let extent = |[width, height]: [u32; 2]| wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = render.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("board picture"),
        size: extent(pyramid.levels[0].size),
        mip_level_count: pyramid.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // What egui expects of a texture that is not its own.
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (mip_level, level) in (0..).zip(&pyramid.levels) {
        render.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &level.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(level.size[0] * 4),
                rows_per_image: None,
            },
            extent(level.size),
        );
    }
    texture
}
