//! The Now playing page: the cover fills the left side and dissolves into its own color;
//! controls, the queue, recent songs and credits are on the right.

use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, Page, PlayerTab, SigilApp};
use crate::art;
use crate::icons::{self, Icon};
use crate::theme::{self, TEXT, white};
use crate::widgets;

const ROW_H: f32 = 58.0;
/// Secondary text on the colored background.
pub const SOFT_ON_COLOR: Color32 = Color32::from_rgba_premultiplied(199, 195, 203, 218);

impl SigilApp {
    /// The colored background of the full pages.
    pub fn color_backdrop(&mut self, ui: &Ui, full: Rect) {
        let c = self.cover_color(ui.ctx());
        art::diagonal(ui.painter(), full, c, c.lerp_to_gamma(Color32::BLACK, 0.62));
    }

    /// Round button at the top left that leaves a full page.
    pub fn leave_button(&mut self, ui: &mut Ui, full: Rect) {
        let r = Rect::from_min_size(full.min + vec2(16.0, 16.0), vec2(48.0, 48.0));
        let fill = Color32::from_rgba_unmultiplied(12, 11, 14, 140);
        if widgets::round_button(ui, r, "leave_page", Icon::Down, 22.0, fill, TEXT).on_hover_text("Back (Esc)").clicked() {
            self.actions.push(if self.can_go_back() { Action::Back } else { Action::Navigate(Page::Home) });
        }
    }

    pub fn player_page(&mut self, ui: &mut Ui, full: Rect) {
        self.color_backdrop(ui, full);
        let k = full.width() / 1360.0;
        let text = !self.store.prefs.np_hide_text;
        let Some(song) = self.current() else {
            let mark = Rect::from_center_size(full.center() - vec2(0.0, 60.0), vec2(220.0, 220.0));
            art::mark(ui.painter(), mark);
            theme::text(ui.painter(), pos2(full.center().x, mark.bottom() + 50.0), Align2::CENTER_CENTER, "Nothing playing", theme::bold(44.0), TEXT);
            theme::text(ui.painter(), pos2(full.center().x, mark.bottom() + 92.0), Align2::CENTER_CENTER, "Pick a song to start listening.", theme::semibold(17.0), SOFT_ON_COLOR);
            self.leave_button(ui, full);
            return;
        };
        let t = self.songs[song].clone();
        let art_w = if text { 900.0 * k } else { full.width() };
        let pic = Rect::from_min_size(full.min, vec2(art_w, full.height()));
        self.hero(ui, pic, song, 0.4, |u, _| if text { 1.0 - art::ease(0.6, 1.0, u) } else { 1.0 });
        if self.store.visualizer {
            let vis = Rect::from_min_max(pos2(full.left() + 28.0, full.bottom() - 110.0), pos2(full.left() + 540.0 * k, full.bottom() - 26.0));
            widgets::bars(ui.painter(), vis, &self.spectrum.clone(), white(0.5));
        }
        self.leave_button(ui, full);
        if !text {
            // Only the cover: a menu to get the rest back.
            let r = Rect::from_min_size(full.min + vec2(72.0, 16.0), vec2(48.0, 48.0));
            self.player_menu(ui, r, Color32::from_rgba_unmultiplied(12, 11, 14, 140), song);
            return;
        }

        let col = Rect::from_min_max(pos2(full.left() + 868.0 * k, full.top() + 84.0), pos2(full.right() - 40.0, full.bottom() - 28.0));
        let w = col.width();
        let p = ui.painter().clone();
        let centered = self.store.prefs.np_title_center;
        let place = |g: &egui::Galley, room: f32| if centered { col.left() + (room - g.size().x).max(0.0) / 2.0 } else { col.left() };
        let g = theme::fit(ui, &t.title, theme::bold, 68.0, 30.0, TEXT, w - 70.0);
        // Shorter titles than 68 points stand on the same line.
        p.galley(pos2(place(&g, w - 70.0) - 2.0, col.top() + 74.0 - g.size().y * 0.94), g, TEXT);
        let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::semibold(21.0), SOFT_ON_COLOR, w - 70.0);
        p.galley(pos2(place(&g, w - 70.0), col.top() + 76.0), g, SOFT_ON_COLOR);
        let heart = Rect::from_center_size(pos2(col.right() - 27.0, col.top() + 52.0), vec2(54.0, 54.0));
        p.circle_filled(heart.center(), 27.0, white(0.14));
        self.heart_button(ui, heart, "np_like", song);

        let bar = Rect::from_min_size(pos2(col.left(), col.top() + 139.0), vec2(w, 16.0));
        let (shown, duration, _) = self.seek_bar(ui, bar, "np_seek");
        theme::text(&p, pos2(bar.left(), bar.bottom() + 17.0), Align2::LEFT_CENTER, widgets::fmt_time(shown), theme::semibold(14.0), SOFT_ON_COLOR);
        theme::text(&p, pos2(bar.right(), bar.bottom() + 17.0), Align2::RIGHT_CENTER, widgets::fmt_time(duration), theme::semibold(14.0), SOFT_ON_COLOR);
        self.transport(ui, pos2(col.center().x, bar.bottom() + 80.0), 92.0, (w - 56.0) / 4.0, "np");

        // Lyrics, audio, full screen and more; volume on the right.
        let y = bar.bottom() + 146.0;
        let slot = |i: f32| Rect::from_min_size(pos2(col.left() + i * 54.0, y), vec2(48.0, 48.0));
        let fill = white(0.12);
        if widgets::round_button(ui, slot(0.0), "np_lyrics", Icon::Lyrics, 21.0, fill, TEXT).on_hover_text("Lyrics").clicked() {
            self.actions.push(Action::ToggleLyrics);
        }
        if widgets::round_button(ui, slot(1.0), "np_audio", Icon::Sliders, 21.0, fill, TEXT).on_hover_text("Speed, effects and equalizer").clicked() {
            self.settings_tab = 0;
            self.actions.push(Action::Navigate(Page::Settings));
        }
        if widgets::round_button(ui, slot(2.0), "np_karaoke", Icon::Expand, 20.0, fill, TEXT).on_hover_text("Fullscreen karaoke").clicked() {
            self.actions.push(Action::ToggleKaraoke);
        }
        self.player_menu(ui, slot(3.0), fill, song);
        let vol = Rect::from_center_size(pos2((col.right() - 200.0).max(slot(3.0).right() + 26.0), y + 24.0), vec2(44.0, 44.0));
        self.volume(ui, vol, Some(Rect::from_min_max(pos2(vol.right() + 2.0, y + 19.0), pos2(col.right(), y + 29.0))), "np");

        // Next up, recently played, credits.
        let card = Rect::from_min_max(pos2(col.left(), y + 68.0), col.max);
        p.rect_filled(card, 30, Color32::from_black_alpha(82));
        let mut tabs = vec![(PlayerTab::NextUp, "Next up"), (PlayerTab::Recent, "Recently played")];
        if self.store.prefs.show_credits {
            tabs.push((PlayerTab::Credits, "Credits"));
        } else if self.player_tab == PlayerTab::Credits {
            self.player_tab = PlayerTab::NextUp;
        }
        let mut x = card.left() + 10.0;
        for (tab, label) in tabs {
            let g = theme::line(ui, label, theme::semibold(15.0), TEXT, 200.0);
            let r = Rect::from_min_size(pos2(x, card.top() + 10.0), vec2(g.size().x + 28.0, 44.0));
            let on = self.player_tab == tab;
            let resp = widgets::area_button(ui, r, ("np_tab", label), 22, if on { white(0.17) } else { Color32::TRANSPARENT }, white(if on { 0.17 } else { 0.08 }));
            p.galley(r.center() - g.size() / 2.0, g, TEXT);
            if resp.clicked() {
                self.player_tab = tab;
            }
            x = r.right() + 2.0;
        }
        let body = Rect::from_min_max(pos2(card.left() + 10.0, card.top() + 60.0), card.max - vec2(10.0, 10.0));
        match self.player_tab {
            PlayerTab::NextUp => self.next_up(ui, body),
            PlayerTab::Recent => {
                let recent = self.recent_songs();
                if recent.is_empty() {
                    note(ui, body, "Songs you play will show up here.");
                }
                if let Some((i, _)) = self.tile_list(ui, body, "recent", &recent, None) {
                    self.actions.push(Action::PlayList(recent, i));
                }
            }
            PlayerTab::Credits => self.credits(ui, body, &t),
        }
    }

    fn player_menu(&mut self, ui: &mut Ui, r: Rect, fill: Color32, song: usize) {
        let resp = widgets::round_button(ui, r, "np_more", Icon::More, 21.0, fill, TEXT).on_hover_text("More");
        egui::Popup::menu(&resp).frame(widgets::menu_frame()).show(|ui| {
            self.song_menu(ui, song, None);
            ui.separator();
            if ui.button("Search the lyrics again").clicked() {
                self.actions.push(Action::RefetchLyrics);
            }
            let tr = if self.store.prefs.lyrics_translate { "Hide translation" } else { "Translate lyrics" };
            if ui.button(tr).clicked() {
                self.store.prefs.lyrics_translate = !self.store.prefs.lyrics_translate;
                self.actions.push(Action::Save);
            }
            if ui.button("Mini player").clicked() {
                self.actions.push(Action::ToggleMini);
            }
            let hide = if self.store.prefs.np_hide_text { "Show controls" } else { "Show only the cover" };
            if ui.button(hide).clicked() {
                self.store.prefs.np_hide_text = !self.store.prefs.np_hide_text;
                self.actions.push(Action::Save);
            }
        });
    }

    fn next_up(&mut self, ui: &mut Ui, body: Rect) {
        // Autoplay switch below the list.
        let foot = Rect::from_min_max(pos2(body.left(), body.bottom() - 40.0), body.max);
        let on = self.store.prefs.autoplay;
        let msg = if on { "Autoplay is on: similar songs follow" } else { "Autoplay is off" };
        let g = theme::line(ui, msg, theme::semibold(13.0), SOFT_ON_COLOR, foot.width() - 76.0);
        ui.painter().galley(pos2(foot.left() + 8.0, foot.center().y - g.size().y / 2.0), g, SOFT_ON_COLOR);
        let sw = Rect::from_center_size(pos2(foot.right() - 33.0, foot.center().y), vec2(50.0, 30.0));
        if widgets::switch(ui, sw, "queue_autoplay", on) {
            self.store.prefs.autoplay = !on;
            self.actions.push(Action::Save);
        }
        let body = body.with_max_y(foot.top() - 4.0);
        let start = self.queue_pos.map_or(self.queue.len(), |p| p + 1);
        let songs: Vec<usize> = self.queue[start.min(self.queue.len())..].to_vec();
        if songs.is_empty() {
            note(ui, body, "Nothing after this song yet.");
        }
        if let Some((i, remove)) = self.tile_list(ui, body, "queue", &songs, Some("Remove from queue")) {
            self.actions.push(if remove { Action::RemoveFromQueue(start + i) } else { Action::PlayQueuePos(start + i) });
        }
    }

    /// Scrolling list of songs. Returns the clicked row, with true when `extra` (an entry of its
    /// right-click menu) was chosen instead.
    fn tile_list(&mut self, ui: &mut Ui, body: Rect, id: &str, songs: &[usize], extra: Option<&str>) -> Option<(usize, bool)> {
        let ctx = ui.ctx().clone();
        let mut picked = None;
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body);
        egui::ScrollArea::vertical().id_salt(("tiles", id)).auto_shrink([false, false]).show_viewport(&mut child, |ui, viewport| {
            ui.set_height(songs.len() as f32 * ROW_H);
            let o = ui.min_rect().min;
            let first = (viewport.top() / ROW_H).floor().max(0.0) as usize;
            let last = ((viewport.bottom() / ROW_H).ceil().max(0.0) as usize).min(songs.len());
            for (i, &song) in songs.iter().enumerate().take(last).skip(first) {
                let r = Rect::from_min_size(pos2(o.x, o.y + i as f32 * ROW_H), vec2(body.width(), ROW_H));
                let resp = ui.interact(r, Id::unique((id, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if resp.hovered() {
                    ui.painter().rect_filled(r, 20, white(0.09));
                }
                let t = self.songs[song].clone();
                let thumb = Rect::from_min_size(pos2(r.left() + 8.0, r.center().y - 22.0), vec2(44.0, 44.0));
                let cover = self.cover(&ctx, song);
                widgets::paint_cover(ui, thumb, cover.as_ref(), 13);
                let x = thumb.right() + 12.0;
                let w = r.right() - 58.0 - x;
                let g = theme::line(ui, &t.title, theme::semibold(16.0), TEXT, w);
                ui.painter().galley(pos2(x, r.center().y - 20.0), g, TEXT);
                let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::semibold(13.0), SOFT_ON_COLOR, w);
                ui.painter().galley(pos2(x, r.center().y + 2.0), g, SOFT_ON_COLOR);
                let dur = t.duration.map(|d| widgets::fmt_time(d.as_secs_f32())).unwrap_or_default();
                theme::text(ui.painter(), pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, dur, theme::semibold(13.0), SOFT_ON_COLOR);
                resp.context_menu(|ui| {
                    if extra.is_some_and(|label| ui.button(label).clicked()) {
                        picked = Some((i, true));
                    }
                    self.song_menu(ui, song, None);
                });
                if resp.clicked() {
                    picked = Some((i, false));
                }
            }
        });
        picked
    }

    fn credits(&mut self, ui: &mut Ui, body: Rect, t: &crate::library::Track) {
        let mut lines: Vec<(String, String)> = Vec::new();
        if !t.artist.trim().is_empty() {
            lines.push(("Main artist".into(), t.artist.clone()));
        }
        lines.extend(t.credits.iter().map(|(name, role)| (role.to_string(), name.clone())));
        if !t.album.trim().is_empty() {
            lines.push(("Album".into(), t.album.clone()));
        }
        if let Some(y) = &t.year {
            lines.push(("Year".into(), y.to_string()));
        }
        lines.push(("Source".into(), t.source().map_or("File on this PC", |s| s.label()).into()));
        let mut child = ui.new_child(UiBuilder::new().max_rect(body));
        child.set_clip_rect(body);
        egui::ScrollArea::vertical().id_salt("credits").auto_shrink([false, false]).show(&mut child, |ui| {
            for (role, name) in lines {
                let (r, _) = ui.allocate_exact_size(vec2(body.width(), 46.0), Sense::hover());
                theme::text(ui.painter(), pos2(r.left() + 10.0, r.top() + 11.0), Align2::LEFT_CENTER, role, theme::semibold(13.0), SOFT_ON_COLOR);
                let g = theme::line(ui, &name, theme::semibold(16.0), TEXT, r.width() - 20.0);
                ui.painter().galley(pos2(r.left() + 10.0, r.top() + 20.0), g, TEXT);
            }
        });
    }
}

fn note(ui: &Ui, body: Rect, text: &str) {
    icons::paint(ui.painter(), Rect::from_center_size(pos2(body.left() + 20.0, body.top() + 24.0), vec2(20.0, 20.0)), Icon::Queue, SOFT_ON_COLOR);
    theme::text(ui.painter(), pos2(body.left() + 42.0, body.top() + 24.0), Align2::LEFT_CENTER, text, theme::semibold(15.0), SOFT_ON_COLOR);
}
