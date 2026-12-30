//! The layers of a sketch, at the side.

use std::collections::HashMap;

use board_core::board::Color;
use board_sketch::{Blend, Layer, Pixels, Sketch};
use eframe::egui::{
    self, Color32, ColorImage, FontId, Key, Rect, RichText, ScrollArea, Sense, Slider, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};

use crate::app::App;
use crate::commands::Command;
use crate::icons::{self, Icon};
use crate::language::{fill, tl};
use crate::theme;
use crate::widgets::{Picked, color_button, icon_button};

const ROW: f32 = 42.0;
/// How large the small pictures of the layers are, at most.
const SMALL: [f32; 2] = [46.0, 34.0];

/// What the panel remembers.
#[derive(Default)]
pub struct State {
    /// The layer whose name is being written, and the name.
    naming: Option<(u64, String)>,
    is_new_name: bool,
    small: HashMap<u64, (Pixels, TextureHandle)>,
}

/// A layer that is dragged to another place.
struct Dragged(u64);

type Change = Box<dyn FnOnce(&mut Sketch)>;

/// A layer's name as it shows. In the file, those that nobody named are
/// `Layer 1` in every language.
fn layer_name(name: &str) -> String {
    match name.strip_prefix("Layer ") {
        Some(count) if count.parse::<u32>().is_ok() => fill("Layer {count}", &[("count", count)]),
        _ => name.to_owned(),
    }
}

fn blend_name(blend: Blend) -> &'static str {
    match blend {
        Blend::Normal => tl("Normal"),
        Blend::Darken => tl("Darken"),
        Blend::Multiply => tl("Multiply"),
        Blend::ColorBurn => tl("Colour Burn"),
        Blend::LinearBurn => tl("Linear Burn"),
        Blend::Lighten => tl("Lighten"),
        Blend::Screen => tl("Screen"),
        Blend::ColorDodge => tl("Colour Dodge"),
        Blend::Add => tl("Add Light"),
        Blend::Overlay => tl("Overlay"),
        Blend::SoftLight => tl("Soft Light"),
        Blend::HardLight => tl("Hard Light"),
        Blend::Difference => tl("Difference"),
        Blend::Hue => tl("Hue"),
        Blend::Saturation => tl("Saturation"),
        Blend::Color => tl("Colour"),
        Blend::Luminosity => tl("Brightness"),
    }
}

impl App {
    /// Keeps the name that is being written.
    pub(super) fn finish_layer_name(&mut self) {
        let Some((id, name)) = self.hand.layers.naming.take() else {
            return;
        };
        let name = name.trim().to_owned();
        let Some(session) = self.doc.session() else {
            return;
        };
        let sketch = &mut session.sketch;
        let layer = sketch.layers().iter().position(|layer| layer.id == id);
        if let Some(at) = layer
            && !name.is_empty()
            && layer_name(&sketch.layers()[at].name) != name
        {
            sketch.set("Rename", at, |layer| layer.name = name);
            sketch.end_step();
        }
    }

    pub fn sketch_layers(&mut self, ui: &mut Ui) {
        if !self.settings.sketch_layers || self.doc.session().is_none() {
            return;
        }
        let side = egui::Panel::right("side")
            .default_size(self.settings.side_width)
            .size_range(210.0..=600.0)
            .show(ui, |ui| self.layer_panel(ui));
        let place = side.response.rect;
        crate::tutorial::mark(ui.ctx(), crate::tutorial::Spot::SketchLayers, place);
        let width = place.width();
        self.keep_side(|settings| &mut settings.side_width, width);
    }

    fn layer_panel(&mut self, ui: &mut Ui) {
        let mut is_open = true;
        crate::panels::panel_head(ui, tl("Layers"), &mut is_open);
        if !is_open {
            self.settings.sketch_layers = false;
            self.settings_changed = true;
        }
        let mut change: Option<Change> = None;
        let mut run = None;
        self.layer_settings(ui, &mut change);
        ui.separator();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (icon, command) in [
                (Icon::Plus, Command::NewLayer),
                (Icon::Picture, Command::InsertPictures),
                (Icon::Duplicate, Command::DuplicateLayer),
                (Icon::MergeDown, Command::MergeLayer),
                (Icon::Delete, Command::DeleteLayer),
            ] {
                let hint = self.hint(command);
                let is_possible = self.can_run(command);
                let button =
                    ui.add_enabled_ui(is_possible, |ui| icon_button(ui, icon, false, &hint));
                if button.inner.clicked() {
                    run = Some(command);
                }
            }
        });
        ui.add_space(2.0);
        egui::Panel::bottom("paper")
            .resizable(false)
            .frame(egui::Frame::new())
            .show(ui, |ui| self.paper_fields(ui, &mut change));
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| self.layer_rows(ui, &mut change));
        if let (Some(change), Some(session)) = (change, self.doc.session()) {
            change(&mut session.sketch);
        }
        // A slider that was let go: the next change is another step.
        if ui.input(|input| input.pointer.any_released())
            && !self.hand.is_busy()
            && let Some(session) = self.doc.session()
        {
            session.sketch.end_step();
        }
        if let Some(command) = run {
            self.run(ui.ctx(), command);
        }
    }

    /// What can be set about the layer in use.
    fn layer_settings(&mut self, ui: &mut Ui, change: &mut Option<Change>) {
        let Some(session) = self.doc.session() else {
            return;
        };
        let at = session.sketch.active();
        let layer = session.sketch.active_layer();
        let mut blend = layer.blend;
        egui::ComboBox::from_id_salt("blend")
            .selected_text(blend_name(blend))
            .width(ui.available_width())
            .height(560.0)
            .show_ui(ui, |ui| {
                for (group, blends) in Blend::GROUPS.into_iter().enumerate() {
                    if group > 0 {
                        ui.separator();
                    }
                    for other in blends {
                        ui.selectable_value(&mut blend, *other, blend_name(*other));
                    }
                }
            })
            .response
            .on_hover_text(tl("How the layer mixes with those below"));
        if blend != layer.blend {
            *change = Some(Box::new(move |sketch| {
                sketch.end_step();
                sketch.set("Blend Mode", at, |layer| layer.blend = blend);
                sketch.end_step();
            }));
        }
        let mut percent = layer.opacity * 100.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tl("Opacity")).color(theme::faint()));
            // The number beside it needs its room, or the panel would grow.
            ui.spacing_mut().slider_width = (ui.available_width() - 84.0).max(40.0);
            let slider = Slider::new(&mut percent, 0.0..=100.0);
            if ui.add(slider.fixed_decimals(0).suffix("%")).changed() {
                *change = Some(Box::new(move |sketch| {
                    sketch.set("Opacity", at, |layer| layer.opacity = percent / 100.0);
                }));
            }
        });
        type Flag = fn(&mut Layer) -> &mut bool;
        let flags: [(Icon, bool, &str, &'static str, Flag); 3] = [
            (
                Icon::Lock,
                layer.is_locked,
                tl("Lock the layer, so that nothing on it changes"),
                "Lock Layer",
                |layer| &mut layer.is_locked,
            ),
            (
                Icon::KeepAlpha,
                layer.keeps_alpha,
                tl("Paint only where there is something already"),
                "Lock Transparency",
                |layer| &mut layer.keeps_alpha,
            ),
            (
                Icon::Clip,
                layer.clips,
                tl("Show it only where the layer below has something"),
                "Clip Layer",
                |layer| &mut layer.clips,
            ),
        ];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (icon, is_on, hint, name, flag) in flags {
                if icon_button(ui, icon, is_on, hint).clicked() {
                    *change = Some(Box::new(move |sketch| {
                        sketch.end_step();
                        sketch.set(name, at, |layer| *flag(layer) = !is_on);
                        sketch.end_step();
                    }));
                }
            }
        });
    }

    fn paper_fields(&mut self, ui: &mut Ui, change: &mut Option<Change>) {
        let Some(session) = self.doc.session() else {
            return;
        };
        let paper = session.sketch.paper();
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let [r, g, b] = paper.color;
            let now = Color([r, g, b, 255]);
            let picked = color_button(ui, None, Some(now), &[], tl("Colour of the paper"), None);
            if let Some(Picked::Color(Color([r, g, b, _]))) = picked {
                *change = Some(Box::new(move |sketch| sketch.set_paper([r, g, b], false)));
            }
            ui.label(tl("Paper"));
            let mut is_clear = paper.is_clear;
            if ui.checkbox(&mut is_clear, tl("Transparent")).changed() {
                let color = paper.color;
                *change = Some(Box::new(move |sketch| {
                    sketch.end_step();
                    sketch.set_paper(color, is_clear);
                }));
            }
        });
        ui.add_space(4.0);
    }

    fn layer_rows(&mut self, ui: &mut Ui, change: &mut Option<Change>) {
        ui.spacing_mut().item_spacing.y = 1.0;
        let Some(session) = self.doc.session() else {
            return;
        };
        let sketch = &session.sketch;
        let state = &mut self.hand.layers;
        let paper = sketch.paper();
        let sides = [paper.width as f32, paper.height as f32];
        let part = (SMALL[0] / sides[0]).min(SMALL[1] / sides[1]);
        let small = vec2(sides[0] * part, sides[1] * part);
        let ids: Vec<u64> = sketch.layers().iter().map(|layer| layer.id).collect();
        state.small.retain(|id, _| ids.contains(id));
        let is_painting = sketch.is_painting();
        for (at, layer) in sketch.layers().iter().enumerate().rev() {
            let (area, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
            if !ui.is_rect_visible(area) {
                continue;
            }
            let is_active = at == sketch.active();
            let fill = if is_active {
                theme::accent().gamma_multiply(0.35)
            } else if response.hovered() {
                theme::tint(16)
            } else {
                Color32::TRANSPARENT
            };
            let painter = ui.painter().clone();
            painter.rect_filled(area, 5.0, fill);

            // The eye.
            let eye = Rect::from_center_size(
                pos2(area.left() + 15.0, area.center().y),
                Vec2::splat(24.0),
            );
            let is_hidden = layer.is_hidden;
            let hint = if is_hidden {
                tl("Show Layer")
            } else {
                tl("Hide Layer")
            };
            let button = ui.interact(eye, response.id.with("eye"), Sense::click());
            let ink = if is_hidden {
                theme::faint()
            } else {
                theme::ink()
            };
            let icon = if is_hidden { Icon::EyeShut } else { Icon::Eye };
            icons::draw(icon, &painter, eye.shrink(3.0), ink);
            if button.on_hover_text(hint).clicked() {
                *change = Some(Box::new(move |sketch| {
                    sketch.end_step();
                    sketch.set("Hide Layer", at, |layer| layer.is_hidden = !is_hidden);
                    sketch.end_step();
                }));
            }

            let mut left = eye.right() + 5.0;
            if layer.clips {
                let arrow =
                    Rect::from_center_size(pos2(left + 7.0, area.center().y), Vec2::splat(15.0));
                icons::draw(Icon::Clip, &painter, arrow, theme::faint());
                left += 16.0;
            }
            let place = Rect::from_center_size(pos2(left + SMALL[0] / 2.0, area.center().y), small);
            let is_old = state
                .small
                .get(&layer.id)
                .is_none_or(|(pixels, _)| !is_painting && !pixels.is_same(&layer.pixels));
            if is_old {
                let points = ui.ctx().pixels_per_point();
                let size = [small.x, small.y].map(|side| (side * points).ceil().max(1.0) as usize);
                let mut pixels = Vec::with_capacity(size[0] * size[1]);
                for (at, [r, g, b, a]) in layer.small(paper, size).into_iter().enumerate() {
                    let is_dark = (at % size[0] / 6 + at / size[0] / 6) % 2 == 0;
                    let behind = Color32::from_gray(if is_dark { 205 } else { 240 });
                    let own = Color32::from_rgba_unmultiplied(r, g, b, a);
                    pixels.push(behind.blend(own));
                }
                let image = ColorImage::new(size, pixels);
                let texture = ui
                    .ctx()
                    .load_texture("layer", image, TextureOptions::LINEAR);
                state
                    .small
                    .insert(layer.id, (layer.pixels.clone(), texture));
            }
            if let Some((_, texture)) = state.small.get(&layer.id) {
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let tint = if is_hidden {
                    Color32::from_white_alpha(90)
                } else {
                    Color32::WHITE
                };
                painter.image(texture.id(), place, whole, tint);
                let edge = Stroke::new(1.0, theme::tint(60));
                painter.rect_stroke(place, 0.0, edge, StrokeKind::Outside);
            }
            left += SMALL[0] + 8.0;

            let mut right = area.right() - 6.0;
            if layer.is_locked {
                let lock =
                    Rect::from_center_size(pos2(right - 8.0, area.center().y), Vec2::splat(16.0));
                icons::draw(Icon::Lock, &painter, lock, theme::faint());
                right -= 20.0;
            }
            if let Some((_, text)) = state.naming.as_mut().filter(|(id, _)| *id == layer.id) {
                let room = Rect::from_min_max(
                    pos2(left, area.top() + 8.0),
                    pos2(right, area.bottom() - 8.0),
                );
                let field = ui.put(room, egui::TextEdit::singleline(text));
                if state.is_new_name {
                    field.request_focus();
                    state.is_new_name = false;
                } else if field.lost_focus() {
                    let name = text.trim().to_owned();
                    let keep = !ui.input(|input| input.key_pressed(Key::Escape));
                    state.naming = None;
                    if keep && !name.is_empty() && name != layer_name(&layer.name) {
                        *change = Some(Box::new(move |sketch| {
                            sketch.set("Rename", at, |layer| layer.name = name);
                            sketch.end_step();
                        }));
                    }
                }
                continue;
            }
            let ink = if is_hidden {
                theme::faint()
            } else if is_active {
                theme::strong()
            } else {
                theme::ink()
            };
            let line = |words: String, size: f32, ink: Color32| {
                let font = FontId::proportional(size);
                let mut job = egui::text::LayoutJob::simple_singleline(words, font, ink);
                let room = (right - left).max(10.0);
                job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                painter.layout_job(job)
            };
            let name = line(layer_name(&layer.name), 13.0, ink);
            // How it differs from a plain one.
            let mut about = Vec::new();
            if layer.blend != Blend::Normal {
                about.push(blend_name(layer.blend).to_owned());
            }
            if layer.opacity < 0.995 {
                about.push(format!("{:.0}%", layer.opacity * 100.0));
            }
            if about.is_empty() {
                let top = area.center().y - name.size().y / 2.0;
                painter.galley(pos2(left, top), name, ink);
            } else {
                let about = line(about.join(", "), 11.0, theme::faint());
                let top = area.center().y - (name.size().y + about.size().y) / 2.0;
                let below = top + name.size().y;
                painter.galley(pos2(left, top), name, ink);
                painter.galley(pos2(left, below), about, theme::faint());
            }

            if response.clicked() || response.drag_started() {
                *change = Some(Box::new(move |sketch| sketch.activate(at)));
            }
            if response.double_clicked() {
                state.naming = Some((layer.id, layer_name(&layer.name)));
                state.is_new_name = true;
            }
            if response.dragged() {
                response.dnd_set_drag_payload(Dragged(layer.id));
            } else if let Some(moved) = response.dnd_hover_payload::<Dragged>()
                && let Some(mouse) = ui.input(|input| input.pointer.latest_pos())
            {
                let is_above = mouse.y < area.center().y;
                let y = if is_above { area.top() } else { area.bottom() };
                painter.hline(area.x_range(), y, Stroke::new(2.0, theme::accent()));
                if response.dnd_release_payload::<Dragged>().is_some() {
                    let id = moved.0;
                    let to = at + usize::from(is_above);
                    *change = Some(Box::new(move |sketch| {
                        let mut layers = sketch.layers().iter();
                        if let Some(from) = layers.position(|layer| layer.id == id) {
                            // Taken out from below, the others go down.
                            let to = if from < to { to - 1 } else { to };
                            sketch.move_layer(from, to);
                            sketch.end_step();
                        }
                    }));
                }
            }
            response.context_menu(|ui| {
                if ui.button(tl("Rename")).clicked() {
                    state.naming = Some((layer.id, layer_name(&layer.name)));
                    state.is_new_name = true;
                    ui.close();
                }
                if ui.button(tl("Duplicate Layer")).clicked() {
                    *change = Some(Box::new(move |sketch| {
                        sketch.activate(at);
                        sketch.duplicate_layer();
                    }));
                    ui.close();
                }
                let is_last = sketch.layers().len() < 2;
                let delete = egui::Button::new(tl("Delete Layer"));
                if ui.add_enabled(!is_last, delete).clicked() {
                    *change = Some(Box::new(move |sketch| {
                        sketch.activate(at);
                        sketch.delete_layer();
                    }));
                    ui.close();
                }
            });
        }
    }
}
