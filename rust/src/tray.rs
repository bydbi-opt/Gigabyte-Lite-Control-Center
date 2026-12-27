//! Notification-area icon, context menu and tooltip.

use std::collections::VecDeque;
use std::sync::Mutex;

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::ui_app::App;
use crate::ui_theme;

/// An event delivered by the tray icon or its context menu.
pub enum TrayMessage {
    Icon(TrayIconEvent),
    Menu(MenuEvent),
}

static MESSAGES: Mutex<VecDeque<TrayMessage>> = Mutex::new(VecDeque::new());

fn push_message(msg: TrayMessage) {
    if let Ok(mut q) = MESSAGES.lock() {
        if q.len() < 64 {
            q.push_back(msg);
        }
    }
    // Wake the event loop right away so the click is handled without waiting
    // for the next periodic frame.
    crate::winmsg::wake();
}

pub fn poll_message() -> Option<TrayMessage> {
    MESSAGES.lock().ok().and_then(|mut q| q.pop_front())
}

/// Start the background listeners for tray icon and menu events. They block
/// on the tray-icon channels instead of polling, and wake the UI event loop
/// for every event; the application drains the queue during its frame.
pub fn start_listeners() {
    let _ = std::thread::Builder::new()
        .name("tray-icon-events".into())
        .stack_size(128 * 1024)
        .spawn(|| {
            let rx = TrayIconEvent::receiver();
            while let Ok(ev) = rx.recv() {
                push_message(TrayMessage::Icon(ev));
            }
        });
    let _ = std::thread::Builder::new()
        .name("tray-menu-events".into())
        .stack_size(128 * 1024)
        .spawn(|| {
            let rx = MenuEvent::receiver();
            while let Ok(ev) = rx.recv() {
                push_message(TrayMessage::Menu(ev));
            }
        });
}

fn build_menu(app: &App) -> Menu {
    let menu = Menu::new();
    let open = MenuItem::with_id("open", app.tr("tray_open"), true, None);
    let exit = MenuItem::with_id("exit", app.tr("tray_exit"), true, None);
    let _ = menu.append_items(&[&open, &PredefinedMenuItem::separator(), &exit]);
    menu
}

fn tooltip_text(app: &App) -> String {
    if !app.settings.show_temps_in_tray {
        return app.tr("tray_tooltip_plain").to_string();
    }
    let snap = app.snapshot();
    if !snap.hardware_ok {
        return app.tr("tray_tooltip_plain").to_string();
    }
    app.tr("tray_tooltip")
        .replacen("{}", &snap.cpu_temp.max(0).to_string(), 1)
        .replacen("{}", &snap.gpu_temp.max(0).to_string(), 1)
        .replacen("{}", &snap.cpu_fan_rpm().max(0).to_string(), 1)
}

pub fn create_tray(app: &App) -> Option<TrayIcon> {
    let (rgba, w, h) = ui_theme::tray_icon_rgba()?;
    let icon = Icon::from_rgba(rgba, w, h).ok()?;
    TrayIconBuilder::new()
        .with_menu(Box::new(build_menu(app)))
        .with_icon(icon)
        .with_tooltip(tooltip_text(app))
        .with_menu_on_left_click(false)
        .build()
        .ok()
}

/// Rebuild the menu and tooltip after a language or settings change.
pub fn rebuild_menu(app: &mut App) {
    if let Some(tray) = &app.tray {
        tray.set_menu(Some(Box::new(build_menu(app))));
        let _ = tray.set_tooltip(Some(tooltip_text(app)));
    }
}

pub fn update_tooltip(app: &App) {
    let Some(tray) = &app.tray else { return };
    let _ = tray.set_tooltip(Some(tooltip_text(app)));
}
