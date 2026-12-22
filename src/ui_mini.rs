//! Mini player: a small always-on-top window with the current song and controls.

use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2};

use crate::app::{Action, SigilApp};
use crate::icons::{self, Icon};
use crate::theme::{self, white};
use crate::widgets;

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
            let p = ui.painter().clone();
            p.rect_filled(full, 14, Color32::from_rgb(0x18, 0x18, 0x18));
            let drag = ui.interact(full, Id::unique("mini_drag"), Sense::click_and_drag());
            if drag.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }

            let song = self.current();
            let cover = song.and_then(|s| self.cover(&ctx, s));
            let art = Rect::from_min_size(full.min + vec2(12.0, 12.0), vec2(88.0, 88.0));
            widgets::paint_cover(ui, art, cover.as_ref(), 8);
            let tx = art.right() + 14.0;
            let tw = full.right() - tx - 44.0;
            match self.current_track().cloned() {
                Some(t) => {
                    let g = theme::line(ui, &t.title, theme::bold(15.0), Color32::WHITE, tw);
                    p.galley(pos2(tx, art.top() + 2.0), g, Color32::WHITE);
                    let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(12.5), white(0.65), tw);
                    p.galley(pos2(tx, art.top() + 23.0), g, white(0.65));
                    // Progress.
                    let dur = t.duration.map_or(0.0, |d| d.as_secs_f32());
                    let bar = Rect::from_min_size(pos2(tx, art.bottom() - 4.0), vec2(full.right() - tx - 14.0, 3.0));
                    p.rect_filled(bar, 2, white(0.18));
                    if dur > 0.0 {
                        let f = (self.position() / dur).clamp(0.0, 1.0);
                        p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * f, 3.0)), 2, Color32::WHITE);
                    }
                }
                None => {
                    p.text(pos2(tx, art.top() + 12.0), Align2::LEFT_CENTER, "Nothing playing", theme::bold(15.0), Color32::WHITE);
                }
            }

            // Controls.
            let cy = art.top() + 60.0;
            let buttons = [(Icon::Previous, Action::Previous, 0.0), (Icon::Next, Action::Next, 84.0)];
            for (icon, action, dx) in buttons {
                let r = Rect::from_center_size(pos2(tx + 14.0 + dx, cy), vec2(28.0, 28.0));
                if widgets::icon_button(ui, r, ("mini", dx as i32), icon, 0.7, false, true).clicked() {
                    self.actions.push(action);
                }
            }
            let play = Rect::from_center_size(pos2(tx + 56.0, cy), vec2(36.0, 36.0));
            let resp = ui.interact(play, Id::unique("mini_play"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            p.circle_filled(play.center(), 18.0, if resp.hovered() { white(0.88) } else { Color32::WHITE });
            icons::paint(&p, play.shrink(11.0), if self.is_playing() { Icon::Pause } else { Icon::Play }, Color32::BLACK);
            if resp.clicked() {
                self.actions.push(Action::TogglePlay);
            }
            let liked = song.is_some_and(|s| self.store.liked.contains(&self.songs[s].path));
            let heart = Rect::from_center_size(pos2(tx + 140.0, cy), vec2(28.0, 28.0));
            if let Some(s) = song {
                if widgets::icon_button(ui, heart, "mini_like", if liked { Icon::HeartFilled } else { Icon::Heart }, 0.65, liked, true).clicked() {
                    self.actions.push(Action::ToggleLike(s));
                }
            }

            // Back to the big window / close.
            let x = Rect::from_center_size(pos2(full.right() - 22.0, full.top() + 22.0), vec2(26.0, 26.0));
            if widgets::icon_button(ui, x, "mini_close", Icon::Close, 0.6, false, true).on_hover_text("Close mini player").clicked() {
                self.mini = false;
            }
            let big = Rect::from_center_size(pos2(x.center().x, x.center().y + 30.0), vec2(26.0, 26.0));
            if widgets::icon_button(ui, big, "mini_big", Icon::Expand, 0.55, false, true).on_hover_text("Open Sigil").clicked() {
                self.show_main(&ctx);
                self.mini = false;
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        });
    }

    /// Brings the main window back from the tray or the taskbar.
    pub fn show_main(&mut self, ctx: &egui::Context) {
        self.hidden = false;
        for cmd in [ViewportCommand::Visible(true), ViewportCommand::Minimized(false), ViewportCommand::Focus] {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, cmd);
        }
    }
}
