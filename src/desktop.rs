//! Tray icon and global (system-wide) media shortcuts.

use std::sync::mpsc::{Receiver, channel};

use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy, PartialEq)]
pub enum DeskEvent {
    Show,
    PlayPause,
    Next,
    Previous,
    Mini,
    Quit,
}

pub struct Desktop {
    _tray: Option<TrayIcon>,
    manager: Option<GlobalHotKeyManager>,
    keys: Vec<HotKey>,
    registered: bool,
    pub rx: Receiver<DeskEvent>,
}

/// The app icon as RGBA pixels, `size` px square.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let img = image::load_from_memory(include_bytes!("../assets/icon.png")).map(|i| i.to_rgba8());
    match img {
        Ok(img) => image::imageops::resize(&img, size, size, image::imageops::FilterType::Lanczos3).into_raw(),
        Err(_) => vec![0; (size * size * 4) as usize],
    }
}

impl Desktop {
    pub fn new(ctx: &egui::Context, shortcuts: bool) -> Self {
        let (tx, rx) = channel();

        // Tray menu.
        let show = MenuItem::new("Show Sigil", true, None);
        let play = MenuItem::new("Play / Pause", true, None);
        let next = MenuItem::new("Next", true, None);
        let prev = MenuItem::new("Previous", true, None);
        let mini = MenuItem::new("Mini player", true, None);
        let quit = MenuItem::new("Quit Sigil", true, None);
        let menu = Menu::new();
        let sep = PredefinedMenuItem::separator();
        let sep2 = PredefinedMenuItem::separator();
        let _ = menu.append_items(&[&show, &sep, &play, &next, &prev, &mini, &sep2, &quit]);
        let ids = [
            (show.id().clone(), DeskEvent::Show),
            (play.id().clone(), DeskEvent::PlayPause),
            (next.id().clone(), DeskEvent::Next),
            (prev.id().clone(), DeskEvent::Previous),
            (mini.id().clone(), DeskEvent::Mini),
            (quit.id().clone(), DeskEvent::Quit),
        ];
        let icon = tray_icon::Icon::from_rgba(icon_rgba(32), 32, 32).ok();
        let mut builder = TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip("Sigil").with_menu_on_left_click(false);
        if let Some(icon) = icon {
            builder = builder.with_icon(icon);
        }
        let tray = builder.build().ok();
        {
            let (tx, ctx) = (tx.clone(), ctx.clone());
            MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
                if let Some((_, ev)) = ids.iter().find(|(id, _)| *id == e.id) {
                    let _ = tx.send(*ev);
                    ctx.request_repaint();
                }
            }));
        }
        {
            let (tx, ctx) = (tx.clone(), ctx.clone());
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                let show = match e {
                    TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => true,
                    TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => true,
                    _ => false,
                };
                if show {
                    let _ = tx.send(DeskEvent::Show);
                    ctx.request_repaint();
                }
            }));
        }

        // Media keys, plus Ctrl+Alt+Space / Right / Left for keyboards without them.
        let ctrl_alt = Some(Modifiers::CONTROL | Modifiers::ALT);
        let binds = [
            (HotKey::new(None, Code::MediaPlayPause), DeskEvent::PlayPause),
            (HotKey::new(None, Code::MediaTrackNext), DeskEvent::Next),
            (HotKey::new(None, Code::MediaTrackPrevious), DeskEvent::Previous),
            (HotKey::new(ctrl_alt, Code::Space), DeskEvent::PlayPause),
            (HotKey::new(ctrl_alt, Code::ArrowRight), DeskEvent::Next),
            (HotKey::new(ctrl_alt, Code::ArrowLeft), DeskEvent::Previous),
        ];
        let keys: Vec<HotKey> = binds.iter().map(|(k, _)| *k).collect();
        let map: Vec<(u32, DeskEvent)> = binds.iter().map(|(k, e)| (k.id(), *e)).collect();
        {
            let ctx = ctx.clone();
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state != HotKeyState::Pressed {
                    return;
                }
                if let Some((_, ev)) = map.iter().find(|(id, _)| *id == e.id) {
                    let _ = tx.send(*ev);
                    ctx.request_repaint();
                }
            }));
        }
        let mut d = Self { _tray: tray, manager: GlobalHotKeyManager::new().ok(), keys, registered: false, rx };
        d.set_shortcuts(shortcuts);
        d
    }

    /// Registers or releases the global shortcuts. Keys another app already
    /// owns are skipped.
    pub fn set_shortcuts(&mut self, on: bool) {
        let Some(m) = &self.manager else { return };
        if on && !self.registered {
            for k in &self.keys {
                let _ = m.register(*k);
            }
        } else if !on && self.registered {
            for k in &self.keys {
                let _ = m.unregister(*k);
            }
        }
        self.registered = on;
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> isize;
    fn SetProcessWorkingSetSize(process: isize, min: usize, max: usize) -> i32;
}

/// Hands memory the app is not using right now back to Windows, as Riff does
/// when its window goes to the background. Pages come back when needed.
pub fn trim_memory() {
    #[cfg(windows)]
    // SAFETY: both calls take no pointers; (usize::MAX, usize::MAX) asks
    // Windows to empty the current process's working set.
    unsafe {
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}
