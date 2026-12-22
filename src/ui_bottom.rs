//! Bottom bar: current song, transport, progress, and the right-hand icon groups.

use eframe::egui::{Align2, Color32, Rect, Ui, pos2, vec2};

use crate::app::{Action, Overlay, Repeat, RightView, SigilApp};
use crate::icons::{self, Icon};
use crate::theme::{self, white};
use crate::widgets::{self, DIM};

const GROUP: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1B);

impl SigilApp {
    pub fn bottom_bar(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let wave = Rect::from_min_max(pos2(rect.left(), rect.top() + 6.0), rect.max);
        let level = self.level();
        if self.store.prefs.bar_wave {
            widgets::wave_amp(&ui.painter_at(rect), wave, white(0.05 + level * 0.05), 0.2, level);
        }

        let cy = rect.center().y;
        let current = self.current();

        // Left: cover, title, artist, like, more.
        let thumb = Rect::from_min_size(pos2(rect.left() + 7.0, cy - 29.0), vec2(58.0, 58.0));
        let cover = current.and_then(|s| self.cover(&ctx, s));
        widgets::paint_cover(ui, thumb, cover.as_ref(), 6);

        let controls_left = rect.center().x - 120.0;
        let x = thumb.right() + 12.0;
        let heart = Rect::from_center_size(pos2((x + 290.0).min(controls_left - 80.0), cy), vec2(28.0, 28.0));
        let text_w = heart.left() - 12.0 - x;
        match self.current_track() {
            Some(t) => {
                let g = theme::line(ui, &t.title, theme::semibold(16.0), Color32::WHITE, text_w);
                ui.painter().galley(pos2(x, cy - 21.0), g, Color32::WHITE);
                let badge = Rect::from_center_size(pos2(x + 6.0, cy + 12.0), vec2(11.0, 11.0));
                match t.source() {
                    Some(src) => widgets::source_badge(ui.painter(), badge, src),
                    None => icons::paint(ui.painter(), badge, Icon::Disk, DIM),
                }
                let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(14.5), DIM, text_w - 16.0);
                ui.painter().galley(pos2(x + 16.0, cy + 2.0), g, DIM);
            }
            None => {
                ui.painter().text(pos2(x, cy), Align2::LEFT_CENTER, "Nothing playing", theme::regular(15.0), DIM);
            }
        }
        if let Some(song) = current {
            let liked = self.is_liked(song);
            let icon = if liked { Icon::HeartFilled } else { Icon::Heart };
            if widgets::icon_button(ui, heart, "bar_heart", icon, 0.7, false, true)
                .on_hover_text(if liked { "Remove from Liked songs" } else { "Add to Liked songs" })
                .clicked()
            {
                self.actions.push(Action::ToggleLike(song));
            }
            let more = Rect::from_center_size(heart.center() + vec2(43.0, 0.0), vec2(28.0, 28.0));
            if widgets::icon_button(ui, more, "bar_more", Icon::More, 0.7, false, true).on_hover_text("Show file in Explorer").clicked() {
                self.actions.push(Action::RevealFile(song));
            }
        }

        // Center: transport.
        let has_queue = !self.queue.is_empty();
        let can_start = has_queue || !self.visible_list().is_empty();
        let cx = rect.center().x;
        let ty = rect.top() + 27.0;
        let small = vec2(30.0, 30.0);
        let repeat_icon = if self.repeat == Repeat::One { Icon::RepeatOne } else { Icon::Repeat };
        let row = [
            (-88.0, "shuffle", Icon::Shuffle, self.shuffle, true, Action::ToggleShuffle),
            (-46.0, "prev", Icon::Previous, false, current.is_some(), Action::Previous),
            (46.0, "next", Icon::Next, false, current.is_some(), Action::Next),
            (88.0, "repeat", repeat_icon, self.repeat != Repeat::Off, true, Action::CycleRepeat),
        ];
        for (dx, id, icon, active, enabled, action) in row {
            let r = Rect::from_center_size(pos2(cx + dx, ty), small);
            if widgets::icon_button(ui, r, id, icon, 0.72, active, enabled).clicked() {
                self.actions.push(action);
            }
        }
        let play = Rect::from_center_size(pos2(cx, ty), vec2(36.0, 36.0));
        let play_icon = if self.is_playing() { Icon::Pause } else { Icon::Play };
        let resp = widgets::icon_button(ui, play, "play", play_icon, 0.82, false, can_start);
        // The play button is always full white in Riff.
        if self.store.prefs.play_button_bg {
            let fill = if !can_start { white(0.35) } else if resp.hovered() { white(0.88) } else { Color32::WHITE };
            ui.painter().circle_filled(play.center(), 18.0, fill);
            let shift = if !self.is_playing() { vec2(1.5, 0.0) } else { vec2(0.0, 0.0) };
            icons::paint(ui.painter(), Rect::from_center_size(play.center() + shift, play.size() * 0.5), play_icon, Color32::BLACK);
        } else if can_start && !resp.hovered() {
            icons::paint(ui.painter(), Rect::from_center_size(play.center(), play.size() * 0.82), play_icon, Color32::WHITE);
        }
        if self.is_loading() {
            let t = ui.input(|i| i.time);
            ui.painter().rect_filled(play.expand(2.0), 18, crate::left_bg());
            widgets::spinner(ui.painter(), play.center(), 13.0, Color32::WHITE, t);
        }
        if resp.clicked() {
            self.actions.push(Action::TogglePlay);
        }

        // Progress.
        let duration = self.current_track().and_then(|t| t.duration).map(|d| d.as_secs_f32()).unwrap_or(0.0);
        let position = self.position().min(duration);
        let shown = self.seek_drag.unwrap_or(position);
        let bar_w = (rect.width() * 0.3).clamp(260.0, 430.0);
        let bar = Rect::from_center_size(pos2(cx, rect.top() + 63.0), vec2(bar_w, 3.0));
        let frac = if duration > 0.0 { shown / duration } else { 0.0 };
        let (resp, value) = widgets::thin_slider(ui, bar, "seek", frac, current.is_some() && duration > 0.0);
        if let Some(v) = value {
            self.seek_drag = Some(v * duration);
        }
        if (resp.drag_stopped() || resp.clicked()) && duration > 0.0 {
            let target = self.seek_drag.unwrap_or(position);
            self.actions.push(Action::Seek(target));
        }
        if resp.hovered() || resp.dragged() || (self.store.prefs.always_show_times && current.is_some()) {
            let p = ui.painter();
            p.text(pos2(bar.left() - 10.0, bar.center().y), Align2::RIGHT_CENTER, widgets::fmt_time(shown), theme::regular(12.0), DIM);
            p.text(pos2(bar.right() + 10.0, bar.center().y), Align2::LEFT_CENTER, widgets::fmt_time(duration), theme::regular(12.0), DIM);
        }

        // Right: [lyrics, queue, now playing] [volume].
        let g2 = Rect::from_min_size(pos2(rect.right() - 12.0 - 183.0, cy - 18.0), vec2(183.0, 36.0));
        let g1 = Rect::from_min_size(pos2(g2.left() - 8.0 - 102.0, cy - 18.0), vec2(102.0, 36.0));
        ui.painter().rect_filled(g1, 10, GROUP);
        ui.painter().rect_filled(g2, 10, GROUP);

        let slot = |i: f32| Rect::from_center_size(pos2(g1.left() + 18.0 + i * 33.0, cy), vec2(28.0, 28.0));
        let lyr_open = self.page == crate::app::Page::Lyrics;
        if widgets::icon_button(ui, slot(0.0), "lyrics", Icon::Mic, 0.66, lyr_open, true).on_hover_text("Lyrics").clicked() {
            self.actions.push(Action::ToggleLyrics);
        }
        let queue_open = self.store.right_panel && self.right_view == RightView::Queue;
        if widgets::icon_button(ui, slot(1.0), "bar_queue", Icon::Queue, 0.66, queue_open, true).on_hover_text("Queue").clicked() {
            self.actions.push(Action::ShowRight(RightView::Queue));
        }
        let np_open = self.store.right_panel && self.right_view == RightView::NowPlaying;
        if widgets::icon_button(ui, slot(2.0), "bar_panel", Icon::Sidebar, 0.66, np_open, true).on_hover_text("Now playing view").clicked() {
            self.actions.push(Action::ShowRight(RightView::NowPlaying));
        }

        let audio = Rect::from_center_size(pos2(g2.left() + 20.0, cy), vec2(28.0, 28.0));
        self.audio_toggles.push(audio);
        if widgets::icon_button(ui, audio, "audio", Icon::Wave, 0.66, self.overlay == Overlay::Audio || self.sleep.is_some(), true).on_hover_text("Audio").clicked() {
            self.toggle_overlay(Overlay::Audio);
        }
        let vol_btn = Rect::from_center_size(pos2(audio.right() + 18.0, cy), vec2(28.0, 28.0));
        let muted = self.muted || self.store.volume == 0.0;
        if widgets::icon_button(ui, vol_btn, "mute", if muted { Icon::VolumeMuted } else { Icon::Volume }, 0.66, false, true)
            .on_hover_text(if self.muted { "Unmute" } else { "Mute" })
            .clicked()
        {
            self.actions.push(Action::ToggleMute);
        }
        let vol_bar = Rect::from_min_size(pos2(vol_btn.right() + 8.0, cy - 2.0), vec2(g2.right() - 14.0 - vol_btn.right() - 8.0, 4.0));
        let shown_vol = if self.muted { 0.0 } else { self.store.volume };
        let (resp, value) = widgets::thin_slider(ui, vol_bar, "volume", shown_vol, true);
        if let Some(v) = value {
            self.actions.push(Action::SetVolume(v, false));
        }
        if resp.drag_stopped() || resp.clicked() {
            self.actions.push(Action::SetVolume(value.unwrap_or(self.store.volume), true));
        }
    }
}
