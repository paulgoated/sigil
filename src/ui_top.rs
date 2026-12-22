//! Top bar: back/forward, home, search, profile and window buttons.

use eframe::egui::{self, Color32, Id, Rect, Sense, Ui, ViewportCommand, pos2, vec2};

use crate::app::{Action, Overlay, Page, SigilApp};
use crate::icons::{self, Icon};
use crate::theme::{self, ON_SURFACE, white};
use crate::widgets::{self, DIM};

const FIELD: Color32 = Color32::from_rgb(0x1F, 0x1F, 0x1F);

impl SigilApp {
    pub fn top_bar(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

        // Empty space drags the window; widgets added later sit on top.
        let drag = ui.interact(rect, Id::unique("top_drag"), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        let cy = rect.top() + 4.0 + 18.0;
        let mut x = rect.left() + 20.0;

        let back = Rect::from_center_size(pos2(x, cy), vec2(26.0, 26.0));
        if widgets::icon_button(ui, back, "nav_back", Icon::Back, 0.62, false, self.can_go_back()).on_hover_text("Back").clicked() {
            self.actions.push(Action::Back);
        }
        x += 32.0;
        let fwd = Rect::from_center_size(pos2(x, cy), vec2(26.0, 26.0));
        if widgets::icon_button(ui, fwd, "nav_fwd", Icon::Forward, 0.62, false, self.can_go_forward()).on_hover_text("Forward").clicked() {
            self.actions.push(Action::Forward);
        }
        x += 32.0;

        let home = if self.store.prefs.home_button {
            let home = Rect::from_center_size(pos2(x + 6.0, cy), vec2(36.0, 36.0));
            let resp = ui.interact(home, Id::unique("nav_home"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on_home = self.page == Page::Home && self.search.trim().is_empty();
            ui.painter().circle_filled(home.center(), 18.0, if resp.hovered() { white(0.16) } else { FIELD });
            icons::paint(ui.painter(), home.shrink(10.0), Icon::Home, if on_home || resp.hovered() { Color32::WHITE } else { DIM });
            if resp.clicked() {
                self.actions.push(Action::Navigate(Page::Home));
            }
            home
        } else {
            Rect::from_center_size(pos2(x - 14.0, cy), vec2(0.0, 36.0))
        };

        // Search pill.
        let right_controls = 4.0 * 34.0 + 40.0;
        let search_w = (rect.right() - right_controls - home.right() - 24.0).clamp(200.0, 460.0);
        let search = Rect::from_min_size(pos2(home.right() + 8.0, cy - 19.0), vec2(search_w, 38.0));
        // Opens the search overlay, as in Riff; typing anywhere also opens it.
        let resp = ui.interact(search, Id::unique("search_pill"), Sense::click()).on_hover_cursor(egui::CursorIcon::Text);
        ui.painter().rect_filled(search, 10, if resp.hovered() { Color32::from_rgb(0x26, 0x26, 0x27) } else { FIELD });
        icons::paint(ui.painter(), Rect::from_center_size(pos2(search.left() + 21.0, cy), vec2(18.0, 18.0)), Icon::Search, DIM);
        let (text, color) = if self.search.is_empty() { ("Search tracks, artists, or albums...", DIM) } else { (self.search.as_str(), ON_SURFACE) };
        let g = theme::line(ui, text, theme::regular(16.5), color, search.width() - 54.0);
        ui.painter().galley(pos2(search.left() + 40.0, cy - g.size().y / 2.0), g, color);
        let typed: String = if self.overlay == Overlay::None && self.modal.is_none() && ctx.memory(|m| m.focused().is_none()) {
            ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None }).collect::<String>())
        } else {
            String::new()
        };
        let typed = !typed.trim().is_empty() && {
            self.search = typed;
            true
        };
        if resp.clicked() || typed || ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::K)) {
            self.overlay = Overlay::Search;
        }

        // Window buttons, right to left.
        let bw = 34.0;
        let mut bx = rect.right() - GAP_RIGHT - bw / 2.0;
        let buttons = [
            (Icon::Close, "win_close"),
            (if maximized { Icon::Restore } else { Icon::Maximize }, "win_max"),
            (Icon::Minimize, "win_min"),
        ];
        for (icon, id) in buttons {
            let r = Rect::from_center_size(pos2(bx, cy), vec2(bw, 30.0));
            let resp = ui.interact(r, Id::unique(id), Sense::click());
            if resp.hovered() {
                let fill = if id == "win_close" { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { white(0.10) };
                ui.painter().rect_filled(r, 6, fill);
            }
            icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(18.0, 18.0)), icon, if resp.hovered() { Color32::WHITE } else { DIM });
            if resp.clicked() {
                ctx.send_viewport_cmd(match id {
                    "win_min" => ViewportCommand::Minimized(true),
                    "win_max" => ViewportCommand::Maximized(!maximized),
                    _ => ViewportCommand::Close,
                });
            }
            bx -= bw;
        }

        // Profile avatar (local profile; accounts come with streaming).
        let avatar = Rect::from_center_size(pos2(bx - 14.0, cy), vec2(36.0, 36.0));
        ui.painter().circle_filled(avatar.center(), 18.0, Color32::from_rgb(0x55, 0x55, 0x58));
        let p = ui.painter_at(avatar.shrink(1.0));
        icons::paint(&p, Rect::from_center_size(avatar.center() + vec2(0.0, 3.0), vec2(26.0, 26.0)), Icon::Person, Color32::from_rgb(0xD8, 0xD8, 0xDA));
        ui.interact(avatar, Id::unique("avatar"), Sense::hover()).on_hover_text("Local profile");
    }
}

const GAP_RIGHT: f32 = 10.0;
