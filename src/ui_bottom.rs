//! The floating player: current song, transport, progress, and the buttons on the right.

use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::{Action, Page, PlayerTab, Repeat, SigilApp};
use crate::art;
use crate::icons::{self, Icon};
use crate::theme::{self, TEXT, white};
use crate::widgets::{self, DIM};

const RADIUS: u8 = 30;

impl SigilApp {
    /// Color for the player and the full pages, dark enough for white text.
    pub fn cover_color(&mut self, ctx: &egui::Context) -> Color32 {
        let song = self.current().filter(|_| self.store.ambient);
        song.and_then(|s| self.cover(ctx, s)).map_or(Color32::from_rgb(0x2A, 0x28, 0x30), |c| c.deep)
    }

    pub fn bottom_bar(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let current = self.current();
        let base = theme::surface(Color32::from_rgb(0x15, 0x14, 0x18), 0);
        let fill = if current.is_some() { base.lerp_to_gamma(self.cover_color(&ctx), 0.34) } else { base };
        ui.painter().rect_filled(rect, RADIUS, theme::alpha(fill, 0.95));
        // Keeps clicks from reaching the page below.
        ui.interact(rect, Id::unique("bar"), Sense::click());
        if self.store.prefs.bar_wave {
            let level = self.level();
            let wave = Rect::from_min_max(pos2(rect.left() + 24.0, rect.top() + 20.0), pos2(rect.right() - 24.0, rect.bottom() - 1.0));
            widgets::wave_amp(&ui.painter_at(rect), wave, white(0.02 + level * 0.05), 0.2, level);
        }

        let cy = rect.center().y;
        let small = rect.width() < 920.0;
        // A large UI scale leaves little room: the volume slider goes first, then the names,
        // then the cover. Now playing still has all of them.
        let tiny = rect.width() < 700.0;
        let art_w = if rect.width() < 520.0 { 0.0 } else if small { 88.0 } else { 112.0 };
        let right_w = if tiny { 180.0 } else { 262.0 };
        let center_w = ((rect.width() - right_w) * if small { 0.42 } else { 0.5 }).clamp(220.0, 560.0);
        let buttons_w = if tiny { 0.0 } else if small { 40.0 } else { 80.0 };
        let text_w = (rect.width() - right_w - center_w - buttons_w - art_w - 48.0).min(320.0);
        let text_w = if text_w < 60.0 { 0.0 } else { text_w };

        // Cover, title and artist open the Now playing page.
        let art_r = Rect::from_min_size(rect.min, vec2(art_w, rect.height()));
        let open = Rect::from_min_size(rect.min, vec2(art_w + 12.0 + text_w, rect.height()));
        let resp = ui.interact(open, Id::unique("bar_open"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if let Some(song) = current {
            let cover = self.cover(&ctx, song);
            if cover.is_none() {
                icons::paint(ui.painter(), Rect::from_center_size(art_r.center(), vec2(art_w * 0.26, art_w * 0.26)), Icon::Note, white(0.35));
            }
            if let Some(c) = cover.filter(|_| art_w > 0.0) {
                let shape = egui::epaint::RectShape::filled(art_r, egui::CornerRadius { nw: RADIUS, sw: RADIUS, ne: 0, se: 0 }, Color32::WHITE);
                ui.painter().add(shape.with_texture(c.texture.id(), art::crop(art_r.size(), 0.4)));
                art::shade(ui.painter(), art_r.with_max_x(art_r.right() + 0.5), 0, fill, art::Side::Right, 0.45);
            }
        }
        let x = art_r.right() + 12.0;
        match self.current_track() {
            Some(t) if text_w > 0.0 => {
                let g = theme::line(ui, &t.title, theme::semibold(16.0), TEXT, text_w);
                ui.painter().galley(pos2(x, cy - 20.0), g, TEXT);
                let c = Color32::from_rgb(0xC5, 0xBF, 0xC6);
                let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(13.0), c, text_w);
                ui.painter().galley(pos2(x, cy + 2.0), g, c);
            }
            None if !tiny => {
                theme::text(ui.painter(), pos2(rect.left() + 26.0, cy), Align2::LEFT_CENTER, "Nothing playing", theme::semibold(15.0), DIM);
            }
            _ => {}
        }
        if resp.clicked() {
            self.actions.push(Action::ShowPlayer(self.player_tab));
        }
        if let Some(song) = current.filter(|_| !tiny) {
            let at = |i: f32| Rect::from_center_size(pos2(x + text_w + 24.0 + i * 40.0, cy), vec2(40.0, 40.0));
            self.heart_button(ui, at(0.0), "bar_heart", song);
            if !small {
                let more = widgets::icon_button(ui, at(1.0), "bar_more", Icon::More, 0.5, false, true).on_hover_text("More");
                egui::Popup::menu(&more).frame(widgets::menu_frame()).show(|ui| self.song_menu(ui, song, None));
            }
        }

        // Transport and progress.
        let mid = Rect::from_min_max(pos2(open.right() + buttons_w + if tiny { 0.0 } else { 18.0 }, rect.top()), pos2(rect.right() - right_w - 14.0, rect.bottom()));
        let cx = mid.center().x;
        self.transport(ui, pos2(cx, rect.top() + 33.0), 44.0, 46.0, "bar");
        let times = !self.store.prefs.hide_times;
        let bar_w = mid.width().min(620.0) - 88.0;
        let bar = Rect::from_center_size(pos2(cx, rect.top() + 71.0), vec2(bar_w, 7.0));
        let (shown, duration, hot) = self.seek_bar(ui, bar, "seek");
        if current.is_some() && (times || hot) {
            theme::text(ui.painter(), pos2(bar.left() - 10.0, bar.center().y), Align2::RIGHT_CENTER, widgets::fmt_time(shown), theme::semibold(12.0), theme::SOFT);
            theme::text(ui.painter(), pos2(bar.right() + 10.0, bar.center().y), Align2::LEFT_CENTER, widgets::fmt_time(duration), theme::semibold(12.0), theme::SOFT);
        }

        // Lyrics, queue, mini player and volume.
        let slot = |i: f32| Rect::from_center_size(pos2(rect.right() - right_w + 20.0 + i * 40.0, cy), vec2(40.0, 40.0));
        if widgets::icon_button(ui, slot(0.0), "bar_lyrics", Icon::Lyrics, 0.5, self.page == Page::Lyrics, true).on_hover_text("Lyrics").clicked() {
            self.actions.push(Action::ToggleLyrics);
        }
        if widgets::icon_button(ui, slot(1.0), "bar_queue", Icon::Queue, 0.5, false, true).on_hover_text("Queue").clicked() {
            self.actions.push(Action::ShowPlayer(PlayerTab::NextUp));
        }
        if widgets::icon_button(ui, slot(2.0), "bar_mini", Icon::MiniPlayer, 0.5, false, true).on_hover_text("Mini player").clicked() {
            self.actions.push(Action::ToggleMini);
        }
        let slider = Rect::from_min_size(pos2(slot(3.0).right() + 4.0, cy - 3.5), vec2(74.0, 7.0));
        self.volume(ui, slot(3.0), (!tiny).then_some(slider), "bar");
        ui.painter().rect_stroke(rect, RADIUS, Stroke::new(1.0, white(0.09)), StrokeKind::Inside);
    }

    pub fn heart_button(&mut self, ui: &mut Ui, r: Rect, id: &str, song: usize) {
        let liked = self.is_liked(song);
        let icon = if liked { Icon::HeartFilled } else { Icon::Heart };
        let tip = if liked { "Remove from Liked songs" } else { "Add to Liked songs" };
        if widgets::icon_button(ui, r, id, icon, 0.5, liked, true).on_hover_text(tip).clicked() {
            self.actions.push(Action::ToggleLike(song));
        }
    }

    /// Shuffle, previous, play, next and repeat around `center`; `gap` is between the buttons.
    pub fn transport(&mut self, ui: &mut Ui, center: egui::Pos2, play_size: f32, gap: f32, id: &str) {
        let current = self.current().is_some();
        let can_start = !self.queue.is_empty() || !self.visible_list().is_empty();
        let k = play_size / 44.0;
        let repeat_icon = if self.repeat == Repeat::One { Icon::RepeatOne } else { Icon::Repeat };
        let row = [
            (-2.0, "shuffle", Icon::Shuffle, 19.0, self.shuffle, true, Action::ToggleShuffle),
            (-1.0, "prev", Icon::Previous, 24.0, true, current, Action::Previous),
            (1.0, "next", Icon::Next, 24.0, true, current, Action::Next),
            (2.0, "repeat", repeat_icon, 19.0, self.repeat != Repeat::Off, true, Action::CycleRepeat),
        ];
        for (i, name, icon, size, active, enabled, action) in row {
            let side = 40.0 * k.min(1.4);
            let r = Rect::from_center_size(center + vec2(i * gap, 0.0), vec2(side, side));
            if widgets::icon_button(ui, r, (id, name), icon, size * k.min(1.6) / side, active, enabled).clicked() {
                self.actions.push(action);
            }
        }
        let play = Rect::from_center_size(center, vec2(play_size, play_size));
        if widgets::play_button(ui, play, &format!("{id}_play"), self.is_playing(), self.is_loading(), can_start).clicked() {
            self.actions.push(Action::TogglePlay);
        }
    }

    /// Progress bar of the song. Returns the shown time, the length, and whether the pointer is on it.
    pub fn seek_bar(&mut self, ui: &mut Ui, bar: Rect, id: &str) -> (f32, f32, bool) {
        let duration = self.current_track().and_then(|t| t.duration).map_or(0.0, |d| d.as_secs_f32());
        let position = self.position().min(duration);
        let shown = self.seek_drag.unwrap_or(position);
        let frac = if duration > 0.0 { shown / duration } else { 0.0 };
        let (resp, value) = widgets::slider(ui, bar, id, frac, duration > 0.0);
        if let Some(v) = value {
            self.seek_drag = Some(v * duration);
        }
        if (resp.drag_stopped() || resp.clicked()) && duration > 0.0 {
            self.actions.push(Action::Seek(self.seek_drag.unwrap_or(position)));
        }
        (self.seek_drag.unwrap_or(shown), duration, resp.hovered() || resp.dragged())
    }

    pub fn volume(&mut self, ui: &mut Ui, button: Rect, bar: Option<Rect>, id: &str) {
        let muted = self.muted || self.store.volume == 0.0;
        let icon = if muted { Icon::VolumeMuted } else { Icon::Volume };
        if widgets::icon_button(ui, button, (id, "mute"), icon, 0.5, false, true).on_hover_text(if self.muted { "Unmute" } else { "Mute" }).clicked() {
            self.actions.push(Action::ToggleMute);
        }
        let Some(bar) = bar else { return };
        let shown = if self.muted { 0.0 } else { self.store.volume };
        let (resp, value) = widgets::slider(ui, bar, (id, "volume"), shown, true);
        if let Some(v) = value {
            self.actions.push(Action::SetVolume(v, false));
        }
        if resp.drag_stopped() || resp.clicked() {
            self.actions.push(Action::SetVolume(value.unwrap_or(self.store.volume), true));
        }
    }
}
