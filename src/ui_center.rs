//! Home and the song lists (folder, liked songs, playlists, mixes): a big cover that
//! dissolves into the page, with the content over its lower half.

use std::time::Duration;

use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, Modal, PAGE_BOTTOM, PAGE_X, Page, SigilApp};
use crate::art::{self, Side};
use crate::icons::{self, Icon};
use crate::theme::{self, SOFT, TEXT, white};
use crate::widgets::{self, DIM};

const ROW_H: f32 = 58.0;
const TABLE_HEAD: f32 = 34.0;
const ON_COVER: Color32 = Color32::from_rgb(0xE2, 0xDF, 0xE6);

impl SigilApp {
    pub fn center(&mut self, ui: &mut Ui, full: Rect) {
        match self.page.clone() {
            Page::Home => self.home(ui, full),
            Page::Search => self.search_page(ui, full),
            Page::Settings => self.settings_page(ui, full),
            Page::NowPlaying | Page::Lyrics => {}
            Page::Liked => {
                let list = self.liked_songs();
                self.song_page(ui, full, "liked", Header::Liked, list);
            }
            Page::Folder(folder) => {
                let Some(pl) = self.playlists.iter().find(|p| p.folder == folder) else { return };
                let header = Header::Folder { folder: folder.clone(), name: pl.name.clone(), scanning: pl.scanning };
                let list = pl.tracks.clone();
                self.song_page(ui, full, &folder.display().to_string(), header, list);
            }
            Page::Playlist(id) => {
                let Some(pl) = self.store.playlists.iter().find(|p| p.id == id) else { return };
                let header = Header::Playlist { id, name: pl.name.clone(), source: pl.source_url.clone() };
                let list = self.saved_playlist(id);
                self.song_page(ui, full, &format!("pl{id}"), header, list);
            }
            Page::Mix(i) => {
                let Some(m) = self.mixes.get(i) else { return };
                let header = Header::Mix { name: m.name.clone(), artists: m.artists.clone() };
                let list = m.songs.clone();
                self.song_page(ui, full, &format!("mix{i}"), header, list);
            }
        }
    }

    /// The song's cover over `rect`, as visible as `alpha(u, v)` says. The normal cover
    /// shows until the sharp one is loaded.
    pub fn hero(&mut self, ui: &Ui, rect: Rect, song: usize, focus: f32, alpha: impl Fn(f32, f32) -> f32) {
        let ctx = ui.ctx().clone();
        // Also outside a scroll area: the picture spans the window.
        let mut p = ui.painter().clone();
        p.set_clip_rect(ctx.content_rect());
        let uv = art::crop(rect.size(), focus);
        let big = self.big_cover(&ctx, song);
        if big.as_ref().is_none_or(|(_, f)| *f < 1.0) {
            match self.cover(&ctx, song) {
                Some(c) => art::masked(&p, c.texture.id(), rect, uv, &alpha),
                None => art::no_cover(&p, rect),
            }
        }
        if let Some((tex, fade)) = big {
            art::masked(&p, tex.id(), rect, uv, |u, v| alpha(u, v) * fade);
        }
    }

    // ------------------------------------------------------------------- home

    fn home(&mut self, ui: &mut Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        let jump = self.store.prefs.jump_back_in;
        let mixes = self.store.prefs.daily_mix && !self.mixes.is_empty();
        let left = full.left() + PAGE_X;
        let text_x = left + 16.0;
        let bottom = full.bottom() - PAGE_BOTTOM;
        if !jump {
            self.home_mixes(ui, full, mixes);
            return;
        }
        let items = self.home_items();
        if items.is_empty() {
            self.home_empty(ui, full);
            return;
        }
        self.carousel = self.carousel.min(items.len() - 1);
        let song = items[self.carousel];

        let hero = Rect::from_min_max(full.min, pos2(full.right(), full.top() + (full.height() * 0.745).max(480.0)));
        // The cover before this one fades out under the new one.
        let shown = Id::unique("home_hero");
        let (mut now, mut before, mut since) = ui.data_mut(|d| d.get_temp::<(usize, usize, f64)>(shown)).unwrap_or((song, song, -10.0));
        let time = ui.input(|i| i.time);
        if now != song {
            (before, now, since) = (now, song, time);
        }
        ui.data_mut(|d| d.insert_temp(shown, (now, before, since)));
        let f = if self.store.prefs.reduce_motion { 1.0 } else { art::ease(0.0, 0.35, (time - since) as f32) };
        let mask = |_: f32, v: f32| 1.0 - art::ease(0.32, 1.0, v);
        if f < 1.0 {
            self.hero(ui, hero, before, 0.3, mask);
            ctx.request_repaint();
        }
        self.hero(ui, hero, now, 0.3, |u, v| mask(u, v) * f);
        art::hero_shade(ui.painter(), hero);

        // One step per wheel notch over the cover, from the raw events (smooth scrolling would repeat it).
        let mix_top = if mixes { bottom - 206.0 } else { bottom };
        let over = ctx.input(|i| i.pointer.hover_pos()).is_some_and(|h| h.x > left && h.y < mix_top - 50.0) && ui.is_enabled();
        if over {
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

        let t = self.songs[song].clone();
        let base = if mixes { bottom - 284.0 } else { bottom - 24.0 };
        let width = full.right() - 32.0 - text_x;
        let by = base - 27.0;
        // Buttons, then upwards: artist, title, label.
        let here = self.current() == Some(song);
        let playing = here && self.is_playing();
        let label = if playing { "Pause" } else { "Play" };
        let play = Rect::from_min_size(pos2(text_x, by - 27.0), vec2(widgets::big_pill_width(ui, Some(Icon::Play), label), 54.0));
        if widgets::big_pill(ui, play, "home_play", Some(if playing { Icon::Pause } else { Icon::Play }), label, true, true).clicked() {
            self.actions.push(if here { Action::TogglePlay } else { Action::PlayList(items.clone(), self.carousel) });
        }
        let shuffle = Rect::from_min_size(pos2(play.right() + 10.0, play.top()), vec2(widgets::big_pill_width(ui, Some(Icon::Shuffle), "Shuffle"), 54.0));
        if widgets::big_pill(ui, shuffle, "home_shuffle", Some(Icon::Shuffle), "Shuffle", false, true).clicked() {
            self.actions.push(Action::ShufflePlay(items.clone()));
        }
        let more = Rect::from_min_size(pos2(shuffle.right() + 10.0, play.top()), vec2(54.0, 54.0));
        let resp = widgets::round_button(ui, more, "home_more", Icon::More, 22.0, white(0.15), TEXT).on_hover_text("More");
        egui::Popup::menu(&resp).frame(widgets::menu_frame()).show(|ui| self.song_menu(ui, song, None));

        let g = theme::line(ui, widgets::display_or(&t.artist, "Unknown artist"), theme::semibold(20.0), ON_COVER, width);
        ui.painter().galley(pos2(text_x, play.top() - 18.0 - 25.0), g, ON_COVER);
        let g = theme::fit(ui, &t.title, theme::bold, 104.0, 44.0, TEXT, width);
        let title_bottom = play.top() - 46.0;
        let title_top = title_bottom - g.size().y * 0.96;
        ui.painter().galley(pos2(text_x - 4.0, title_top), g, TEXT);
        theme::text(ui.painter(), pos2(text_x, title_top - 6.0), Align2::LEFT_CENTER, "Jump back in", theme::semibold(17.0), ON_COVER);

        // Recent songs: five around the shown one.
        let n = items.len().min(5);
        let first = self.carousel.saturating_sub(2).min(items.len() - n);
        for (k, i) in (first..first + n).enumerate() {
            let r = Rect::from_min_size(pos2(full.right() - 32.0 - (n - k) as f32 * 78.0 + 10.0, base - 68.0), vec2(68.0, 68.0));
            if r.left() < more.right() + 16.0 {
                continue;
            }
            let cover = self.cover(&ctx, items[i]);
            widgets::paint_cover(ui, r, cover.as_ref(), 20);
            let t = &self.songs[items[i]];
            let tip = format!("{}\n{}", t.title, widgets::display_or(&t.artist, "Unknown artist"));
            let resp = ui.interact(r, Id::unique(("carousel", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
            if i == self.carousel {
                ui.painter().rect_stroke(r, 20, Stroke::new(3.0, Color32::WHITE), StrokeKind::Outside);
            } else if resp.hovered() {
                ui.painter().rect_stroke(r, 20, Stroke::new(2.0, white(0.5)), StrokeKind::Outside);
            }
            if resp.double_clicked() {
                self.actions.push(Action::PlayList(items.clone(), i));
            } else if resp.clicked() {
                self.actions.push(Action::SetCarousel(i));
            }
        }

        if mixes {
            theme::text(ui.painter(), pos2(text_x, bottom - 236.0), Align2::LEFT_CENTER, "Made for you", theme::bold(26.0), TEXT);
            let strip = Rect::from_min_max(pos2(left, bottom - 206.0), pos2(full.right() - 16.0, bottom));
            let mut child = ui.new_child(UiBuilder::new().max_rect(strip));
            child.set_clip_rect(strip);
            // The wheel scrolls sideways here.
            child.style_mut().always_scroll_the_only_direction = true;
            let w = ((strip.width() - 30.0) / 4.0).max(228.0);
            let count = self.mixes.len();
            egui::ScrollArea::horizontal()
                .id_salt("mix_strip")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(&mut child, |ui| {
                    let (all, _) = ui.allocate_exact_size(vec2(count as f32 * (w + 10.0) - 10.0, 206.0), Sense::hover());
                    for i in 0..count {
                        self.mix_card(ui, Rect::from_min_size(all.min + vec2(i as f32 * (w + 10.0), 0.0), vec2(w, 206.0)), i);
                    }
                });
        }
    }

    /// Home with "Jump back in" turned off: only the mixes.
    fn home_mixes(&mut self, ui: &mut Ui, full: Rect, mixes: bool) {
        let left = full.left() + PAGE_X;
        let title = if mixes { "Made for you" } else { "Home" };
        theme::text(ui.painter(), pos2(left + 13.0, full.top() + 48.0), Align2::LEFT_CENTER, title, theme::bold(60.0), TEXT);
        if !mixes {
            let msg = if self.mix_loading { "Making your Daily Mixes\u{2026}" } else { "Turn on Jump back in or Daily Mix in Settings." };
            theme::text(ui.painter(), pos2(left + 16.0, full.top() + 104.0), Align2::LEFT_CENTER, msg, theme::semibold(17.0), DIM);
            return;
        }
        let width = full.right() - 16.0 - left;
        let cols = ((width / 330.0).floor() as usize).clamp(2, 6);
        let w = (width - (cols - 1) as f32 * 10.0) / cols as f32;
        for i in 0..self.mixes.len() {
            let at = pos2(left + (i % cols) as f32 * (w + 10.0), full.top() + 100.0 + (i / cols) as f32 * 216.0);
            self.mix_card(ui, Rect::from_min_size(at, vec2(w, 206.0)), i);
        }
    }

    fn home_empty(&mut self, ui: &mut Ui, full: Rect) {
        let x = full.left() + PAGE_X + 16.0;
        let y = full.bottom() - PAGE_BOTTOM - 40.0;
        let mark = full.height() * 0.68;
        art::mark(&ui.painter().with_clip_rect(full), Rect::from_center_size(pos2(full.right() - mark * 0.42, full.center().y - 90.0), vec2(mark, mark)));
        ui.painter().rect_filled(full, 0, Color32::from_black_alpha(90));
        art::shade(ui.painter(), full, 0, Color32::from_black_alpha(215), Side::Left, 1.6);
        theme::text(ui.painter(), pos2(x - 4.0, y - 160.0), Align2::LEFT_CENTER, "Nothing here yet", theme::bold(84.0), TEXT);
        theme::text(ui.painter(), pos2(x, y - 88.0), Align2::LEFT_CENTER, "Search YouTube Music and SoundCloud, or add your own files.", theme::semibold(18.0), ON_COVER);
        let search = Rect::from_min_size(pos2(x, y - 54.0), vec2(widgets::big_pill_width(ui, Some(Icon::Search), "Search"), 54.0));
        if widgets::big_pill(ui, search, "home_search", Some(Icon::Search), "Search", true, true).clicked() {
            self.focus_search(&ui.ctx().clone());
            self.actions.push(Action::Navigate(Page::Search));
        }
        let add = Rect::from_min_size(pos2(search.right() + 10.0, search.top()), vec2(widgets::big_pill_width(ui, Some(Icon::Folder), "Add a folder"), 54.0));
        if widgets::big_pill(ui, add, "home_add", Some(Icon::Folder), "Add a folder", false, true).clicked() {
            self.actions.push(Action::AddFolder);
        }
    }

    /// A Daily Mix: its number, and the first cover coming in from the right.
    fn mix_card(&mut self, ui: &mut Ui, r: Rect, i: usize) {
        let ctx = ui.ctx().clone();
        let (name, artists, first) = (self.mixes[i].name.clone(), self.mixes[i].artists.clone(), self.mixes[i].songs.first().copied());
        let resp = ui.interact(r, Id::unique(("mix_tile", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let p = ui.painter().clone();
        let card = theme::surface(theme::CARD, 0);
        p.rect_filled(r, 28, theme::card());
        let pic = Rect::from_min_max(pos2(r.right() - r.height(), r.top()), r.max);
        if let Some(c) = first.and_then(|s| self.cover(&ctx, s)) {
            let round = egui::CornerRadius { nw: 0, sw: 0, ne: 28, se: 28 };
            p.add(egui::epaint::RectShape::filled(pic, round, Color32::WHITE).with_texture(c.texture.id(), art::crop(pic.size(), 0.5)));
            art::shade(&p, pic.with_min_x(pic.left() - 0.5), round, card, Side::Left, 0.8);
        }
        art::shade(&p, r, 28, Color32::from_rgba_unmultiplied(12, 11, 14, 225), Side::Bottom, 0.62);
        if resp.hovered() {
            p.rect_filled(r, 28, white(0.04));
        }
        theme::text(&p, pos2(r.left() + 18.0, r.top() + 50.0), Align2::LEFT_CENTER, (i + 1).to_string(), theme::bold(76.0), Color32::from_rgb(0xCF, 0xCC, 0xD4));
        let w = r.width() - 36.0 - if resp.hovered() { 50.0 } else { 0.0 };
        let g = theme::line(ui, &name, theme::semibold(18.0), TEXT, w);
        p.galley(pos2(r.left() + 18.0, r.bottom() - 58.0), g, TEXT);
        let g = theme::line(ui, &artists, theme::semibold(13.0), SOFT, w);
        p.galley(pos2(r.left() + 18.0, r.bottom() - 34.0), g, SOFT);
        let play = Rect::from_center_size(r.right_bottom() - vec2(38.0, 38.0), vec2(46.0, 46.0));
        if resp.hovered() {
            p.circle_filled(play.center(), 23.0, TEXT);
            icons::paint(&p, play.shrink(12.0), Icon::Play, theme::INK);
        }
        if resp.clicked() {
            if ui.input(|i| i.pointer.interact_pos()).is_some_and(|at| play.contains(at)) {
                self.actions.push(Action::PlayList(self.mixes[i].songs.clone(), 0));
            } else {
                self.actions.push(Action::Navigate(Page::Mix(i)));
            }
        }
    }

    // -------------------------------------------------------------- song list

    fn song_page(&mut self, ui: &mut Ui, full: Rect, id: &str, header: Header, list: Vec<usize>) {
        let hero_h = (full.height() * 0.547).clamp(380.0, 520.0);
        let head_h = hero_h - 292.0 + 176.0;
        let rect = Rect::from_min_max(pos2(full.left() + PAGE_X, full.top()), pos2(full.right() - 6.0, full.bottom()));
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        child.set_clip_rect(rect);
        let list_h = if list.is_empty() { 110.0 } else { TABLE_HEAD + list.len() as f32 * ROW_H };
        let current = self.current();
        let playing = self.is_playing();
        let time = ui.input(|i| i.time);
        let playlist = if let Header::Playlist { id, .. } = &header { Some(*id) } else { None };

        egui::ScrollArea::vertical().id_salt(("page", id)).auto_shrink([false, false]).show_viewport(&mut child, |ui, viewport| {
            ui.set_height(head_h + list_h + PAGE_BOTTOM + 8.0);
            let origin = ui.min_rect().min;
            let width = rect.width() - 10.0;
            // The cover spans the window, also behind the rail, and scrolls with the list.
            let hero = Rect::from_min_size(pos2(full.left(), origin.y), vec2(full.width(), hero_h));
            if hero.bottom() > full.top() {
                if let Some(&first) = list.first() {
                    self.hero(ui, hero, first, 0.3, |_, v| 1.0 - art::ease(0.3, 1.0, v));
                    let mut p = ui.painter().clone();
                    p.set_clip_rect(full);
                    art::hero_shade(&p, hero);
                }
                self.page_header(ui, Rect::from_min_size(origin + vec2(16.0, hero_h - 292.0), vec2(width - 32.0, 134.0)), &header, &list);
            }
            let top = origin.y + head_h;
            if list.is_empty() {
                let msg = match &header {
                    Header::Playlist { .. } => "This playlist is empty. Right-click a song and choose Add to playlist.",
                    Header::Liked => "Songs you like will appear here. Click the heart on a song.",
                    Header::Mix { .. } => "This mix is empty.",
                    Header::Folder { scanning: true, .. } => "Scanning folder\u{2026}",
                    Header::Folder { .. } => "No audio files (FLAC, WAV, MP3, OGG, M4A) in this folder.",
                };
                theme::text(ui.painter(), pos2(origin.x + 16.0, top + 20.0), Align2::LEFT_CENTER, msg, theme::semibold(16.0), DIM);
                return;
            }
            let cols = self.columns(Rect::from_min_size(pos2(origin.x, top), vec2(width, TABLE_HEAD)), &list);
            let head = |x: f32, align: Align2, text: &str| {
                theme::text(ui.painter(), pos2(x, top + TABLE_HEAD / 2.0), align, text, theme::semibold(13.0), DIM);
            };
            if cols.number {
                head(cols.left, Align2::LEFT_CENTER, "#");
            }
            head(cols.title, Align2::LEFT_CENTER, "Title");
            if let Some(x) = cols.artist {
                head(x, Align2::LEFT_CENTER, "Artist");
            }
            if let Some(x) = cols.album {
                head(x, Align2::LEFT_CENTER, "Album");
            }
            head(cols.right, Align2::RIGHT_CENTER, "Time");

            let rows_top = head_h + TABLE_HEAD;
            let first = ((viewport.top() - rows_top) / ROW_H).floor().max(0.0) as usize;
            let last = (((viewport.bottom() - rows_top) / ROW_H).ceil().max(0.0) as usize).min(list.len());
            for row in first..last {
                let song = list[row];
                let r = Rect::from_min_size(pos2(origin.x, origin.y + rows_top + row as f32 * ROW_H), vec2(width, ROW_H));
                let is_current = current == Some(song);
                self.song_row(ui, r, &cols, id, row, song, is_current, (is_current && playing).then_some(time), &list, playlist);
            }
        });
    }

    /// Where the columns of a song table in `r` start. No Album column when no song has one,
    /// as is common for streamed songs.
    fn columns(&self, r: Rect, list: &[usize]) -> Columns {
        let prefs = &self.store.prefs;
        let (left, right) = (r.left() + 18.0, r.right() - 18.0);
        let number = !prefs.hide_numbers;
        // Three and four digits need more room.
        let title = left + if number { 46.0 } else { 0.0 };
        let end = right - 112.0;
        let wide = r.width() > 700.0;
        let space = end - title;
        let album = (wide && prefs.album_column && list.iter().any(|&s| !self.songs[s].album.is_empty())).then_some(title + space * if r.width() > 900.0 { 0.74 } else { 0.72 });
        let artist = wide.then_some(title + space * 0.41);
        Columns { left, right, number, title, artist, album, end }
    }

    fn page_header(&mut self, ui: &mut Ui, rect: Rect, header: &Header, list: &[usize]) {
        let name = match header {
            Header::Liked => "Liked songs".to_string(),
            Header::Folder { name, .. } | Header::Playlist { name, .. } | Header::Mix { name, .. } => name.clone(),
        };
        let enabled = !list.is_empty();
        let here = self.current().is_some_and(|c| list.contains(&c));
        let playing = here && self.is_playing();
        let label = if playing { "Pause" } else { "Play" };

        // Buttons from the right, on the line of the track count.
        let y = rect.bottom() - 54.0;
        let more = Rect::from_min_size(pos2(rect.right() - 54.0, y), vec2(54.0, 54.0));
        // In a narrow page the title goes above the buttons, and Shuffle keeps only its icon.
        let narrow = rect.width() < 640.0;
        let sw = if narrow { 54.0 } else { widgets::big_pill_width(ui, Some(Icon::Shuffle), "Shuffle") };
        let shuffle = Rect::from_min_size(pos2(more.left() - 10.0 - sw, y), vec2(sw, 54.0));
        let pw = widgets::big_pill_width(ui, Some(Icon::Play), label);
        let play = Rect::from_min_size(pos2(shuffle.left() - 10.0 - pw, y), vec2(pw, 54.0));
        if widgets::big_pill(ui, play, ("hdr_play", &name), Some(if playing { Icon::Pause } else { Icon::Play }), label, true, enabled).clicked() {
            self.actions.push(if here { Action::TogglePlay } else { Action::PlayList(list.to_vec(), 0) });
        }
        let shuffled = if narrow {
            widgets::round_button(ui, shuffle, ("hdr_shuffle", &name), Icon::Shuffle, 22.0, white(0.15), TEXT).on_hover_text("Shuffle").clicked() && enabled
        } else {
            widgets::big_pill(ui, shuffle, ("hdr_shuffle", &name), Some(Icon::Shuffle), "Shuffle", false, enabled).clicked()
        };
        if shuffled {
            self.actions.push(Action::ShufflePlay(list.to_vec()));
        }
        let resp = widgets::round_button(ui, more, ("hdr_more", &name), Icon::More, 22.0, white(0.15), TEXT).on_hover_text("More");
        egui::Popup::menu(&resp).frame(widgets::menu_frame()).show(|ui| {
            ui.set_min_width(190.0);
            if ui.add_enabled(enabled, egui::Button::new("Add to queue")).clicked() {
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

        // Title over the track count. A long name uses the free width above the buttons too.
        let total: Duration = list.iter().filter_map(|&i| self.songs[i].duration).sum();
        let mut sub = match header {
            Header::Folder { scanning: true, .. } => "Scanning\u{2026}".to_string(),
            _ if list.is_empty() => "0 tracks".to_string(),
            _ => format!("{} track{} \u{00B7} {}", list.len(), if list.len() == 1 { "" } else { "s" }, widgets::fmt_total(total)),
        };
        match header {
            Header::Mix { artists, .. } => sub = format!("{sub} \u{00B7} {artists}"),
            Header::Playlist { source: Some(src), .. } => {
                let site = src.split("//").nth(1).unwrap_or(src).split('/').next().unwrap_or(src);
                sub = format!("{sub} \u{00B7} Imported from {}", site.trim_start_matches("www."));
            }
            _ => {}
        }
        let beside = play.left() - 24.0 - rect.left();
        let g = theme::line(ui, &sub, theme::semibold(17.0), ON_COVER, beside);
        ui.painter().galley(pos2(rect.left(), rect.bottom() - 22.0), g, ON_COVER);
        let (room, base) = if narrow { (rect.width(), 58.0) } else { (beside, 28.0) };
        let g = theme::fit(ui, &name, theme::bold, 104.0, if narrow { 40.0 } else { 60.0 }, TEXT, room);
        ui.painter().galley(pos2(rect.left() - 4.0, rect.bottom() - base - g.size().y * 0.96), g, TEXT);
        if let Some(err) = &self.error {
            let g = theme::line(ui, err, theme::semibold(14.0), theme::ERROR, rect.width());
            ui.painter().galley(pos2(rect.left(), rect.bottom() + 6.0), g, theme::ERROR);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn song_row(&mut self, ui: &mut Ui, r: Rect, cols: &Columns, page_id: &str, row: usize, song: usize, is_current: bool, anim: Option<f64>, list: &[usize], playlist: Option<u64>) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(r, Id::unique(("song_row", page_id, row)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let hovered = resp.hovered();
        if is_current {
            ui.painter().rect_filled(r, 20, theme::glass(theme::surface(Color32::from_rgb(0x1F, 0x1D, 0x23), 8)));
        } else if hovered {
            ui.painter().rect_filled(r, 20, white(0.05));
        }
        let cy = r.center().y;
        let mark = if is_current { theme::accent() } else { TEXT };
        if cols.number {
            let c = if is_current { mark } else { Color32::from_rgb(0x8D, 0x8A, 0x94) };
            let g = theme::fit(ui, &(row + 1).to_string(), theme::bold, 26.0, 12.0, c, 38.0);
            ui.painter().galley(pos2(cols.left, cy - g.size().y / 2.0), g, c);
        }
        let thumb = Rect::from_min_size(pos2(cols.title, cy - 22.0), vec2(44.0, 44.0));
        let cover = self.cover(&ctx, song);
        widgets::paint_cover(ui, thumb, cover.as_ref(), 13);
        if is_current || hovered {
            ui.painter().rect_filled(thumb, 13, Color32::from_black_alpha(130));
            let inner = Rect::from_center_size(thumb.center(), vec2(17.0, 17.0));
            if is_current && !hovered {
                icons::playing_bars(ui.painter(), inner, Color32::WHITE, anim);
            } else {
                icons::paint(ui.painter(), inner, if anim.is_some() { Icon::Pause } else { Icon::Play }, Color32::WHITE);
            }
        }

        let t = &self.songs[song];
        let artist = widgets::display_or(&t.artist, "Unknown artist");
        let source = self.store.prefs.source_logo;
        let x = thumb.right() + 12.0;
        let title_w = cols.artist.unwrap_or(cols.end) - 14.0 - x;
        let g = theme::line(ui, &t.title, theme::semibold(16.0), mark, title_w);
        match cols.artist {
            Some(ax) => {
                ui.painter().galley(pos2(x, cy - g.size().y / 2.0), g, mark);
                let chip = source.then(|| match t.source() {
                    Some(crate::library::Source::YouTube) => "YT Music",
                    Some(crate::library::Source::SoundCloud) => "SoundCloud",
                    None => "File",
                });
                let end = cols.album.unwrap_or(cols.end) - 14.0;
                let chip = chip.map(|c| theme::line(ui, c, theme::semibold(11.0), SOFT, 90.0));
                let room = end - ax - chip.as_ref().map_or(0.0, |c| c.size().x + 24.0);
                let g = theme::line(ui, artist, theme::semibold(14.0), SOFT, room);
                let after = ax + g.size().x + 8.0;
                ui.painter().galley(pos2(ax, cy - g.size().y / 2.0), g, SOFT);
                if let Some(c) = chip {
                    let r = Rect::from_min_size(pos2(after, cy - 10.0), vec2(c.size().x + 16.0, 20.0));
                    ui.painter().rect_filled(r, 9, white(0.1));
                    ui.painter().galley(r.center() - c.size() / 2.0, c, SOFT);
                }
            }
            None => {
                ui.painter().galley(pos2(x, cy - 20.0), g, mark);
                let mut ax = x;
                if let Some(src) = t.source().filter(|_| source) {
                    widgets::source_badge(ui.painter(), Rect::from_center_size(pos2(x + 6.0, cy + 11.0), vec2(11.0, 11.0)), src);
                    ax += 17.0;
                }
                let g = theme::line(ui, artist, theme::semibold(13.0), DIM, title_w - (ax - x));
                ui.painter().galley(pos2(ax, cy + 3.0), g, DIM);
            }
        }
        if let Some(ax) = cols.album {
            let g = theme::line(ui, &t.album, theme::semibold(14.0), DIM, cols.end - 14.0 - ax);
            ui.painter().galley(pos2(ax, cy - g.size().y / 2.0), g, DIM);
        }
        let dur = t.duration.map_or_else(|| "--:--".into(), |d| widgets::fmt_time(d.as_secs_f32()));
        theme::text(ui.painter(), pos2(cols.right, cy), Align2::RIGHT_CENTER, dur, theme::semibold(14.0), DIM);

        self.heart_button(ui, Rect::from_center_size(pos2(cols.right - 76.0, cy), vec2(40.0, 40.0)), &format!("heart{page_id}{row}"), song);
        resp.context_menu(|ui| self.song_menu(ui, song, playlist.map(|id| (id, row))));
        if resp.clicked() {
            self.actions.push(if is_current { Action::TogglePlay } else { Action::PlayList(list.to_vec(), row) });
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
    Mix { name: String, artists: String },
}

/// Left edges of the columns; `right` is where the times end and `end` where text must stop.
struct Columns {
    left: f32,
    right: f32,
    number: bool,
    title: f32,
    artist: Option<f32>,
    album: Option<f32>,
    end: f32,
}
