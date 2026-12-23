//! Moving the window, its buttons, and typing anywhere to search.

use eframe::egui::{self, Color32, Id, Key, Rect, Sense, Ui, ViewportCommand, pos2, vec2};

use crate::app::{Action, Page, SigilApp};
use crate::icons::{self, Icon};
use crate::theme::{SOFT, white};

const BUTTON: f32 = 44.0;

impl SigilApp {
    /// The top of every page moves the window; widgets added later sit on top of it.
    pub fn title_strip(&mut self, ui: &mut Ui, full: Rect) {
        self.window_drag(ui, Rect::from_min_size(full.min, vec2(full.width(), 60.0)), "top_drag");
    }

    pub fn window_drag(&self, ui: &mut Ui, rect: Rect, id: &str) {
        let ctx = ui.ctx().clone();
        let drag = ui.interact(rect, Id::unique(id), Sense::click_and_drag());
        if drag.double_clicked() {
            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
    }

    pub fn window_buttons(&mut self, ui: &mut Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let pill = Rect::from_min_size(pos2(full.right() - 16.0 - 3.0 * BUTTON - 8.0, full.top() + 16.0), vec2(3.0 * BUTTON + 8.0, 44.0));
        ui.painter().rect_filled(pill, 22, Color32::from_rgba_unmultiplied(12, 11, 14, 175));
        let buttons = [
            (Icon::Minimize, "win_min"),
            (if maximized { Icon::Restore } else { Icon::Maximize }, "win_max"),
            (Icon::Close, "win_close"),
        ];
        for (i, (icon, id)) in buttons.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(pill.left() + 4.0 + i as f32 * BUTTON, pill.top()), vec2(BUTTON, 44.0));
            let resp = ui.interact(r, Id::unique(id), Sense::click());
            if resp.hovered() {
                let fill = if id == "win_close" { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { white(0.14) };
                ui.painter().circle_filled(r.center(), 18.0, fill);
            }
            icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(18.0, 18.0)), icon, if resp.hovered() { Color32::WHITE } else { SOFT });
            if resp.clicked() {
                ctx.send_viewport_cmd(match id {
                    "win_min" => ViewportCommand::Minimized(true),
                    "win_max" => ViewportCommand::Maximized(!maximized),
                    _ => ViewportCommand::Close,
                });
            }
        }
    }

    /// Typing while no field is focused, or Ctrl+K, goes to the search page.
    pub fn type_to_search(&mut self, ctx: &egui::Context, typing: bool) {
        let mut open = ctx.input(|i| i.modifiers.command && i.key_pressed(Key::K));
        if !typing {
            let text: String = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None }).collect());
            if !text.trim().is_empty() {
                if self.page != Page::Search {
                    self.search.clear();
                }
                self.search.push_str(&text);
                // The field gets the focus now, and would type the same letters again.
                ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
                open = true;
            }
        }
        if open {
            self.focus_search(ctx);
            self.actions.push(Action::Navigate(Page::Search));
        }
    }

    /// Puts the cursor at the end of the search field.
    pub fn focus_search(&self, ctx: &egui::Context) {
        let id = Id::unique("search");
        let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
        let end = egui::text::CCursor::new(self.search.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
    }
}
