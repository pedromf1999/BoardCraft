//! Plays a script in the window: clicks, keys and pictures, without
//! touching the real mouse, keyboard or clipboard. For testing the window
//! as a person would use it: `boardcraft board.bcraft --play script.txt`.
//!
//! One step on each line; `#` starts a comment.
//!
//! ```text
//! click 400,300            also double, right, ctrl-click, shift-click
//! drag 400,300 600,300     with modifiers: alt-drag, shift-drag
//! key Ctrl+B
//! type Some words
//! run arrange.group
//! picture folder/after.png
//! ```

use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Context, Event, Modifiers, MouseWheelUnit, PointerButton, Pos2, RawInput, TouchPhase,
    Vec2, ViewportCommand, pos2, vec2,
};

use crate::app::App;
use crate::canvas::Tool;
use crate::commands;
use crate::window_picture;

/// The longest a script may wait for pictures to open.
const LONGEST_WAIT: Duration = Duration::from_secs(20);

pub struct Play {
    steps: VecDeque<Step>,
    size: Option<[f32; 2]>,
    /// Frames that nothing is asked in, so that the window catches up.
    pause: u32,
    is_sharp: bool,
    waiting: Option<Instant>,
    mouse: Pos2,
    held: Modifiers,
}

enum Step {
    Events(Vec<Event>, Modifiers),
    Run(String),
    /// Goes to a step of the tutorial, the first being 1.
    Tutorial(usize),
    Tool(String),
    Settings(String),
    Language(String),
    Theme(String),
    Autosave(f64),
    Drop(Vec<PathBuf>),
    Copied(String),
    CopiedFiles(Vec<PathBuf>),
    CopiedPicture(PathBuf),
    /// Ctrl+V, with what the window is told then.
    Paste,
    Music(String),
    Puck(Option<board_puck::Push>),
    Tip(board_pen::Tip),
    Wait(u32),
    Print,
    Save(PathBuf),
    Export(PathBuf),
    Picture(PathBuf),
    /// The same as it is right now, also while things are still opening.
    Glance(PathBuf),
    Close,
}

impl Play {
    pub fn new(script: PathBuf, size: Option<[f32; 2]>) -> Self {
        let text = std::fs::read_to_string(&script).unwrap_or_else(|error| {
            eprintln!("boardcraft: {}: {error}", script.display());
            String::new()
        });
        let mut play = Self {
            steps: VecDeque::new(),
            size,
            pause: 12,
            is_sharp: false,
            waiting: None,
            mouse: pos2(0.0, 0.0),
            held: Modifiers::NONE,
        };
        for line in text.lines() {
            let line = line.trim();
            if !line.is_empty() && !line.starts_with('#') && play.read(line).is_none() {
                eprintln!("boardcraft: this step makes no sense: {line}");
                std::process::exit(2);
            }
        }
        play.steps.push_back(Step::Close);
        play
    }

    fn read(&mut self, line: &str) -> Option<()> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        let mut modifiers = Modifiers::NONE;
        let mut word = word;
        while let Some((name, after)) = word.split_once('-') {
            modifiers = modifiers.plus(match name {
                "ctrl" => Modifiers::COMMAND.plus(Modifiers::CTRL),
                "shift" => Modifiers::SHIFT,
                "alt" => Modifiers::ALT,
                _ => return None,
            });
            word = after;
        }
        let places: Option<Vec<Pos2>> = rest.split_whitespace().map(place).collect();
        match word {
            "move" => self.go(*places?.first()?, modifiers),
            "click" | "double" | "triple" | "right" => {
                self.go(*places?.first()?, modifiers);
                let button = if word == "right" {
                    PointerButton::Secondary
                } else {
                    PointerButton::Primary
                };
                let times = match word {
                    "double" => 2,
                    "triple" => 3,
                    _ => 1,
                };
                for _ in 0..times {
                    self.button(button, true, modifiers);
                    self.button(button, false, modifiers);
                }
            }
            "drag" | "pull" => {
                let places = places?;
                let button = if word == "pull" {
                    PointerButton::Middle
                } else {
                    PointerButton::Primary
                };
                self.go(*places.first()?, modifiers);
                self.button(button, true, modifiers);
                for pair in places.windows(2) {
                    for step in 1..=8 {
                        self.go(pair[0].lerp(pair[1], step as f32 / 8.0), modifiers);
                    }
                }
                self.button(button, false, modifiers);
            }
            "press" => {
                self.go(*places?.first()?, modifiers);
                self.button(PointerButton::Primary, true, modifiers);
            }
            "release" => self.button(PointerButton::Primary, false, modifiers),
            "wheel" => {
                let event = Event::MouseWheel {
                    unit: MouseWheelUnit::Line,
                    delta: vec2(0.0, rest.parse().ok()?),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers,
                };
                self.steps.push_back(Step::Events(vec![event], modifiers));
                self.steps.push_back(Step::Wait(30));
            }
            "key" => {
                let keys = commands::read_keys(rest)?;
                let mut modifiers = keys.modifiers;
                modifiers.ctrl |= modifiers.command;
                let key = |pressed| Event::Key {
                    key: keys.logical_key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                };
                let first = match (keys.logical_key, modifiers.command) {
                    (egui::Key::C, true) => Event::Copy,
                    (egui::Key::X, true) => Event::Cut,
                    _ => key(true),
                };
                if (keys.logical_key, modifiers.command) == (egui::Key::V, true) {
                    self.steps.push_back(Step::Paste);
                    self.steps
                        .push_back(Step::Events(vec![key(false)], modifiers));
                    return Some(());
                }
                let mut events = vec![first];
                // As Windows does, a key that writes also tells its letter.
                let name = keys.logical_key.symbol_or_name();
                if name.len() == 1 && !modifiers.command && !modifiers.alt {
                    let letter = if modifiers.shift {
                        name.to_owned()
                    } else {
                        name.to_lowercase()
                    };
                    events.push(Event::Text(letter));
                }
                self.steps.push_back(Step::Events(events, modifiers));
                self.steps
                    .push_back(Step::Events(vec![key(false)], modifiers));
            }
            "type" => {
                for letter in rest.chars() {
                    let event = Event::Text(letter.to_string());
                    self.steps
                        .push_back(Step::Events(vec![event], Modifiers::NONE));
                }
            }
            "tutorial" => {
                let step = rest.parse().unwrap_or(1);
                self.steps.push_back(Step::Tutorial(step));
            }
            "run" => self.steps.push_back(Step::Run(rest.to_owned())),
            "tool" => self.steps.push_back(Step::Tool(rest.to_owned())),
            "drop" => {
                let files = rest.split(" | ").map(PathBuf::from).collect();
                self.steps.push_back(Step::Drop(files));
            }
            // Words to paste, or those of a web page when they start with `<`.
            "copied" => self.steps.push_back(Step::Copied(rest.to_owned())),
            // Files as they are copied in a folder, or the picture in one.
            "copiedfiles" => {
                let files = rest.split(" | ").map(PathBuf::from).collect();
                self.steps.push_back(Step::CopiedFiles(files));
            }
            "copiedpicture" => self.steps.push_back(Step::CopiedPicture(rest.into())),
            "theme" => self.steps.push_back(Step::Theme(rest.to_owned())),
            // Saves by itself after this many seconds.
            "autosave" => self.steps.push_back(Step::Autosave(rest.parse().ok()?)),
            // Opens a part of the settings, or closes them.
            "settings" => self.steps.push_back(Step::Settings(rest.to_owned())),
            "language" => self.steps.push_back(Step::Language(rest.to_owned())),
            // `playing Title | Artist`, also paused, bare or nothing.
            "music" => self.steps.push_back(Step::Music(rest.to_owned())),
            // How a 3D mouse is pushed: `right back down`, or nothing.
            "puck" => {
                let axes: Result<Vec<f64>, _> = rest.split_whitespace().map(str::parse).collect();
                let push = match axes.ok()?[..] {
                    [] => None,
                    [right, back, down] => Some(board_puck::Push { right, back, down }),
                    _ => return None,
                };
                self.steps.push_back(Step::Puck(push));
            }
            // A touch, from place to place: `finger 9,9 50,9`. A pen says how
            // hard it presses first: `pen 0.8 9,9 50,9`, or `0.1..0.9` for more
            // and more.
            "finger" => self.touch(board_pen::Tip::Finger, 0.5, &places?),
            "pen" | "penbutton" | "eraser" => {
                let (force, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                let places: Option<Vec<Pos2>> = rest.split_whitespace().map(place).collect();
                let tip = match word {
                    "pen" => board_pen::Tip::Pen,
                    "penbutton" => board_pen::Tip::PenWithButton,
                    _ => board_pen::Tip::Eraser,
                };
                let (from, to) = force.split_once("..").unwrap_or((force, force));
                self.press(tip, [from.parse().ok()?, to.parse().ok()?], &places?);
            }
            // A finger that stays down for a second.
            "hold" => {
                let at = *places?.first()?;
                self.steps.push_back(Step::Tip(board_pen::Tip::Finger));
                self.finger(1, TouchPhase::Start, at, 0.5);
                self.steps.push_back(Step::Wait(150));
                self.finger(1, TouchPhase::End, at, 0.5);
            }
            // Two fingers, from two places to two others.
            "pinch" => {
                let [a, b, c, d] = places?[..] else {
                    return None;
                };
                self.steps.push_back(Step::Tip(board_pen::Tip::Finger));
                self.finger(1, TouchPhase::Start, a, 0.5);
                self.finger(2, TouchPhase::Start, b, 0.5);
                for step in 1..=10 {
                    let part = step as f32 / 10.0;
                    self.finger(1, TouchPhase::Move, a.lerp(c, part), 0.5);
                    self.finger(2, TouchPhase::Move, b.lerp(d, part), 0.5);
                }
                self.finger(1, TouchPhase::End, c, 0.5);
                self.finger(2, TouchPhase::End, d, 0.5);
            }
            // Down and up apart, to do something in between: `holdkey Space`.
            "holdkey" | "letkey" => {
                let keys = commands::read_keys(rest)?;
                let event = Event::Key {
                    key: keys.logical_key,
                    physical_key: None,
                    pressed: word == "holdkey",
                    repeat: false,
                    modifiers: keys.modifiers,
                };
                self.steps
                    .push_back(Step::Events(vec![event], keys.modifiers));
            }
            "wait" => self.steps.push_back(Step::Wait(rest.parse().ok()?)),
            "print" => self.steps.push_back(Step::Print),
            "export" => self.steps.push_back(Step::Export(rest.into())),
            "save" => self.steps.push_back(Step::Save(rest.into())),
            "picture" => self.steps.push_back(Step::Picture(rest.into())),
            "glance" => self.steps.push_back(Step::Glance(rest.into())),
            _ => return None,
        }
        Some(())
    }

    fn touch(&mut self, tip: board_pen::Tip, force: f32, places: &[Pos2]) {
        self.press(tip, [force; 2], places);
    }

    fn press(&mut self, tip: board_pen::Tip, [soft, hard]: [f32; 2], places: &[Pos2]) {
        let (Some(first), Some(last)) = (places.first(), places.last()) else {
            return;
        };
        self.steps.push_back(Step::Tip(tip));
        self.finger(1, TouchPhase::Start, *first, soft);
        let count = (places.len() - 1) as f32 * 8.0;
        for (pair, places) in places.windows(2).enumerate() {
            for step in 1..=8 {
                let at = places[0].lerp(places[1], step as f32 / 8.0);
                let force = soft + (hard - soft) * (pair * 8 + step) as f32 / count;
                self.finger(1, TouchPhase::Move, at, force);
            }
        }
        self.finger(1, TouchPhase::End, *last, 0.0);
    }

    /// The events the window library makes of a touch: the first finger is
    /// a mouse as well, that is gone when it goes up.
    fn finger(&mut self, id: u64, phase: TouchPhase, pos: Pos2, force: f32) {
        let mut events = vec![Event::Touch {
            device_id: egui::TouchDeviceId(1),
            id: egui::TouchId(id),
            phase,
            pos,
            force: Some(force),
        }];
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        if id == 1 {
            match phase {
                TouchPhase::Start => events.extend([Event::PointerMoved(pos), button(true)]),
                TouchPhase::Move => events.push(Event::PointerMoved(pos)),
                TouchPhase::End => events.extend([button(false), Event::PointerGone]),
                TouchPhase::Cancel => events.push(Event::PointerGone),
            }
        }
        self.steps.push_back(Step::Events(events, Modifiers::NONE));
    }

    fn go(&mut self, to: Pos2, modifiers: Modifiers) {
        self.mouse = to;
        let events = vec![Event::PointerMoved(to)];
        self.steps.push_back(Step::Events(events, modifiers));
    }

    fn button(&mut self, button: PointerButton, pressed: bool, modifiers: Modifiers) {
        let events = vec![Event::PointerButton {
            pos: self.mouse,
            button,
            pressed,
            modifiers,
        }];
        self.steps.push_back(Step::Events(events, modifiers));
    }

    /// Puts the next step into the input of a frame, instead of anything
    /// the real mouse and keyboard did.
    pub fn feed(&mut self, app: &mut App, ctx: &Context, input: &mut RawInput) {
        input.events.clear();
        input.focused = true;
        input.events.insert(0, Event::ModifiersChanged(self.held));
        if self.pause > 0 {
            self.pause -= 1;
            return;
        }
        let needs_all = matches!(
            self.steps.front(),
            Some(Step::Picture(_) | Step::Close | Step::Print)
        );
        if !self.is_sharp && needs_all {
            let since = *self.waiting.get_or_insert_with(Instant::now);
            if since.elapsed() < LONGEST_WAIT {
                return;
            }
        }
        self.waiting = None;
        match self.steps.pop_front() {
            Some(Step::Events(mut events, modifiers)) => {
                // The script counts pixels, as the pictures it takes do.
                for event in &mut events {
                    if let Event::PointerMoved(pos)
                    | Event::PointerButton { pos, .. }
                    | Event::Touch { pos, .. } = event
                    {
                        *pos = (pos.to_vec2() / ctx.pixels_per_point()).to_pos2();
                    }
                }
                self.held = modifiers;
                input.events[0] = Event::ModifiersChanged(modifiers);
                input.events.extend(events);
            }
            Some(Step::Tutorial(step)) => {
                if let Some(tutorial) = &mut app.tutorial {
                    tutorial.go(step.saturating_sub(1));
                }
            }
            Some(Step::Run(id)) => match commands::by_id(&id) {
                Some(command) => app.run(ctx, command),
                None => eprintln!("boardcraft: there is no command {id}"),
            },
            Some(Step::Tool(name)) => app.take_tool(&name),
            Some(Step::Settings(name)) => {
                let tab = crate::settings_window::Tab::ALL
                    .into_iter()
                    .find(|(_, other)| *other == name);
                app.panels.settings = tab.is_some();
                app.panels.settings_tab = tab.map(|(tab, _)| tab).unwrap_or_default();
            }
            Some(Step::Autosave(seconds)) => {
                app.settings.autosave = true;
                app.settings.autosave_minutes = seconds / 60.0;
            }
            Some(Step::Theme(name)) => {
                if let Some(theme) = crate::settings::Theme::named(&name) {
                    app.settings.use_theme(theme);
                }
            }
            Some(Step::Language(id)) => {
                app.settings.language = id;
                app.speak(ctx);
            }
            Some(Step::Drop(files)) => {
                // As Windows does it: the mouse says where it is afterwards.
                for file in files {
                    input.dropped_files.push(std::sync::Arc::new(Dropped(file)));
                }
            }
            Some(Step::CopiedFiles(files)) => app.clipboard.pretend(files, None),
            Some(Step::CopiedPicture(file)) => {
                let bytes = std::fs::read(&file).unwrap_or_default();
                let picture = board_core::picture::open(&bytes, 0, 0, false);
                let whole = picture.and_then(|picture| picture.levels.into_iter().next());
                let image = whole.map(|whole| crate::clipboard::Image {
                    width: whole.size[0] as usize,
                    height: whole.size[1] as usize,
                    pixels: whole.pixels,
                });
                app.clipboard.pretend(Vec::new(), image);
            }
            Some(Step::Paste) => {
                self.held = Modifiers::COMMAND.plus(Modifiers::CTRL);
                input.events[0] = Event::ModifiersChanged(self.held);
                input.events.extend(app.clipboard.event());
            }
            Some(Step::Copied(words)) if words.starts_with('<') => {
                let text = board_core::text::Text::from_html(&words).to_plain();
                app.clipboard.set_words(&words, &text);
            }
            Some(Step::Copied(words)) => app.clipboard.set_text(&words),
            Some(Step::Music(what)) => app.pretend_music(&what),
            Some(Step::Tip(tip)) => app.touch.pretended = Some(tip),
            Some(Step::Puck(push)) => app.puck.pretended = push,
            Some(Step::Wait(frames)) => self.pause = frames,
            Some(Step::Print) => app.print_state(),
            Some(Step::Save(path)) => {
                app.save_to(ctx, &path, false);
            }
            Some(Step::Export(file)) => app.export_to(ctx, file),
            Some(Step::Picture(file) | Step::Glance(file)) => {
                // What was asked for in the last step has to be drawn first.
                window_picture::take(ctx, file, false);
                self.pause = 6;
            }
            Some(Step::Close) => ctx.send_viewport_cmd(ViewportCommand::Close),
            None => {}
        }
    }

    pub fn after_frame(&mut self, ctx: &Context, is_sharp: bool) {
        if let Some(size) = self.size.take() {
            let size = Vec2::from(size) / ctx.pixels_per_point();
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
        }
        self.is_sharp = is_sharp;
        ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint();
    }
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|error| error.to_string())
    }
}

fn place(text: &str) -> Option<Pos2> {
    let (x, y) = text.split_once(',')?;
    Some(pos2(x.parse().ok()?, y.parse().ok()?))
}

impl App {
    /// Takes a stamp in the hand: `check`, or `text:T.M` for one of words.
    fn take_tool(&mut self, name: &str) {
        let (kind, words) = name.split_once(':').unwrap_or((name, ""));
        self.tool = Tool::Stamp {
            kind: kind.to_owned(),
            words: words.to_owned(),
        };
    }

    /// Prints what is on the page and what is chosen, for a test to read.
    fn print_state(&self) {
        let editor = &self.doc.editor;
        println!("chosen {:?}", editor.selection());
        if let Some(session) = self.doc.sketch() {
            let sketch = &session.sketch;
            println!("tool {:?}, steps {:?}", self.hand.tool, sketch.next_steps());
            for (at, layer) in sketch.layers().iter().enumerate() {
                println!(
                    "{}{at} {:?} {:?} {:.2} on {:?}{}{}{}{}{}",
                    if at == sketch.active() { "*" } else { " " },
                    layer.name,
                    layer.blend,
                    layer.opacity,
                    layer.pixels.bounds(),
                    if layer.placed.is_some() {
                        " placed"
                    } else {
                        ""
                    },
                    if layer.is_hidden { " hidden" } else { "" },
                    if layer.is_locked { " locked" } else { "" },
                    if layer.keeps_alpha { " alpha" } else { "" },
                    if layer.clips { " clips" } else { "" },
                );
            }
            let choice = sketch.choice().and_then(board_sketch::Choice::bounds);
            println!("chosen part {choice:?}");
            println!("side {}", self.settings.side_width);
        }
        if let Some(sight) = &self.sight {
            let camera = sight.camera;
            println!(
                "seen from {:.1},{:.1} zoom {:.4}",
                camera.center.x, camera.center.y, camera.zoom
            );
        }
        for item in editor.board().items.values() {
            println!(
                "{} {} at {:.2},{:.2} scale {:.4} turn {:.2} {}",
                item.id,
                item.kind,
                item.position.x,
                item.position.y,
                item.scale,
                item.rotation,
                serde_json::Value::from(item.data.clone())
            );
        }
        println!("--");
    }
}
