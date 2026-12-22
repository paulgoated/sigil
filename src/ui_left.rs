//! Left panel: "Your Library" with Liked songs and one playlist per folder.

use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, Ui, UiBuilder, ViewportCommand, pos2, vec2};

use crate::app::{Action, AudioTab, Overlay, Page, RightView, SigilApp};
use crate::icons::{self, Icon};
use crate::theme::{self, ON_SURFACE, white};
use crate::widgets::{self, DIM};

pub const PANEL: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
const ROW_H: f32 = 51.0;

enum Entry {
    Liked(usize),
    /// A song pinned under Liked songs: (song, position in the pinned list).
    Pinned(usize, usize),
    Mix { index: usize, name: String, artists: String, first: Option<usize> },
    Saved { id: u64, name: String, count: usize, first: Option<usize> },
    Folder { folder: PathBuf, name: String, count: usize, first: Option<usize>, scanning: bool },
}

impl SigilApp {
    pub fn left_panel(&mut self, ui: &mut Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(rect, 10, crate::theme::glass(crate::theme::surface(PANEL, 0)));

        // Header doubles as a window drag handle (Riff's window has no OS title bar).
        let header = Rect::from_min_size(rect.min, vec2(rect.width(), 40.0));
        let drag = ui.interact(header, Id::unique("left_drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        let p = ui.painter();
        let hy = rect.top() + 18.0;
        icons::paint(p, Rect::from_center_size(pos2(rect.left() + 20.0, hy), vec2(16.0, 16.0)), Icon::LibraryBox, ON_SURFACE);
        p.text(pos2(rect.left() + 34.0, hy), Align2::LEFT_CENTER, "Your Library", theme::bold(16.5), ON_SURFACE);

        let create = Rect::from_min_size(pos2(rect.right() - 92.0, hy - 13.0), vec2(80.0, 26.0));
        let create_resp = widgets::area_button(ui, create, "create", 13, white(0.12), white(0.18));
        egui::Popup::menu(&create_resp).frame(widgets::menu_frame()).width(214.0).show(|ui| {
            if widgets::menu_item(ui, Icon::Note, "Create playlist") {
                self.actions.push(Action::OpenModal(crate::app::Modal::NewPlaylist { name: String::new(), add: None }));
            }
            if widgets::menu_item(ui, Icon::Download, "Import playlist") {
                self.actions.push(Action::OpenModal(crate::app::Modal::Import { url: String::new(), busy: false, error: None }));
            }
            if let Some(song) = self.current() {
                let pinned = self.store.pinned.contains(&self.songs[song].path);
                if widgets::menu_item(ui, Icon::Pin, if pinned { "Unpin current track" } else { "Pin current track" }) {
                    self.actions.push(Action::TogglePin(song));
                }
            }
        });
        let p = ui.painter();
        let plus = Rect::from_center_size(pos2(create.left() + 17.0, create.center().y), vec2(14.0, 14.0));
        p.circle_filled(plus.center(), 7.0, ON_SURFACE);
        icons::paint(p, plus.shrink(2.5), Icon::Plus, Color32::BLACK);
        p.text(pos2(create.left() + 29.0, create.center().y), Align2::LEFT_CENTER, "Create", theme::semibold(14.0), ON_SURFACE);

        // Search + sort row.
        let ry = rect.top() + 56.0;
        let search_btn = Rect::from_center_size(pos2(rect.left() + 24.0, ry), vec2(26.0, 26.0));
        let searching = self.lib_search.is_some();
        if widgets::icon_button(ui, search_btn, "lib_search", Icon::Search, 0.78, searching, true).clicked() {
            self.lib_search = if searching { None } else { Some(String::new()) };
            if !searching {
                ctx.memory_mut(|m| m.request_focus(Id::unique("lib_search_field")));
            }
        }

        let sort_label = if self.store.sort_alphabetical { "Alphabetical" } else { "Recently added" };
        let g = theme::line(ui, sort_label, theme::semibold(13.0), ON_SURFACE, 200.0);
        let sort = Rect::from_min_max(pos2(rect.right() - 30.0 - g.size().x, ry - 12.0), pos2(rect.right() - 10.0, ry + 12.0));
        let resp = ui.interact(sort, Id::unique("lib_sort"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let color = if resp.hovered() { Color32::WHITE } else { ON_SURFACE };
        ui.painter().galley(pos2(sort.left(), ry - g.size().y / 2.0), g, color);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(sort.right() - 8.0, ry), vec2(13.0, 13.0)), Icon::Sort, color);
        if resp.clicked() {
            self.store.sort_alphabetical = !self.store.sort_alphabetical;
        }

        if let Some(query) = &mut self.lib_search {
            let field = Rect::from_min_max(pos2(search_btn.right() + 6.0, ry - 14.0), pos2(sort.left() - 10.0, ry + 14.0));
            ui.painter().rect_filled(field, 6, white(0.08));
            let mut child = ui.new_child(UiBuilder::new().max_rect(field.shrink2(vec2(8.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            child.add(
                egui::TextEdit::singleline(query)
                    .id(Id::unique("lib_search_field"))
                    .frame(egui::Frame::NONE)
                    .font(theme::regular(13.5))
                    .hint_text(egui::RichText::new("Search in Your Library").color(DIM))
                    .desired_width(f32::INFINITY),
            );
        }

        // Entries.
        let entries = self.library_entries();
        let list = Rect::from_min_max(pos2(rect.left(), rect.top() + 78.0), pos2(rect.right(), rect.bottom() - 52.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(list));
        child.set_clip_rect(list);
        egui::ScrollArea::vertical().id_salt("lib_scroll").auto_shrink([false, false]).show(&mut child, |ui| {
            for entry in &entries {
                let (row, _) = ui.allocate_exact_size(vec2(list.width(), ROW_H), Sense::hover());
                let row = row.shrink2(vec2(8.0, 1.0));
                self.library_row(ui, row, entry);
            }
        });

        // Bottom icons: settings and equalizer come in later stages; queue works now.
        let by = rect.bottom() - 24.0;
        let xs = [0.18, 0.5, 0.82].map(|f| rect.left() + rect.width() * f);
        let settings = Rect::from_center_size(pos2(xs[0], by), vec2(26.0, 26.0));
        if widgets::icon_button(ui, settings, "settings", Icon::Settings, 0.78, self.overlay == Overlay::Settings, true).on_hover_text("Settings").clicked() {
            self.toggle_overlay(Overlay::Settings);
        }
        let eq = Rect::from_center_size(pos2(xs[1], by), vec2(26.0, 26.0));
        self.audio_toggles.push(eq);
        if widgets::icon_button(ui, eq, "eq", Icon::Sliders, 0.78, self.overlay == Overlay::Audio, true).on_hover_text("Audio").clicked() {
            self.audio_tab = AudioTab::Eq;
            self.toggle_overlay(Overlay::Audio);
        }
        let queue = Rect::from_center_size(pos2(xs[2], by), vec2(26.0, 26.0));
        let queue_open = self.store.right_panel && self.right_view == RightView::Queue;
        if widgets::icon_button(ui, queue, "left_queue", Icon::Queue, 0.78, queue_open, true).on_hover_text("Queue").clicked() {
            self.actions.push(Action::ShowRight(RightView::Queue));
        }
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
                first: p.tracks.first().copied(),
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

        // Liked songs stays pinned on top, like in Riff.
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
        let active = self.search.trim().is_empty() && self.page == page;
        let resp = ui.interact(row, Id::unique(("lib_row", &id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if active {
            ui.painter().rect_filled(row, 6, white(0.08));
        } else if resp.hovered() {
            ui.painter().rect_filled(row, 6, white(0.05));
        }

        let thumb = Rect::from_center_size(pos2(row.left() + 27.0, row.center().y), vec2(38.0, 38.0));
        let text_x = thumb.right() + 9.0;
        let text_w = row.right() - text_x - 8.0;

        let (name, sub) = match entry {
            Entry::Pinned(..) => unreachable!(),
            Entry::Liked(n) => {
                widgets::liked_tile(ui.painter(), thumb, 4);
                ("Liked songs".to_string(), format!("{n} song{}", if *n == 1 { "" } else { "s" }))
            }
            Entry::Mix { index, name, artists, first } => {
                let cover = first.and_then(|i| self.cover(&ctx, i));
                widgets::mix_tile(ui, thumb, cover.as_ref(), *index, name, 4);
                (name.clone(), format!("Mix \u{2022} {artists}"))
            }
            Entry::Saved { name, count, first, .. } => {
                let cover = first.and_then(|i| self.cover(&ctx, i));
                widgets::paint_cover(ui, thumb, cover.as_ref(), 4);
                (name.clone(), format!("Playlist \u{2022} {count} songs"))
            }
            Entry::Folder { name, count, first, scanning, .. } => {
                let cover = first.and_then(|i| self.cover(&ctx, i));
                widgets::paint_cover(ui, thumb, cover.as_ref(), 4);
                let sub = if *scanning { "Scanning…".to_string() } else { format!("{count} tracks") };
                (name.clone(), sub)
            }
        };

        let name_color = if active { Color32::WHITE } else { ON_SURFACE };
        let g = theme::line(ui, &name, theme::semibold(15.0), name_color, text_w);
        ui.painter().galley(pos2(text_x, row.center().y - 18.0), g, name_color);
        let mut sub_x = text_x;
        if matches!(entry, Entry::Liked(_)) {
            icons::paint(ui.painter(), Rect::from_center_size(pos2(text_x + 5.0, row.center().y + 9.0), vec2(10.0, 10.0)), Icon::Pin, DIM);
            sub_x += 14.0;
        }
        let g = theme::line(ui, &sub, theme::regular(13.0), DIM, text_w - (sub_x - text_x));
        ui.painter().galley(pos2(sub_x, row.center().y + 1.0), g, DIM);

        if resp.clicked() {
            self.actions.push(Action::Navigate(page));
        }
    }

    /// A pinned song: plays on click; the X (or right-click) unpins it.
    fn pinned_row(&mut self, ui: &mut Ui, row: Rect, song: usize, pos: usize) {
        let ctx = ui.ctx().clone();
        let resp = ui.interact(row, Id::unique(("lib_pin", song)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let current = self.current() == Some(song);
        if resp.hovered() {
            ui.painter().rect_filled(row, 6, white(0.05));
        }
        let thumb = Rect::from_center_size(pos2(row.left() + 27.0, row.center().y), vec2(38.0, 38.0));
        let cover = self.cover(&ctx, song);
        widgets::paint_cover(ui, thumb, cover.as_ref(), 4);
        let text_x = thumb.right() + 9.0;
        let text_w = row.right() - text_x - 34.0;
        let t = self.songs[song].clone();
        let name_color = if current { theme::accent() } else { ON_SURFACE };
        let g = theme::line(ui, &t.title, theme::semibold(15.0), name_color, text_w);
        ui.painter().galley(pos2(text_x, row.center().y - 18.0), g, name_color);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(text_x + 5.0, row.center().y + 9.0), vec2(10.0, 10.0)), Icon::Pin, DIM);
        let sub = format!("Song \u{2022} {}", widgets::display_or(&t.artist, "Unknown artist"));
        let g = theme::line(ui, &sub, theme::regular(13.0), DIM, text_w - 14.0);
        ui.painter().galley(pos2(text_x + 14.0, row.center().y + 1.0), g, DIM);

        let x = Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), vec2(24.0, 24.0));
        let mut unpin = false;
        if resp.hovered() || ui.rect_contains_pointer(x) {
            unpin = widgets::icon_button(ui, x, ("unpin", song), Icon::Close, 0.6, false, true).on_hover_text("Unpin from sidebar").clicked();
        }
        resp.context_menu(|ui| {
            if ui.button("Unpin from sidebar").clicked() {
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
