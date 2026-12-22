//! Center: Home ("Jump back in") and song-list pages (folder, liked songs, playlists).

use std::time::Duration;

use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, Modal, Page, SigilApp};
use crate::icons::{self, Icon};
use crate::theme::{self, ON_SURFACE, white};
use crate::widgets::{self, DIM};

const ROW_H: f32 = 50.0;
const LIST_CARD: Color32 = Color32::from_rgb(0x12, 0x12, 0x13);

impl SigilApp {
    pub fn center(&mut self, ui: &mut Ui, rect: Rect) {
        match self.page.clone() {
            Page::Home => self.home(ui, rect),
            Page::Liked => {
                let list = self.liked_songs();
                self.song_page(ui, rect, "liked", Header::Liked, list);
            }
            Page::Folder(folder) => {
                let Some(pl) = self.playlists.iter().find(|p| p.folder == folder) else { return };
                let header = Header::Folder { folder: folder.clone(), name: pl.name.clone(), scanning: pl.scanning };
                let list = pl.tracks.clone();
                self.song_page(ui, rect, &folder.display().to_string(), header, list);
            }
            Page::Playlist(id) => {
                let Some(pl) = self.store.playlists.iter().find(|p| p.id == id) else { return };
                let header = Header::Playlist { id, name: pl.name.clone(), source: pl.source_url.clone() };
                let list = self.saved_playlist(id);
                self.song_page(ui, rect, &format!("pl{id}"), header, list);
            }
            Page::Mix(i) => {
                let Some(m) = self.mixes.get(i) else { return };
                let header = Header::Mix { index: i, name: m.name.clone(), artists: m.artists.clone() };
                let list = m.songs.clone();
                self.song_page(ui, rect, &format!("mix{i}"), header, list);
            }
            Page::Lyrics => self.lyrics_page(ui, rect),
        }
    }

    // ------------------------------------------------------------------- home

    fn home(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let jump = self.store.prefs.jump_back_in;
        let mut rect = rect;
        if self.store.prefs.daily_mix && !self.mixes.is_empty() {
            let strip = if jump { Rect::from_min_max(pos2(rect.left(), rect.bottom() - 200.0), rect.max) } else { rect };
            self.mix_strip(ui, strip, !jump);
            if !jump {
                return;
            }
            rect = Rect::from_min_max(rect.min, pos2(rect.right(), strip.top()));
        } else if !jump {
            let msg = if self.mix_loading { "Making your Daily Mixes\u{2026}" } else { "Turn on Jump back in or Daily Mix in Settings." };
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, msg, theme::regular(15.0), DIM);
            return;
        }
        let items = self.home_items();
        let p = ui.painter_at(rect);

        let card = (rect.width() * 0.42).min(316.0).min(rect.height() - 300.0).max(150.0);
        let block_h = card + 190.0;
        let top = rect.center().y - block_h / 2.0 - 10.0;
        let cx = rect.center().x;

        p.text(pos2(cx, top + 14.0), Align2::CENTER_CENTER, "Jump back in", theme::bold(23.0), ON_SURFACE);
        let card_cy = top + 52.0 + card / 2.0;

        if items.is_empty() {
            let r = Rect::from_center_size(pos2(cx, card_cy), vec2(card, card));
            p.rect_filled(r, 16, Color32::from_rgb(0x1A, 0x1A, 0x1C));
            icons::paint(&p, Rect::from_center_size(r.center(), r.size() * 0.3), Icon::Note, Color32::from_rgb(0x55, 0x55, 0x58));
            p.text(pos2(cx, r.bottom() + 44.0), Align2::CENTER_CENTER, "Nothing here yet", theme::semibold(30.0), ON_SURFACE);
            p.text(pos2(cx, r.bottom() + 150.0), Align2::CENTER_CENTER, "Or search YouTube Music and SoundCloud at the top.", theme::regular(15.0), DIM);
            let btn = Rect::from_center_size(pos2(cx, r.bottom() + 100.0), vec2(170.0, 40.0));
            if widgets::area_button(ui, btn, "home_add", 20, Color32::WHITE, white(0.85)).clicked() {
                self.actions.push(Action::AddFolder);
            }
            ui.painter().text(btn.center(), Align2::CENTER_CENTER, "Add a folder", theme::semibold(15.0), Color32::BLACK);
            return;
        }

        self.carousel = self.carousel.min(items.len() - 1);
        let pos = ctx.animate_value_with_time(Id::unique("carousel_pos"), self.carousel as f32, self.anim(0.35));
        if (pos - self.carousel as f32).abs() > 0.001 {
            ctx.request_repaint();
        }

        // Mouse wheel over the carousel steps through it.
        let band = Rect::from_center_size(pos2(cx, card_cy), vec2(rect.width(), card));
        let hovered = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|h| band.contains(h));
        if hovered {
            // One step per wheel notch, from the raw events (smooth scrolling would repeat it).
            let step: f32 = ctx.input(|i| {
                i.raw
                    .events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MouseWheel { delta, .. } => Some(if delta.y.abs() > delta.x.abs() { -delta.y } else { -delta.x }),
                        _ => None,
                    })
                    .sum()
            });
            if step > 0.5 && self.carousel + 1 < items.len() {
                self.actions.push(Action::SetCarousel(self.carousel + 1));
            } else if step < -0.5 && self.carousel > 0 {
                self.actions.push(Action::SetCarousel(self.carousel - 1));
            }
        }

        // Far cards first so the centered one is drawn on top.
        let mut order: Vec<usize> = (0..items.len()).filter(|&i| (i as f32 - pos).abs() < 2.6).collect();
        order.sort_by(|a, b| (*b as f32 - pos).abs().total_cmp(&(*a as f32 - pos).abs()));
        let clip = ui.painter().clip_rect();
        ui.set_clip_rect(rect);
        for i in order {
            let d = i as f32 - pos;
            let near = d.abs().min(1.0);
            let size = card * (1.0 - 0.28 * near);
            let r = Rect::from_center_size(pos2(cx + d * card * 1.2, card_cy), vec2(size, size));
            let song = items[i];
            let cover = self.cover(&ctx, song);

            widgets::paint_cover_blurred(ui, r, cover.as_ref(), 16);
            let sharp = (1.0 - d.abs() * 2.0).clamp(0.0, 1.0);
            if sharp > 0.0 {
                if let Some(c) = &cover {
                    egui::Image::new(&c.texture)
                        .corner_radius(16)
                        .tint(Color32::from_white_alpha((sharp * 255.0) as u8))
                        .paint_at(ui, r);
                } else {
                    widgets::paint_cover(ui, r, None, 16);
                }
            }

            let resp = ui.interact(r, Id::unique(("carousel", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            if i == self.carousel {
                if resp.hovered() {
                    let play = Rect::from_center_size(r.right_bottom() - vec2(36.0, 36.0), vec2(48.0, 48.0));
                    ui.painter().circle_filled(play.center(), 24.0, Color32::WHITE);
                    let playing_this = self.current() == Some(song) && self.is_playing();
                    icons::paint(ui.painter(), play.shrink(14.0), if playing_this { Icon::Pause } else { Icon::Play }, Color32::BLACK);
                }
                if resp.clicked() {
                    if self.current() == Some(song) {
                        self.actions.push(Action::TogglePlay);
                    } else {
                        self.actions.push(Action::PlayList(items.clone(), i));
                    }
                }
            } else if resp.clicked() {
                self.actions.push(Action::SetCarousel(i));
            }
        }
        ui.set_clip_rect(clip);

        // Title and artist of the centered card.
        if let Some(t) = items.get(pos.round() as usize).and_then(|&s| self.songs.get(s)) {
            let w = rect.width() - 48.0;
            let g = theme::line(ui, &t.title, theme::semibold(46.0), Color32::WHITE, w);
            let ty = card_cy + card / 2.0 + 18.0;
            ui.painter().galley(pos2(cx - g.size().x / 2.0, ty), g, Color32::WHITE);
            let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(30.0), DIM, w);
            ui.painter().galley(pos2(cx - g.size().x / 2.0, ty + 60.0), g, DIM);
        }
    }

    /// "Made for you": the Daily Mix tiles. `grid` wraps them in big tiles (Home without Jump back in).
    fn mix_strip(&mut self, ui: &mut Ui, rect: Rect, grid: bool) {
        let ctx = ui.ctx().clone();
        let pad = 24.0;
        ui.painter().text(pos2(rect.left() + pad, rect.top() + 20.0), Align2::LEFT_CENTER, "Made for you", theme::bold(20.0), Color32::WHITE);
        let tile = if grid { 176.0 } else { 118.0 };
        let gap = 18.0;
        let per_row = (((rect.width() - 2.0 * pad + gap) / (tile + gap)).floor() as usize).max(1);
        let clip = ui.clip_rect();
        ui.set_clip_rect(rect);
        for i in 0..self.mixes.len() {
            let (row, col) = if grid { (i / per_row, i % per_row) } else { (0, i) };
            let art = Rect::from_min_size(pos2(rect.left() + pad + col as f32 * (tile + gap), rect.top() + 42.0 + row as f32 * (tile + 64.0)), vec2(tile, tile));
            if art.left() > rect.right() {
                break;
            }
            let (name, artists, songs) = (self.mixes[i].name.clone(), self.mixes[i].artists.clone(), self.mixes[i].songs.clone());
            let cover = songs.first().and_then(|&s| self.cover(&ctx, s));
            widgets::mix_tile(ui, art, cover.as_ref(), i, &name, 8);
            let resp = ui.interact(art, Id::unique(("mix_tile", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let g = theme::line(ui, &artists, theme::regular(12.5), DIM, tile);
            ui.painter().galley(pos2(art.left(), art.bottom() + 8.0), g, DIM);
            let mut played = false;
            if resp.hovered() {
                let play = Rect::from_center_size(art.right_bottom() - vec2(22.0, tile * 0.24 + 20.0), vec2(36.0, 36.0));
                ui.painter().circle_filled(play.center(), 18.0, theme::accent());
                icons::paint(ui.painter(), play.shrink(11.0), Icon::Play, Color32::BLACK);
                if resp.clicked() && ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| play.contains(p)) {
                    self.actions.push(Action::PlayList(songs.clone(), 0));
                    played = true;
                }
            }
            if resp.clicked() && !played {
                self.actions.push(Action::Navigate(Page::Mix(i)));
            }
        }
        ui.set_clip_rect(clip);
    }

    // -------------------------------------------------------------- song list

    fn song_page(&mut self, ui: &mut Ui, rect: Rect, id: &str, header: Header, list: Vec<usize>) {
        let ctx = ui.ctx().clone();
        let header_h = 190.0;
        let cover = match &header {
            Header::Folder { .. } | Header::Playlist { .. } => list.first().copied().and_then(|i| self.cover(&ctx, i)),
            Header::Liked | Header::Mix { .. } => None,
        };

        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        child.set_clip_rect(rect);
        let list_h = if list.is_empty() { 110.0 } else { list.len() as f32 * ROW_H };
        let total = header_h + list_h + 12.0 + 24.0;
        let current = self.current();
        let playing = self.is_playing();
        let time = ui.input(|i| i.time);

        egui::ScrollArea::vertical()
            .id_salt(("page", id))
            .auto_shrink([false, false])
            .show_viewport(&mut child, |ui, viewport| {
                ui.set_height(total);
                let origin = ui.min_rect().min;
                let width = rect.width();
                let pad = 18.0;

                self.page_header(ui, Rect::from_min_size(origin + vec2(pad, 0.0), vec2(width - 2.0 * pad, header_h)), &header, cover.as_ref(), &list);

                let list_top = origin.y + header_h;
                let card = Rect::from_min_size(pos2(origin.x + pad, list_top), vec2(width - 2.0 * pad, list_h + 12.0));
                ui.painter().rect_filled(card, 12, crate::theme::glass(crate::theme::surface(LIST_CARD, 0)));
                if list.is_empty() {
                    let msg = match &header {
                        Header::Playlist { .. } => "This playlist is empty. Right-click a song and choose Add to playlist.",
                        Header::Liked => "Songs you like will appear here. Tap the heart on a song.",
                        Header::Mix { .. } => "This mix is empty.",
                        Header::Folder { scanning: true, .. } => "Scanning folder\u{2026}",
                        Header::Folder { .. } => "No audio files (FLAC, WAV, MP3, OGG, M4A) in this folder.",
                    };
                    ui.painter().text(card.center(), Align2::CENTER_CENTER, msg, theme::regular(14.5), DIM);
                    return;
                }

                let rows_top = list_top + 6.0;
                let first = ((viewport.top() - header_h - 6.0) / ROW_H).floor().max(0.0) as usize;
                let last = (((viewport.bottom() - header_h) / ROW_H).ceil().max(0.0) as usize + 1).min(list.len());
                for row in first..last {
                    let song = list[row];
                    let r = Rect::from_min_size(pos2(card.left() + 6.0, rows_top + row as f32 * ROW_H), vec2(card.width() - 12.0, ROW_H));
                    let is_current = current == Some(song);
                    let anim = (is_current && playing).then_some(time);
                    let playlist = if let Header::Playlist { id, .. } = &header { Some(*id) } else { None };
                    self.song_row(ui, r, id, row, song, is_current, anim, &list, playlist);
                }
            });
    }

    fn page_header(&mut self, ui: &mut Ui, rect: Rect, header: &Header, cover: Option<&crate::cover::Cover>, list: &[usize]) {
        // Back arrow above the cover.
        let back = Rect::from_center_size(pos2(rect.left() + 14.0, rect.top() + 18.0), vec2(28.0, 28.0));
        let can_back = self.can_go_back();
        let resp = ui.interact(back, Id::unique("page_back"), if can_back { Sense::click() } else { Sense::hover() });
        ui.painter().circle_filled(back.center(), 14.0, if resp.hovered() && can_back { white(0.14) } else { white(0.07) });
        icons::paint(ui.painter(), back.shrink(8.0), Icon::Back, if can_back { Color32::WHITE } else { DIM });
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() && can_back {
            self.actions.push(Action::Back);
        }

        let art = Rect::from_min_size(rect.min + vec2(0.0, 42.0), vec2(132.0, 132.0));
        match header {
            Header::Liked => widgets::liked_tile(ui.painter(), art, 8),
            Header::Mix { index, name, .. } => {
                let c = list.first().and_then(|&s| self.cover(&ui.ctx().clone(), s));
                widgets::mix_tile(ui, art, c.as_ref(), *index, name, 8);
            }
            _ => widgets::paint_cover(ui, art, cover, 8),
        }

        let x = art.right() + 20.0;
        let w = rect.right() - x;
        let name = match header {
            Header::Liked => "Liked songs".to_string(),
            Header::Folder { name, .. } => name.clone(),
            Header::Playlist { name, .. } => name.clone(),
            Header::Mix { name, .. } => name.clone(),
        };
        let g = theme::line(ui, &name, theme::bold(28.0), Color32::WHITE, w);
        ui.painter().galley(pos2(x, art.top() + 8.0), g, Color32::WHITE);

        // "100 tracks • 5 hr 42 min" pill.
        let total: Duration = list.iter().filter_map(|&i| self.songs[i].duration).sum();
        let sub = match header {
            Header::Folder { scanning: true, .. } => "Scanning\u{2026}".to_string(),
            _ if list.is_empty() => "0 tracks".to_string(),
            _ => format!("{} track{} \u{2022} {}", list.len(), if list.len() == 1 { "" } else { "s" }, widgets::fmt_total(total)),
        };
        let g = theme::line(ui, &sub, theme::regular(12.5), ON_SURFACE, w);
        let pill = Rect::from_min_size(pos2(x, art.top() + 54.0), g.size() + vec2(20.0, 10.0));
        ui.painter().rect_filled(pill, 12, white(0.08));
        ui.painter().galley(pill.center() - g.size() / 2.0, g, ON_SURFACE);
        if let Header::Mix { artists, .. } = header {
            let g = theme::line(ui, artists, theme::regular(12.5), DIM, w - pill.width() - 12.0);
            ui.painter().galley(pos2(pill.right() + 10.0, pill.center().y - g.size().y / 2.0), g, DIM);
        }
        if let Header::Playlist { source: Some(src), .. } = header {
            let g = theme::line(ui, &format!("Imported from {src}"), theme::regular(12.0), DIM, w - pill.width() - 12.0);
            ui.painter().galley(pos2(pill.right() + 10.0, pill.center().y - g.size().y / 2.0), g, DIM);
        }

        // Play pill, shuffle and more.
        let by = art.bottom() - 18.0;
        let enabled = !list.is_empty();
        let here = self.current().is_some_and(|c| list.contains(&c));
        let playing_here = here && self.is_playing();
        let play = Rect::from_min_size(pos2(x, by - 17.0), vec2(84.0, 34.0));
        let resp = ui.interact(play, Id::unique(("hdr_play", &name)), if enabled { Sense::click() } else { Sense::hover() });
        let fill = if !enabled { white(0.35) } else if resp.hovered() { white(0.88) } else { Color32::WHITE };
        ui.painter().rect_filled(play, 17, fill);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(play.left() + 22.0, by), vec2(15.0, 15.0)), if playing_here { Icon::Pause } else { Icon::Play }, Color32::BLACK);
        ui.painter().text(pos2(play.left() + 36.0, by), Align2::LEFT_CENTER, if playing_here { "Pause" } else { "Play" }, theme::semibold(14.5), Color32::BLACK);
        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            if here {
                self.actions.push(Action::TogglePlay);
            } else {
                self.actions.push(Action::PlayList(list.to_vec(), 0));
            }
        }

        let circle = |ui: &mut Ui, cx: f32, id: (&str, &str), icon: Icon, tip: &str, enabled: bool| {
            let r = Rect::from_center_size(pos2(cx, by), vec2(34.0, 34.0));
            let resp = ui.interact(r, Id::unique(id), if enabled { Sense::click() } else { Sense::hover() });
            ui.painter().circle_filled(r.center(), 17.0, if resp.hovered() && enabled { white(0.16) } else { white(0.08) });
            icons::paint(ui.painter(), r.shrink(9.0), icon, if enabled { Color32::WHITE } else { DIM });
            resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
        };
        if circle(ui, play.right() + 27.0, ("hdr_shuffle", &name), Icon::Shuffle, "Shuffle play", enabled).clicked() {
            self.actions.push(Action::ShufflePlay(list.to_vec()));
        }
        if !matches!(header, Header::Liked) {
            let resp = circle(ui, play.right() + 69.0, ("hdr_more", &name), Icon::More, "More options", true);
            egui::Popup::menu(&resp).show(|ui| {
                ui.set_min_width(190.0);
                if enabled && ui.button("Add to queue").clicked() {
                    for &s in list {
                        self.actions.push(Action::AddToQueue(s));
                    }
                }
                match header {
                    Header::Playlist { id, name, .. } => {
                        if ui.button("Rename").clicked() {
                            self.actions.push(Action::OpenModal(Modal::Rename { id: *id, name: name.clone() }));
                        }
                        if ui.button("Delete playlist").clicked() {
                            self.actions.push(Action::DeletePlaylist(*id));
                        }
                    }
                    Header::Folder { folder, .. } => {
                        if ui.button("Open in Explorer").clicked() {
                            let _ = std::process::Command::new("explorer").arg(folder).spawn();
                        }
                        if ui.button("Remove from library").clicked() {
                            self.actions.push(Action::RemoveFolder(folder.clone()));
                        }
                    }
                    Header::Mix { .. } => {
                        if ui.button("Save as playlist").clicked() {
                            self.actions.push(Action::CreatePlaylistFrom(name.clone(), list.to_vec()));
                        }
                        if ui.button("Refresh mixes").clicked() {
                            self.actions.push(Action::RefreshMixes);
                        }
                    }
                    Header::Liked => {}
                }
            });
        }

        if let Some(err) = &self.error {
            let g = theme::line(ui, err, theme::regular(13.0), theme::ERROR, w);
            // Between the pill and the Play button.
            ui.painter().galley(pos2(x, art.top() + 89.0 - g.size().y / 2.0), g, theme::ERROR);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn song_row(&mut self, ui: &mut Ui, r: Rect, page_id: &str, row: usize, song: usize, is_current: bool, anim: Option<f64>, list: &[usize], playlist: Option<u64>) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, Id::unique(("song_row", page_id, row)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hovered = resp.hovered();
        if is_current {
            ui.painter().rect_filled(r, 8, white(0.07));
        } else if hovered {
            ui.painter().rect_filled(r, 8, white(0.045));
        }

        let prefs = self.store.prefs.clone();
        let num_w = if prefs.track_numbers { 34.0 } else { 0.0 };
        if prefs.track_numbers {
            let c = if is_current { theme::accent() } else { DIM };
            ui.painter().text(pos2(r.left() + 22.0, r.center().y), Align2::CENTER_CENTER, (row + 1).to_string(), theme::regular(13.5), c);
        }
        let thumb = Rect::from_min_size(pos2(r.left() + 8.0 + num_w, r.center().y - 18.0), vec2(36.0, 36.0));
        let cover = self.cover(&ctx, song);
        if cover.is_some() {
            widgets::paint_cover(ui, thumb, cover.as_ref(), 4);
        } else {
            icons::paint(ui.painter(), thumb.shrink(9.0), Icon::Note, DIM);
        }
        if is_current || hovered {
            ui.painter().rect_filled(thumb, 4, Color32::from_black_alpha(if cover.is_some() { 140 } else { 0 }));
            let inner = Rect::from_center_size(thumb.center(), vec2(14.0, 14.0));
            if is_current && !hovered {
                crate::icons::playing_bars(ui.painter(), inner, Color32::WHITE, anim);
            } else {
                let icon = if is_current && anim.is_some() { Icon::Pause } else { Icon::Play };
                icons::paint(ui.painter(), inner, icon, Color32::WHITE);
            }
        }

        let t = &self.songs[song];
        let x = thumb.right() + 14.0;
        let show_album = prefs.album_column && r.width() > 700.0;
        let title_w = if show_album { r.width() * 0.5 - 70.0 } else { r.width() - 70.0 - 110.0 };
        let title_color = if is_current { theme::accent() } else { Color32::WHITE };
        let g = theme::line(ui, &t.title, theme::semibold(14.5), title_color, title_w);
        ui.painter().galley(pos2(x, r.center().y - 18.0), g, title_color);
        let mut ax = x;
        if let Some(src) = t.source().filter(|_| prefs.source_logo) {
            widgets::source_badge(ui.painter(), Rect::from_center_size(pos2(x + 5.0, r.center().y + 9.0), vec2(10.0, 10.0)), src);
            ax += 15.0;
        }
        let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::regular(12.5), DIM, title_w - (ax - x));
        ui.painter().galley(pos2(ax, r.center().y + 1.0), g, DIM);

        if show_album {
            let ax = r.left() + r.width() * 0.5 + 8.0;
            let g = theme::line(ui, &t.album, theme::regular(13.0), DIM, r.right() - 130.0 - ax);
            ui.painter().galley(pos2(ax, r.center().y - g.size().y / 2.0), g, DIM);
        }

        let dur = t.duration.map(|d| widgets::fmt_time(d.as_secs_f32())).unwrap_or_else(|| "--:--".into());
        ui.painter().text(pos2(r.right() - 16.0, r.center().y), Align2::RIGHT_CENTER, dur, theme::regular(13.0), DIM);

        // Heart: always shown when liked, on hover otherwise.
        let liked = self.is_liked(song);
        let heart = Rect::from_center_size(pos2(r.right() - 76.0, r.center().y), vec2(26.0, 26.0));
        let mut heart_clicked = false;
        if liked || hovered || ui.rect_contains_pointer(heart) {
            let icon = if liked { Icon::HeartFilled } else { Icon::Heart };
            let hr = widgets::icon_button(ui, heart, ("heart", page_id, row), icon, 0.7, liked, true);
            heart_clicked = hr.clicked();
            if heart_clicked {
                self.actions.push(Action::ToggleLike(song));
            }
        }

        resp.context_menu(|ui| self.song_menu(ui, song, playlist.map(|id| (id, row))));

        if resp.clicked() && !heart_clicked {
            if is_current {
                self.actions.push(Action::TogglePlay);
            } else {
                self.actions.push(Action::PlayList(list.to_vec(), row));
            }
        }
    }

    /// Right-click menu for a song; `in_playlist` is (playlist, row) when shown in one.
    pub fn song_menu(&mut self, ui: &mut Ui, song: usize, in_playlist: Option<(u64, usize)>) {
        ui.set_min_width(200.0);
        let liked = self.is_liked(song);
        let is_remote = self.songs[song].remote.is_some();
        if ui.button("Play next").clicked() {
            self.actions.push(Action::PlayNext(song));
        }
        if ui.button("Add to queue").clicked() {
            self.actions.push(Action::AddToQueue(song));
        }
        let playlists: Vec<(u64, String)> = self.store.playlists.iter().map(|p| (p.id, p.name.clone())).collect();
        ui.menu_button("Add to playlist", |ui| {
            if ui.button("New playlist\u{2026}").clicked() {
                self.actions.push(Action::OpenModal(Modal::NewPlaylist { name: String::new(), add: Some(song) }));
            }
            ui.separator();
            for (id, name) in &playlists {
                if ui.button(name).clicked() {
                    self.actions.push(Action::AddToPlaylist(song, *id));
                }
            }
        });
        if let Some((id, row)) = in_playlist {
            if ui.button("Remove from this playlist").clicked() {
                self.actions.push(Action::RemoveFromPlaylist(id, row));
            }
        }
        if ui.button(if liked { "Remove from Liked songs" } else { "Save to Liked songs" }).clicked() {
            self.actions.push(Action::ToggleLike(song));
        }
        if ui.button(if is_remote { "Copy link" } else { "Show in Explorer" }).clicked() {
            self.actions.push(Action::RevealFile(song));
        }
    }
}

pub enum Header {
    Liked,
    Folder { folder: std::path::PathBuf, name: String, scanning: bool },
    Playlist { id: u64, name: String, source: Option<String> },
    Mix { index: usize, name: String, artists: String },
}
