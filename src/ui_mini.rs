//! Mini player: a small always-on-top window with the current song and controls.

use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};

use crate::app::{Action, SigilApp};
use crate::art;
use crate::icons::Icon;
use crate::theme::{self, TEXT};
use crate::ui_player::SOFT_ON_COLOR;
use crate::widgets;

const RADIUS: u8 = 24;

impl SigilApp {
    pub fn mini_player(&mut self, ctx: &egui::Context) {
        if !self.mini {
            return;
        }
        let builder = ViewportBuilder::default()
            .with_title("Sigil mini player")
            .with_inner_size([380.0, 112.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_always_on_top()
            .with_transparent(true)
            .with_icon(egui::IconData { rgba: crate::desktop::icon_rgba(64), width: 64, height: 64 });
        ctx.show_viewport_immediate(ViewportId::from_hash_of("sigil_mini"), builder, |ui, _| {
            let ctx = ui.ctx().clone();
            if ctx.input(|i| i.viewport().close_requested()) {
                self.mini = false;
                return;
            }
            let full = ui.max_rect();
            let deep = self.cover_color(&ctx);
            let fill = deep.lerp_to_gamma(Color32::BLACK, 0.18);
            ui.painter().rect_filled(full, RADIUS, fill);
            self.window_move(ui, full);

            let song = self.current();
            let pic = Rect::from_min_size(full.min, vec2(150.0, full.height()));
            if let Some(c) = song.and_then(|s| self.cover(&ctx, s)) {
                let shape = egui::epaint::RectShape::filled(pic, egui::CornerRadius { nw: RADIUS, sw: RADIUS, ne: 0, se: 0 }, Color32::WHITE);
                ui.painter().add(shape.with_texture(c.texture.id(), art::crop(pic.size(), 0.4)));
                art::shade(ui.painter(), pic.with_max_x(pic.right() + 0.5), 0, fill, art::Side::Right, 0.5);
            }
            let x = pic.right() - 4.0;
            let w = full.right() - 84.0 - x;
            match self.current_track() {
                Some(t) => {
                    let g = theme::line(ui, &t.title, theme::semibold(16.0), TEXT, w);
                    ui.painter().galley(pos2(x, full.top() + 13.0), g, TEXT);
                    let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::semibold(13.0), SOFT_ON_COLOR, w);
                    ui.painter().galley(pos2(x, full.top() + 34.0), g, SOFT_ON_COLOR);
                }
                None => {
                    theme::text(ui.painter(), pos2(full.left() + 24.0, full.top() + 26.0), Align2::LEFT_CENTER, "Nothing playing", theme::semibold(16.0), TEXT);
                }
            }

            // Previous, play, next, like, progress.
            let cy = full.bottom() - 30.0;
            let slot = |i: f32| Rect::from_center_size(pos2(x + 12.0 + i * 40.0, cy), vec2(40.0, 40.0));
            if widgets::icon_button(ui, slot(0.0), "mini_prev", Icon::Previous, 0.58, true, song.is_some()).clicked() {
                self.actions.push(Action::Previous);
            }
            let icon = if self.is_playing() { Icon::Pause } else { Icon::Play };
            if self.is_loading() {
                widgets::spinner(ui.painter(), slot(1.0).center(), 10.0, TEXT, ui.input(|i| i.time));
            } else if widgets::icon_button(ui, slot(1.0), "mini_play", icon, 0.62, true, true).clicked() {
                self.actions.push(Action::TogglePlay);
            }
            if widgets::icon_button(ui, slot(2.0), "mini_next", Icon::Next, 0.58, true, song.is_some()).clicked() {
                self.actions.push(Action::Next);
            }
            if let Some(s) = song {
                self.heart_button(ui, slot(2.95), "mini_like", s);
            }
            let bar = Rect::from_min_max(pos2(slot(3.0).right() + 6.0, cy - 3.5), pos2(full.right() - 18.0, cy + 3.5));
            self.seek_bar(ui, bar, "mini_seek");

            let close = Rect::from_center_size(pos2(full.right() - 24.0, full.top() + 26.0), vec2(32.0, 32.0));
            if widgets::icon_button(ui, close, "mini_close", Icon::Close, 0.5, false, true).on_hover_text("Close mini player").clicked() {
                self.mini = false;
            }
            let big = Rect::from_center_size(pos2(close.center().x - 32.0, close.center().y), vec2(32.0, 32.0));
            if widgets::icon_button(ui, big, "mini_big", Icon::Expand, 0.5, false, true).on_hover_text("Open Sigil").clicked() {
                self.show_main(&ctx);
                self.mini = false;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        });
    }

    fn window_move(&self, ui: &mut egui::Ui, full: Rect) {
        if ui.interact(full, Id::unique("mini_drag"), Sense::drag()).drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }

    /// Brings the main window back from the tray or the taskbar.
    pub fn show_main(&mut self, ctx: &egui::Context) {
        self.hidden = false;
        for cmd in [ViewportCommand::Visible(true), ViewportCommand::Minimized(false), ViewportCommand::Focus] {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, cmd);
        }
    }
}
