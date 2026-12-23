//! The rail on the left: Home, Search, the library, and the settings button.

use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use crate::app::{Action, Modal, Page, SigilApp};
use crate::art;
use crate::icons::{self, Icon};
use crate::theme::{self, SOFT, TEXT, white};
use crate::updater::State;
use crate::widgets::{self, DIM};

const ROW_H: f32 = 56.0;
const RADIUS: u8 = 30;

enum Entry {
    Liked(usize),
    /// A song pinned under Liked songs: (song, position in the pinned list).
    Pinned(usize, usize),
    Mix { index: usize, name: String, artists: String, first: Option<usize> },
    Saved { id: u64, name: String, count: usize, first: Option<usize> },
    Folder { folder: PathBuf, name: String, count: usize, scanning: bool },
}

impl SigilApp {
    pub fn left_panel(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let fill = theme::alpha(theme::surface(Color32::from_rgb(0x11, 0x10, 0x14), 0), 0.84);
        ui.painter().rect(rect, RADIUS, fill, Stroke::new(1.0, white(0.07)), StrokeKind::Inside);
        // Keeps clicks from reaching the page below; the top part moves the window.
        ui.interact(rect, Id::unique("rail"), Sense::click());
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), 62.0));
        self.window_drag(ui, head, "rail_drag");

        art::mark(ui.painter(), Rect::from_min_size(rect.min + vec2(16.0, 14.0), vec2(40.0, 40.0)));
        theme::text(ui.painter(), pos2(rect.left() + 64.0, rect.top() + 34.0), Align2::LEFT_CENTER, "Sigil", theme::bold(23.0), TEXT);
        for (dx, id, icon, tip, on, action) in [
            (62.0, "nav_back", Icon::Back, "Back", self.can_go_back(), Action::Back),
            (30.0, "nav_fwd", Icon::Forward, "Forward", self.can_go_forward(), Action::Forward),
        ] {
            let r = Rect::from_center_size(pos2(rect.right() - dx, rect.top() + 34.0), vec2(32.0, 32.0));
            if widgets::icon_button(ui, r, id, icon, 0.56, false, on).on_hover_text(tip).clicked() {
                self.actions.push(action);
            }
        }

        let inner = rect.shrink(10.0);
        let mut y = rect.top() + 64.0;
        for (page, icon, on_icon, label) in [(Page::Home, Icon::Home, Icon::HomeFilled, "Home"), (Page::Search, Icon::Search, Icon::SearchFilled, "Search")] {
            let r = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 46.0));
            if self.nav_row(ui, r, label, if self.page == page { on_icon } else { icon }, self.page == page, Color32::TRANSPARENT).clicked() {
                if page == Page::Search {
                    self.focus_search(&ctx);
                }
                self.actions.push(Action::Navigate(page));
            }
            y += 48.0;
        }

        self.library_header(ui, Rect::from_min_size(pos2(inner.left(), y + 12.0), vec2(inner.width(), 44.0)));
        let bottom = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 50.0), inner.max);
        let list = Rect::from_min_max(pos2(inner.left(), y + 60.0), pos2(inner.right(), bottom.top() - 8.0));

        let entries = self.library_entries();
        let mut child = ui.new_child(UiBuilder::new().max_rect(list));
        child.set_clip_rect(list);
        child.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical().id_salt("lib_scroll").auto_shrink([false, false]).show_viewport(&mut child, |ui, viewport| {
            ui.set_height(entries.len() as f32 * ROW_H);
            let top = ui.min_rect().top();
            let first = (viewport.top() / ROW_H).floor().max(0.0) as usize;
            let last = ((viewport.bottom() / ROW_H).ceil().max(0.0) as usize).min(entries.len());
            for (i, entry) in entries.iter().enumerate().take(last).skip(first) {
                let row = Rect::from_min_size(pos2(list.left(), top + i as f32 * ROW_H), vec2(list.width(), ROW_H - 2.0));
                self.library_row(ui, row, entry);
            }
        });

        let on = self.page == Page::Settings;
        if self.nav_row(ui, bottom, "Settings and audio", Icon::Settings, on, white(0.05)).clicked() {
            self.actions.push(Action::Navigate(Page::Settings));
        }
        // What needs attention there: a running sleep timer or an update.
        let at = pos2(bottom.right() - 14.0, bottom.center().y);
        if let Some(sl) = self.sleep {
            let left = if sl.track_end { "1 song".to_string() } else { format!("{:.0}m", ((sl.until - self.now()) / 60.0).ceil().max(0.0)) };
            theme::text(ui.painter(), at, Align2::RIGHT_CENTER, left, theme::semibold(12.5), theme::accent());
        } else if matches!(self.update, State::Available(_) | State::Installed(_)) {
            ui.painter().circle_filled(at - vec2(4.0, 0.0), 4.0, theme::accent());
        }
    }

    fn nav_row(&mut self, ui: &mut Ui, r: Rect, label: &str, icon: Icon, on: bool, fill: Color32) -> egui::Response {
        let radius = (r.height() / 2.0) as u8;
        let resp = widgets::area_button(ui, r, ("nav", label), radius, if on { white(0.13) } else { fill }, white(if on { 0.16 } else { 0.08 }));
        let c = if on || resp.hovered() { Color32::WHITE } else { SOFT };
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 25.0, r.center().y), vec2(22.0, 22.0)), icon, c);
        theme::text(ui.painter(), pos2(r.left() + 48.0, r.center().y), Align2::LEFT_CENTER, label, theme::semibold(if label.len() > 10 { 15.0 } else { 16.0 }), c);
        resp
    }

    /// "Library" with its search, sort and create buttons.
    fn library_header(&mut self, ui: &mut Ui, r: Rect) {
        let slot = |i: f32| Rect::from_center_size(pos2(r.right() - 18.0 - i * 38.0, r.center().y), vec2(38.0, 38.0));
        let searching = self.lib_search.is_some();
        if let Some(query) = &mut self.lib_search {
            let field = Rect::from_min_max(pos2(r.left() + 4.0, r.top() + 3.0), pos2(slot(1.0).right(), r.bottom() - 3.0));
            ui.painter().rect_filled(field, 19, white(0.09));
            let mut child = ui.new_child(UiBuilder::new().max_rect(field.shrink2(vec2(14.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            child.add(
                egui::TextEdit::singleline(query)
                    .id(Id::unique("lib_search_field"))
                    .frame(egui::Frame::NONE)
                    .font(theme::semibold(14.0))
                    .hint_text(egui::RichText::new("Search in library").color(DIM))
                    .desired_width(f32::INFINITY),
            );
        } else {
            theme::text(ui.painter(), pos2(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, "Library", theme::semibold(16.0), TEXT);
            let tip = if self.store.sort_alphabetical { "Sorted A to Z. Click for recently added." } else { "Recently added first. Click for A to Z." };
            if widgets::icon_button(ui, slot(1.0), "lib_sort", Icon::Sort, 0.47, false, true).on_hover_text(tip).clicked() {
                self.store.sort_alphabetical = !self.store.sort_alphabetical;
                self.actions.push(Action::Save);
            }
        }
        let at = if searching { slot(0.0) } else { slot(2.0) };
        if widgets::icon_button(ui, at, "lib_search", if searching { Icon::Close } else { Icon::Search }, 0.47, false, true).on_hover_text(if searching { "Close the search" } else { "Search in library" }).clicked() {
            self.lib_search = if searching { None } else { Some(String::new()) };
            if !searching {
                ui.ctx().memory_mut(|m| m.request_focus(Id::unique("lib_search_field")));
            }
        }
        if searching {
            return;
        }
        let create = widgets::icon_button(ui, slot(0.0), "create", Icon::Plus, 0.52, false, true).on_hover_text("Create or import a playlist");
        egui::Popup::menu(&create).frame(widgets::menu_frame()).width(214.0).show(|ui| {
            if widgets::menu_item(ui, Icon::Note, "Create playlist") {
                self.actions.push(Action::OpenModal(Modal::NewPlaylist { name: String::new(), add: None }));
            }
            if widgets::menu_item(ui, Icon::Download, "Import playlist") {
                self.actions.push(Action::OpenModal(Modal::Import { url: String::new(), busy: false, error: None }));
            }
            if widgets::menu_item(ui, Icon::Folder, "Add a music folder") {
                self.actions.push(Action::AddFolder);
            }
            if let Some(song) = self.current() {
                let pinned = self.store.pinned.contains(&self.songs[song].path);
                if widgets::menu_item(ui, Icon::Pin, if pinned { "Unpin current track" } else { "Pin current track" }) {
                    self.actions.push(Action::TogglePin(song));
                }
            }
        });
    }

    fn library_entries(&mut self) -> Vec<Entry> {
        let filter = self.lib_search.as_deref().unwrap_or("").trim().to_lowercase();
        let mut folders: Vec<Entry> = self
            .playlists
            .iter()
            .filter(|p| filter.is_empty() || p.name.to_lowercase().contains(&filter))
            .map(|p| Entry::Folder {
                folder: p.folder.clone(),
                name: p.name.clone(),
                count: p.tracks.len(),
                scanning: p.scanning,
            })
            .collect();
        let saved: Vec<(u64, String, usize)> = self
            .store
            .playlists
            .iter()
            .filter(|p| filter.is_empty() || p.name.to_lowercase().contains(&filter))
            .map(|p| (p.id, p.name.clone(), p.tracks.len()))
            .collect();
        for (id, name, count) in saved {
            let first = self.saved_playlist(id).first().copied();
            folders.push(Entry::Saved { id, name, count, first });
        }
        if self.store.sort_alphabetical {
            folders.sort_by_key(|e| match e {
                Entry::Folder { name, .. } | Entry::Saved { name, .. } => name.to_lowercase(),
                _ => String::new(),
            });
        } else {
            folders.reverse();
        }

        // Liked songs stays on top.
        let mut entries = Vec::new();
        if filter.is_empty() || "liked songs".contains(&filter) {
            entries.push(Entry::Liked(self.liked_songs().len()));
        }
        for (pos, song) in self.pinned_songs().into_iter().enumerate() {
            let t = &self.songs[song];
            if filter.is_empty() || t.title.to_lowercase().contains(&filter) || t.artist.to_lowercase().contains(&filter) {
                entries.push(Entry::Pinned(song, pos));
            }
        }
        for (index, m) in self.mixes.iter().enumerate() {
            if filter.is_empty() || m.name.to_lowercase().contains(&filter) || m.artists.to_lowercase().contains(&filter) {
                entries.push(Entry::Mix { index, name: m.name.clone(), artists: m.artists.clone(), first: m.songs.first().copied() });
            }
        }
        entries.extend(folders);
        entries
    }

    fn library_row(&mut self, ui: &mut Ui, row: Rect, entry: &Entry) {
        let ctx = ui.ctx().clone();
        if let Entry::Pinned(song, pos) = *entry {
            self.pinned_row(ui, row, song, pos);
            return;
        }
        let (id, page) = match entry {
            Entry::Pinned(..) => unreachable!(),
            Entry::Liked(_) => ("liked".to_string(), Page::Liked),
            Entry::Folder { folder, .. } => (folder.display().to_string(), Page::Folder(folder.clone())),
            Entry::Saved { id, .. } => (format!("pl{id}"), Page::Playlist(*id)),
            Entry::Mix { index, .. } => (format!("mix{index}"), Page::Mix(*index)),
        };
        let active = self.page == page;
        let resp = widgets::area_button(ui, row, ("lib_row", &id), 16, if active { white(0.13) } else { Color32::TRANSPARENT }, white(if active { 0.16 } else { 0.07 }));
        let thumb = thumb(row);
        let cover = |app: &mut Self, first: &Option<usize>| first.and_then(|i| app.cover(&ctx, i));
        let (name, sub) = match entry {
            Entry::Pinned(..) => unreachable!(),
            Entry::Liked(n) => {
                widgets::liked_tile(ui.painter(), thumb, 11);
                ("Liked songs".to_string(), format!("{n} track{}", if *n == 1 { "" } else { "s" }))
            }
            Entry::Mix { name, artists, first, .. } => {
                let c = cover(self, first);
                widgets::paint_cover(ui, thumb, c.as_ref(), 11);
                (name.clone(), artists.clone())
            }
            Entry::Saved { name, count, first, .. } => {
                let c = cover(self, first);
                widgets::paint_cover(ui, thumb, c.as_ref(), 11);
                (name.clone(), format!("Playlist \u{00B7} {count} song{}", if *count == 1 { "" } else { "s" }))
            }
            Entry::Folder { name, count, scanning, .. } => {
                ui.painter().rect_filled(thumb, 11, theme::TRACK);
                icons::paint(ui.painter(), thumb.shrink(10.0), Icon::Folder, SOFT);
                (name.clone(), if *scanning { "Scanning\u{2026}".to_string() } else { format!("Folder \u{00B7} {count} tracks") })
            }
        };
        row_text(ui, row, &name, &sub, TEXT, 0.0);
        if resp.clicked() {
            self.actions.push(Action::Navigate(page));
        }
    }

    /// A pinned song: plays on click; the X (or right-click) unpins it.
    fn pinned_row(&mut self, ui: &mut Ui, row: Rect, song: usize, pos: usize) {
        let ctx = ui.ctx().clone();
        let resp = widgets::area_button(ui, row, ("lib_pin", song), 16, Color32::TRANSPARENT, white(0.07));
        let cover = self.cover(&ctx, song);
        widgets::paint_cover(ui, thumb(row), cover.as_ref(), 11);
        let x = Rect::from_center_size(pos2(row.right() - 18.0, row.center().y), vec2(28.0, 28.0));
        let hot = resp.hovered() || ui.rect_contains_pointer(x);
        let t = &self.songs[song];
        let color = if self.current() == Some(song) { theme::accent() } else { TEXT };
        row_text(ui, row, &t.title, &format!("Pinned \u{00B7} {}", widgets::display_or(&t.artist, "Unknown artist")), color, if hot { 26.0 } else { 0.0 });

        let mut unpin = hot && widgets::icon_button(ui, x, ("unpin", song), Icon::Close, 0.55, false, true).on_hover_text("Unpin from library").clicked();
        resp.context_menu(|ui| {
            if ui.button("Unpin from library").clicked() {
                unpin = true;
            }
        });
        if unpin {
            self.actions.push(Action::TogglePin(song));
        } else if resp.clicked() {
            let list = self.pinned_songs();
            self.actions.push(Action::PlayList(list, pos));
        }
    }
}

fn thumb(row: Rect) -> Rect {
    Rect::from_center_size(pos2(row.left() + 28.0, row.center().y), vec2(40.0, 40.0))
}

/// Name over a smaller line, right of the thumbnail; `keep` stays free on the right.
fn row_text(ui: &Ui, row: Rect, name: &str, sub: &str, color: Color32, keep: f32) {
    let x = row.left() + 59.0;
    let w = row.right() - 8.0 - keep - x;
    let g = theme::line(ui, name, theme::semibold(14.0), color, w);
    ui.painter().galley(pos2(x, row.center().y - 17.0), g, color);
    let g = theme::line(ui, sub, theme::regular(12.0), DIM, w);
    ui.painter().galley(pos2(x, row.center().y + 1.0), g, DIM);
}
