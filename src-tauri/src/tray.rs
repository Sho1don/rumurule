//! Status-area icon: session state at a glance and quick actions.

use std::sync::Mutex;

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State,
};

use crate::system_proxy::SystemProxy;
use crate::xray::{Status, XrayManager};

/// Menu handles the watcher keeps in sync, and one label per language shared with the interface switch.
fn text(locale: &str, key: &str) -> &'static str {
    match (locale, key) {
        ("ru", "disconnected") => "Не подключено",
        ("ru", "connectedTun") => "Подключено – TUN",
        ("ru", "connectedProxy") => "Подключено – прокси",
        ("ru", "open") => "Открыть RumuRule",
        ("ru", "disconnect") => "Отключить",
        ("ru", "quit") => "Выход",
        (_, "connectedTun") => "Connected – TUN",
        (_, "connectedProxy") => "Connected – proxy",
        (_, "open") => "Open RumuRule",
        (_, "disconnect") => "Disconnect",
        (_, "quit") => "Quit",
        _ => "Disconnected",
    }
}

pub struct Tray {
    status: MenuItem<tauri::Wry>,
    open: MenuItem<tauri::Wry>,
    disconnect: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
    locale: Mutex<String>,
    /// Empty while disconnected, otherwise the capture mode of the live session.
    mode: Mutex<String>,
}

impl Tray {
    /// Reflects the current session in the menu.
    pub fn sync(&self, status: &Status) {
        let mode = if !status.running {
            ""
        } else if status.mode == "tun" {
            "tun"
        } else {
            "proxy"
        };
        *self.mode.lock().expect("tray mode poisoned") = mode.to_string();
        let locale = self.locale.lock().expect("tray locale poisoned").clone();
        let key = match mode {
            "tun" => "connectedTun",
            "proxy" => "connectedProxy",
            _ => "disconnected",
        };
        let _ = self.status.set_text(text(&locale, key));
        let _ = self.disconnect.set_enabled(status.running);
    }

    /// Follows the language picked in the interface; the status keeps its mode.
    pub fn set_locale(&self, locale: &str) {
        let locale = if locale == "ru" { "ru" } else { "en" };
        *self.locale.lock().expect("tray locale poisoned") = locale.to_string();
        let _ = self.open.set_text(text(locale, "open"));
        let _ = self.disconnect.set_text(text(locale, "disconnect"));
        let _ = self.quit.set_text(text(locale, "quit"));
        let mode = self.mode.lock().expect("tray mode poisoned").clone();
        let key = match mode.as_str() {
            "tun" => "connectedTun",
            "proxy" => "connectedProxy",
            _ => "disconnected",
        };
        let _ = self.status.set_text(text(locale, key));
    }
}

/// The interface knows the locale; the native menu cannot read it by itself.
#[tauri::command]
pub fn tray_set_locale(locale: String, tray: State<'_, Tray>) {
    tray.set_locale(&locale);
}

/// Builds the tray icon. A desktop without a status area is not an error.
pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Disconnected", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open RumuRule", true, None::<&str>)?;
    let disconnect = MenuItem::with_id(app, "disconnect", "Disconnect", false, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&status, &separator, &open, &disconnect, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("RumuRule")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show(app),
            "disconnect" => {
                let proxy = app.state::<SystemProxy>();
                let _ = proxy.disable();
                let _ = app.state::<XrayManager>().stop();
            }
            "quit" => {
                let proxy = app.state::<SystemProxy>();
                let _ = proxy.disable();
                let _ = app.state::<XrayManager>().stop();
                app.state::<crate::Quitting>().0.store(true, std::sync::atomic::Ordering::Relaxed);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });

    // Feed the tray a real PNG: without one the panel shows a generic symbol.
    let icon = match tauri::image::Image::from_bytes(include_bytes!(
        "../icons/128x128.png"
    )) {
        Ok(icon) => Some(icon),
        Err(_) => app.default_window_icon().cloned(),
    };
    if let Some(icon) = icon {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    app.manage(Tray {
        status,
        open,
        disconnect,
        quit,
        locale: Mutex::new("en".into()),
        mode: Mutex::new(String::new()),
    });
    Ok(())
}

/// Brings the main window back, rebuilding it when the tray destroyed it.
fn show(app: &AppHandle) {
    crate::window::open(app);
}
