//! Pictures of the board that are not the window: the small one in the
//! file, and those that are exported.

use std::path::PathBuf;
use std::sync::mpsc::channel;

use board_core::picture;
use board_render::Camera;
use eframe::egui::{self, Context, Id, LayerId, Order, Painter, Rect, Vec2, pos2, vec2};
use eframe::egui_wgpu::ScreenDescriptor;
use eframe::wgpu;

use crate::app::App;
use crate::canvas::color32;
use crate::document::{everything, file_name};
use crate::language::{fill, tl};

/// The longest side of the picture in the file, in pixels.
const THUMBNAIL: f32 = 320.0;
/// It is painted this many times larger and then made smaller. Painted at its
/// size, the words of notes would be too small to be letters.
const FINER: f32 = 3.0;
/// The longest side of an exported picture.
const LONGEST: f64 = 8192.0;

/// An export that waits for its pictures to be opened large enough.
pub struct Export {
    file: PathBuf,
    camera: Camera,
    /// In pixels.
    size: [u32; 2],
    frames: u32,
}

impl App {
    /// The board as it is seen now, as a small PNG in letters.
    pub fn thumbnail(&mut self, ctx: &Context) -> Option<String> {
        use base64::Engine;
        if let Some(session) = self.doc.session() {
            let (size, pixels) = session.sketch.picture(false);
            let image = image::RgbaImage::from_raw(size[0], size[1], pixels)?;
            let part = THUMBNAIL / size[0].max(size[1]) as f32;
            let size = size.map(|side| (side as f32 * part).round().max(1.0) as u32);
            let image = image::imageops::thumbnail(&image, size[0], size[1]);
            let file = picture::as_png(&image, size)?;
            return Some(base64::engine::general_purpose::STANDARD.encode(file));
        }
        let sight = self.sight?;
        let pixels = ctx.pixels_per_point();
        let area = sight.area.size();
        let part = FINER * THUMBNAIL / area.max_elem().max(1.0);
        let size = [area.x * part, area.y * part].map(|side| (side.round() as u32).max(1));
        let camera = Camera {
            center: sight.camera.center,
            zoom: sight.camera.zoom * f64::from(part / pixels),
        };
        let image = self.snapshot(ctx, camera, size)?;
        let image = image::RgbaImage::from_raw(size[0], size[1], image)?;
        let size = size.map(|side| (side as f32 / FINER).round().max(1.0) as u32);
        let image = image::imageops::thumbnail(&image, size[0], size[1]);
        let file = picture::as_png(&image, size)?;
        Some(base64::engine::general_purpose::STANDARD.encode(file))
    }

    pub fn export(&mut self, ctx: &Context) {
        self.doc.editor.select(Vec::new());
        let name = self
            .doc
            .path
            .as_ref()
            .map(|path| file_name(&path.with_extension("png")));
        if self.is_alone {
            // Nobody is there to answer.
            return;
        }
        let mut dialog = rfd::FileDialog::new().add_filter(tl("PNG picture"), &["png"]);
        if !self.doc.is_sketch() {
            dialog = dialog.add_filter(tl("SVG drawing"), &["svg"]);
        }
        dialog = dialog.set_file_name(name.unwrap_or_else(|| "Board.png".to_owned()));
        if let Some(folder) = self.doc.path.as_deref().and_then(std::path::Path::parent) {
            dialog = dialog.set_directory(folder);
        }
        if let Some(file) = dialog.save_file() {
            self.export_to(ctx, file);
        }
    }

    pub fn export_to(&mut self, ctx: &Context, mut file: PathBuf) {
        if self.doc.is_sketch() {
            self.export_sketch(&file.with_extension("png"));
            return;
        }
        let scene = self.doc.scene(ctx);
        let Some(bounds) = scene.bounds else {
            self.say(tl("There is nothing to export on this page."));
            return;
        };
        if file
            .extension()
            .is_some_and(|ending| ending.eq_ignore_ascii_case("svg"))
        {
            let svg = board_core::svg::write(&scene, self.settings.canvas);
            let result = std::fs::write(&file, svg);
            self.say(&match result {
                Ok(()) => fill("Exported {name}.", &[("name", &file_name(&file))]),
                Err(error) => fill(
                    "It could not be written: {error}",
                    &[("error", &error.to_string())],
                ),
            });
            return;
        }
        if file
            .extension()
            .is_none_or(|ending| !ending.eq_ignore_ascii_case("png"))
        {
            file.set_extension("png");
        }
        let most = f64::from(self.render.device.limits().max_texture_dimension_2d).min(LONGEST);
        let longest = bounds.width().max(bounds.height());
        let part = most / longest;
        let size = [bounds.width(), bounds.height()];
        let size = size.map(|side| ((side * part).round() as u32).max(16));
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0] as f32, size[1] as f32));
        let mut camera = everything(&scene, area);
        camera.zoom /= f64::from(ctx.pixels_per_point());
        self.exporting = Some(Export {
            file,
            camera,
            size,
            frames: 0,
        });
        self.say(tl("Exporting…"));
    }

    /// Paints the exported picture out of sight in every frame until all of
    /// it is sharp, and then writes it.
    pub fn keep_exporting(&mut self, ctx: &Context) {
        let Some(mut export) = self.exporting.take() else {
            return;
        };
        ctx.request_repaint();
        let is_ready = export.frames > 1 && self.doc.painter.is_sharp();
        export.frames += 1;
        if !is_ready {
            // Painting asks for the pictures at this size.
            self.shapes_of(ctx, export.camera, export.size);
            self.exporting = Some(export);
            return;
        }
        let file = self
            .snapshot(ctx, export.camera, export.size)
            .and_then(|image| picture::as_png(&image, export.size));
        let result = match file {
            Some(bytes) => std::fs::write(&export.file, bytes).map_err(|error| error.to_string()),
            None => Err(tl("the graphics card could not draw it").to_owned()),
        };
        self.say(&match result {
            Ok(()) => fill("Exported {name}.", &[("name", &file_name(&export.file))]),
            Err(error) => fill(
                "It could not be exported: {error}.",
                &[("error", &error.to_string())],
            ),
        });
    }

    /// Everything on the page as shapes, taken away again before the window
    /// would show them.
    fn shapes_of(
        &mut self,
        ctx: &Context,
        camera: Camera,
        size: [u32; 2],
    ) -> Vec<egui::epaint::ClippedShape> {
        let pixels = ctx.pixels_per_point();
        let area = Rect::from_min_size(
            pos2(0.0, 0.0),
            Vec2::new(size[0] as f32, size[1] as f32) / pixels,
        );
        let layer = LayerId::new(Order::Background, Id::unique("snapshot"));
        let painter = Painter::new(ctx.clone(), layer, area);
        painter.rect_filled(area, 0.0, color32(self.settings.canvas));
        let scene = self.doc.scene(ctx);
        for node in &scene.nodes {
            let to_screen = camera.to_screen(&node.to_board);
            self.doc.painter.paint_node(&painter, node, &to_screen);
        }
        ctx.graphics_mut(|graphics| {
            let list = std::mem::take(graphics.entry(layer));
            list.all_entries().cloned().collect()
        })
    }

    /// The page as pixels: red, green, blue and opacity.
    fn snapshot(&mut self, ctx: &Context, camera: Camera, size: [u32; 2]) -> Option<Vec<u8>> {
        let shapes = self.shapes_of(ctx, camera, size);
        let pixels_per_point = ctx.pixels_per_point();
        let jobs = ctx.tessellate(shapes, pixels_per_point);
        let screen = ScreenDescriptor {
            size_in_pixels: size,
            pixels_per_point,
        };
        let render = &self.render;
        let (device, queue) = (&render.device, &render.queue);
        // Letters of a size that was not shown yet are not on the graphics
        // card: the window hands them over at the end of the frame.
        let letters = ctx.fonts(|fonts| fonts.image());
        let letters = egui::epaint::ImageDelta::full(letters, egui::TextureOptions::LINEAR);
        render
            .renderer
            .write()
            .update_texture(device, queue, egui::TextureId::default(), &letters);
        let extent = wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("board snapshot"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: render.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        // Rows in a buffer have to be a multiple of 256 bytes.
        let row = (size[0] * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("board snapshot"),
            size: u64::from(row) * u64::from(size[1]),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut commands = {
            let mut renderer = render.renderer.write();
            let commands = renderer.update_buffers(device, queue, &mut encoder, &jobs, &screen);
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("board snapshot"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            renderer.render(&mut pass, &jobs, &screen);
            commands
        };
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        commands.push(encoder.finish());
        queue.submit(commands);
        let (sender, is_done) = channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        is_done.recv().ok()?.ok()?;
        let is_blue_first = matches!(
            render.target_format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let data = buffer.slice(..).get_mapped_range().ok()?;
        let mut image = Vec::with_capacity(size[0] as usize * size[1] as usize * 4);
        for line in data.chunks_exact(row as usize) {
            for pixel in line[..size[0] as usize * 4].as_chunks::<4>().0 {
                let [a, b, c, _] = *pixel;
                let [red, blue] = if is_blue_first { [c, a] } else { [a, c] };
                image.extend([red, b, blue, 255]);
            }
        }
        Some(image)
    }
}
