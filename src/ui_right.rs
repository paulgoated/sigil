//! Right panel: Now Playing (cover, credits, album) or the queue.

use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Mesh, Rect, Sense, Shape, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, RightView, SigilApp};
use crate::icons::{self, Icon};
use crate::theme::{self, ON_SURFACE, white};
use crate::widgets::{self, DIM};

const PANEL: Color32 = Color32::from_rgb(0x1B, 0x1B, 0x1C);
const PANEL_TOP: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x2E);

impl SigilApp {
    pub fn right_panel(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let panel = crate::theme::glass(crate::theme::surface(PANEL, 9));
        ui.painter().rect_filled(rect, 14, panel);
        // The cover's color fades down into the panel, as in Riff.
        let tint = self.current().and_then(|s| self.cover(&ctx, s)).map_or(crate::theme::surface(PANEL_TOP, 20), |c| {
            let k = |v: u8| (v as f32 * 0.42 + 0x1B as f32 * 0.3) as u8;
            Color32::from_rgb(k(c.tint.r()), k(c.tint.g()), k(c.tint.b()))
        });
        let tint = crate::theme::glass(tint);
        let mut mesh = Mesh::default();
        let fade = rect.top() + rect.height() * 0.62;
        let inner = rect.shrink2(vec2(0.0, 14.0));
        ui.painter().rect_filled(Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 14.0)), egui::CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 }, tint);
        mesh.colored_vertex(pos2(rect.left(), inner.top()), tint);
        mesh.colored_vertex(pos2(rect.right(), inner.top()), tint);
        mesh.colored_vertex(pos2(rect.left(), fade), panel);
        mesh.colored_vertex(pos2(rect.right(), fade), panel);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        ui.painter().add(Shape::mesh(mesh));

        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        child.set_clip_rect(rect.shrink(1.0));
        match self.right_view {
            RightView::NowPlaying => self.now_playing(&mut child, rect),
            RightView::Queue => self.queue_view(&mut child, rect),
        }
    }

    fn now_playing(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        self.panel_toolbar(ui, rect);
        let rect = Rect::from_min_max(pos2(rect.left(), rect.top() + 34.0), rect.max);
        let pad = 14.0;
        let w = rect.width() - 2.0 * pad;

        let Some(song) = self.current() else {
            let art = Rect::from_min_size(rect.min + vec2(pad, pad), vec2(w, w));
            widgets::paint_cover(ui, art, None, 6);
            ui.painter().text(pos2(art.left(), art.bottom() + 30.0), Align2::LEFT_CENTER, "Nothing playing", theme::bold(24.0), ON_SURFACE);
            ui.painter().text(pos2(art.left(), art.bottom() + 60.0), Align2::LEFT_CENTER, "Pick a song to start listening.", theme::regular(15.0), DIM);
            return;
        };

        let t = self.songs[song].clone();
        let cover = self.cover(&ctx, song);
        let mut credits: Vec<(String, &str)> = Vec::new();
        if !t.artist.trim().is_empty() {
            credits.push((t.artist.clone(), "Main Artist"));
        }
        credits.extend(t.credits.iter().cloned());

        let art = Rect::from_min_size(rect.min + vec2(pad, pad), vec2(w, w));
        widgets::paint_cover(ui, art, cover.as_ref(), 6);
        if self.store.prefs.np_hide_text {
            return;
        }
        if self.store.visualizer {
            let vis = Rect::from_min_max(pos2(art.left() + 10.0, art.bottom() - 70.0), pos2(art.right() - 10.0, art.bottom() - 6.0));
            let spec = self.spectrum.clone();
            widgets::bars(ui.painter(), vis, &spec, white(0.55));
        }

        // Title + like button.
        let ty = art.bottom() + 12.0;
        let centered = self.store.prefs.np_title_center;
        let g = theme::line(ui, &t.title, theme::bold(25.0), Color32::WHITE, w - 40.0);
        let tx = if centered { art.center().x - g.size().x / 2.0 } else { art.left() };
        ui.painter().galley(pos2(tx, ty), g, Color32::WHITE);
        let liked = self.is_liked(song);
        let plus = Rect::from_center_size(pos2(art.right() - 12.0, ty + 17.0), vec2(24.0, 24.0));
        let resp = ui
            .interact(plus, Id::unique("np_like"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(if liked { "Remove from Liked songs" } else { "Add to Liked songs" });
        let fill = if liked || resp.hovered() { Color32::WHITE } else { Color32::from_rgb(0xC8, 0xC8, 0xCA) };
        ui.painter().circle_filled(plus.center(), 11.0, fill);
        icons::paint(ui.painter(), plus.shrink(6.0), if liked { Icon::Check } else { Icon::Plus }, PANEL);
        if resp.clicked() {
            self.actions.push(Action::ToggleLike(song));
        }
        let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(16.0), DIM, w);
        let ax = if centered { art.center().x - g.size().x / 2.0 } else { art.left() };
        ui.painter().galley(pos2(ax, ty + 36.0), g, DIM);
        if !self.store.prefs.show_credits {
            return;
        }

        // Credits: as many as fit above the album row.
        let album_h = if t.album.trim().is_empty() { 0.0 } else { 64.0 };
        let mut y = ty + 84.0;
        let room = rect.bottom() - pad - album_h - y - 56.0;
        let shown = ((room / 57.0).floor().max(0.0) as usize).min(credits.len());
        if shown > 0 {
            let card = Rect::from_min_size(pos2(art.left(), y), vec2(w, 56.0 + shown as f32 * 57.0 - 12.0));
            ui.painter().rect_filled(card, 10, white(0.03));
            ui.painter().text(pos2(card.left() + 16.0, y + 24.0), Align2::LEFT_CENTER, "Credits", theme::semibold(18.0), ON_SURFACE);
            y += 50.0;
            for (name, role) in credits.iter().take(shown) {
                let g = theme::line(ui, name, theme::semibold(16.0), ON_SURFACE, w - 32.0);
                ui.painter().galley(pos2(card.left() + 16.0, y), g, ON_SURFACE);
                ui.painter().text(pos2(card.left() + 16.0, y + 31.0), Align2::LEFT_CENTER, *role, theme::regular(14.0), DIM);
                y += 57.0;
            }
            y = card.bottom() + 12.0;
        }

        if album_h > 0.0 {
            ui.painter().hline(art.left()..=art.right(), y - 6.0, egui::Stroke::new(1.0, white(0.06)));
            let thumb = Rect::from_min_size(pos2(art.left() + 16.0, y + 6.0), vec2(40.0, 40.0));
            widgets::paint_cover(ui, thumb, cover.as_ref(), 4);
            ui.painter().text(pos2(thumb.right() + 10.0, thumb.top() + 9.0), Align2::LEFT_CENTER, "Album", theme::regular(14.0), DIM);
            let line = match &t.year {
                Some(y) => format!("{} \u{2022} {}", t.album, y),
                None => t.album.clone(),
            };
            let g = theme::line(ui, &line, theme::regular(16.0), ON_SURFACE, w - 76.0);
            ui.painter().galley(pos2(thumb.right() + 10.0, thumb.top() + 20.0), g, ON_SURFACE);
        }
    }

    /// ⋮ menu, fullscreen karaoke, Line/Word and close, top right of the panel.
    fn panel_toolbar(&mut self, ui: &mut Ui, rect: Rect) {
        let cy = rect.top() + 22.0;
        let close = Rect::from_center_size(pos2(rect.right() - 22.0, cy), vec2(26.0, 26.0));
        if widgets::icon_button(ui, close, "np_close", Icon::Close, 0.8, false, true).on_hover_text("Close panel").clicked() {
            self.actions.push(Action::ShowRight(RightView::NowPlaying));
        }
        let mode = Rect::from_min_size(pos2(close.left() - 50.0, cy - 12.0), vec2(44.0, 24.0));
        let resp = ui.interact(mode, Id::unique("np_mode"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Line / Word / Letter");
        let label = self.lyrics_mode_name();
        ui.painter().text(mode.center(), Align2::CENTER_CENTER, label, theme::semibold(13.0), if resp.hovered() { Color32::WHITE } else { ON_SURFACE });
        if resp.clicked() {
            self.next_lyrics_mode();
        }
        let k = Rect::from_center_size(pos2(mode.left() - 16.0, cy), vec2(26.0, 26.0));
        if widgets::icon_button(ui, k, "np_karaoke", Icon::Expand, 0.7, false, true).on_hover_text("Fullscreen karaoke").clicked() {
            self.actions.push(Action::ToggleKaraoke);
        }
        let more = Rect::from_center_size(pos2(k.left() - 18.0, cy), vec2(26.0, 26.0));
        let resp = widgets::icon_button(ui, more, "np_more", Icon::More, 0.7, false, true).on_hover_text("More options");
        egui::Popup::menu(&resp).show(|ui| {
            ui.set_min_width(170.0);
            if ui.button("Research lyrics").clicked() {
                self.actions.push(Action::RefetchLyrics);
            }
            if ui.button("Open lyrics").clicked() {
                self.actions.push(Action::ToggleLyrics);
            }
            let tr = if self.store.prefs.lyrics_translate { "Hide translation" } else { "Translate lyrics" };
            if ui.button(tr).clicked() {
                self.store.prefs.lyrics_translate = !self.store.prefs.lyrics_translate;
                self.actions.push(Action::Save);
            }
            if ui.button("Mini player").clicked() {
                self.actions.push(Action::ToggleMini);
            }
            if ui.button("Settings").clicked() {
                self.overlay = crate::app::Overlay::Settings;
            }
            let hide = if self.store.prefs.np_hide_text { "Show text" } else { "Hide text" };
            if ui.button(hide).clicked() {
                self.store.prefs.np_hide_text = !self.store.prefs.np_hide_text;
                self.actions.push(Action::Save);
            }
        });
    }

    fn queue_view(&mut self, ui: &mut Ui, rect: Rect) {
        let pad = 16.0;
        // Tabs: Queue | Recently played, with an underline on the selected one.
        let mut x = rect.left() + pad;
        let ty = rect.top() + 26.0;
        for (recent, label) in [(false, "Queue"), (true, "Recently played")] {
            let g = theme::line(ui, label, theme::semibold(14.0), Color32::WHITE, 200.0);
            let r = Rect::from_min_size(pos2(x, ty - 14.0), vec2(g.size().x, 28.0));
            let resp = ui.interact(r, Id::unique(("queue_tab", label)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let on = self.queue_recent == recent;
            let c = if on || resp.hovered() { Color32::WHITE } else { DIM };
            ui.painter().galley(pos2(r.left(), ty - g.size().y / 2.0), g, c);
            if on {
                ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), ty + 13.0), vec2(r.width(), 2.0)), 1, Color32::WHITE);
            }
            if resp.clicked() {
                self.queue_recent = recent;
            }
            x = r.right() + 20.0;
        }
        ui.painter().hline(rect.left() + pad..=rect.right() - pad, ty + 15.0, egui::Stroke::new(1.0, white(0.07)));
        let close = Rect::from_center_size(pos2(rect.right() - 24.0, ty), vec2(24.0, 24.0));
        if widgets::icon_button(ui, close, "queue_close", Icon::Close, 0.8, false, true).on_hover_text("Close").clicked() {
            self.actions.push(Action::ShowRight(RightView::Queue));
        }

        let mut body = Rect::from_min_max(pos2(rect.left(), ty + 20.0), rect.max);
        if !self.queue_recent {
            // Autoplay card, as in Riff: title, one-line help and a switch.
            let card = Rect::from_min_size(pos2(rect.left() + pad - 4.0, ty + 30.0), vec2(rect.width() - 2.0 * pad + 8.0, 62.0));
            ui.painter().rect_filled(card, 12, white(0.06));
            ui.painter().text(pos2(card.left() + 14.0, card.top() + 21.0), Align2::LEFT_CENTER, "Autoplay", theme::bold(16.5), Color32::WHITE);
            ui.painter().text(
                pos2(card.left() + 14.0, card.top() + 43.0),
                Align2::LEFT_CENTER,
                "Plays similar tracks at the end of the queue",
                theme::regular(12.5),
                DIM,
            );
            let sw = Rect::from_center_size(pos2(card.right() - 38.0, card.center().y), vec2(46.0, 26.0));
            if widgets::switch(ui, sw, "queue_autoplay", self.store.prefs.autoplay) {
                self.store.prefs.autoplay = !self.store.prefs.autoplay;
                self.actions.push(Action::Save);
            }
            body.min.y = card.bottom() + 4.0;
        }
        let row_h = 52.0;
        let label = |ui: &Ui, y: f32, text: &str| {
            ui.painter().text(pos2(rect.left() + pad, y), Align2::LEFT_CENTER, text, theme::semibold(12.5), DIM);
        };

        if self.queue_recent {
            let recent = self.recent_songs();
            if recent.is_empty() {
                label(ui, body.top() + 24.0, "Songs you play will show up here.");
                return;
            }
            let mut child = ui.new_child(UiBuilder::new().max_rect(body));
            child.set_clip_rect(body);
            egui::ScrollArea::vertical().id_salt("recent_scroll").auto_shrink([false, false]).show_viewport(&mut child, |ui, viewport| {
                ui.set_height(12.0 + recent.len() as f32 * row_h + 12.0);
                let o = ui.min_rect().min;
                let w = body.width() - 2.0 * pad + 12.0;
                for (i, &song) in recent.iter().enumerate() {
                    let y = o.y + 8.0 + i as f32 * row_h;
                    if y + row_h < o.y + viewport.top() || y > o.y + viewport.bottom() {
                        continue;
                    }
                    let r = Rect::from_min_size(pos2(o.x + pad - 6.0, y), vec2(w, row_h));
                    if self.song_tile(ui, r, ("recent_row", i), song, false).clicked() {
                        self.actions.push(Action::PlayList(recent.clone(), i));
                    }
                }
            });
            return;
        }

        let Some(pos) = self.queue_pos else {
            label(ui, body.top() + 24.0, "Your queue is empty.");
            return;
        };
        let upcoming: Vec<usize> = (pos + 1..self.queue.len()).collect();
        let total = 30.0 + row_h + 40.0 + upcoming.len() as f32 * row_h + 20.0;
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body);
        egui::ScrollArea::vertical().id_salt("queue_scroll").auto_shrink([false, false]).show_viewport(&mut child, |ui, viewport| {
            ui.set_height(total);
            let o = ui.min_rect().min;
            let w = body.width() - 2.0 * pad + 12.0;
            label(ui, o.y + 18.0, "Now playing");
            let r = Rect::from_min_size(pos2(o.x + pad - 6.0, o.y + 30.0), vec2(w, row_h));
            let song = self.queue[pos];
            if self.song_tile(ui, r, ("queue_row", pos), song, true).clicked() {
                self.actions.push(Action::TogglePlay);
            }

            let ny = r.bottom() + 22.0;
            if !upcoming.is_empty() {
                label(ui, ny, if self.shuffle { "Next up \u{2022} shuffle" } else { "Next up" });
            }
            let start = ny + 12.0;
            for (k, &qpos) in upcoming.iter().enumerate() {
                let y = start + k as f32 * row_h;
                if y + row_h < o.y + viewport.top() || y > o.y + viewport.bottom() {
                    continue;
                }
                let r = Rect::from_min_size(pos2(o.x + pad - 6.0, y), vec2(w, row_h));
                let song = self.queue[qpos];
                let resp = self.song_tile(ui, r, ("queue_row", qpos), song, false);
                resp.context_menu(|ui| {
                    if ui.button("Remove from queue").clicked() {
                        self.actions.push(Action::RemoveFromQueue(qpos));
                    }
                });
                if resp.clicked() {
                    self.actions.push(Action::PlayQueuePos(qpos));
                }
            }
        });
    }

    /// Cover, title and artist in a clickable row.
    fn song_tile(&mut self, ui: &mut Ui, r: Rect, id: (&str, usize), song: usize, current: bool) -> egui::Response {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, Id::unique(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if current {
            ui.painter().rect_filled(r, 8, white(0.09));
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 8, white(0.05));
        }
        let t = self.songs[song].clone();
        let thumb = Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 19.0), vec2(38.0, 38.0));
        let cover = self.cover(&ctx, song);
        widgets::paint_cover(ui, thumb, cover.as_ref(), 4);
        let x = thumb.right() + 10.0;
        let w = r.right() - x - 8.0;
        let g = theme::line(ui, &t.title, theme::semibold(14.0), Color32::WHITE, w);
        ui.painter().galley(pos2(x, r.center().y - 18.0), g, Color32::WHITE);
        let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(12.5), DIM, w);
        ui.painter().galley(pos2(x, r.center().y + 1.0), g, DIM);
        resp
    }
}
