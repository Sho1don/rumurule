//! Startup: the main window appears as soon as the page has painted its boot
//! overlay. The overlay lives inside the page, so the app needs no second
//! window and no second web view; WebKit used to keep the splash's process
//! cached after the card closed, which cost a whole web process for the rest
//! of the session.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager};

/// How long the window may stay hidden when the page never reports in.
const STARTUP_LIMIT: Duration = Duration::from_secs(6);

#[derive(Default)]
pub struct Splash {
    shown: AtomicBool,
}

impl Splash {
    /// The page painted the boot overlay; the window can appear.
    pub fn boot(&self, app: &AppHandle) {
        if self.shown.swap(true, Ordering::SeqCst) {
            return;
        }
        // Window calls belong to the event loop thread; the command arrives on
        // a worker, so the work is handed over rather than done there.
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(main) = handle.get_webview_window("main") {
                let _ = main.show();
                let _ = main.set_focus();
            }
        });
    }

    /// Whether the boot overlay still covers the startup; a second launch waits.
    pub fn is_up(&self) -> bool {
        !self.shown.load(Ordering::SeqCst)
    }
}

/// Reveals the main window even if the page never reports back.
pub fn guard_startup(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(STARTUP_LIMIT);
        let app = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            app.state::<Splash>().boot(&app);
        });
    });
}

/// The page painted the boot overlay and is about to load its data.
#[tauri::command]
pub fn ui_boot(app: AppHandle) {
    app.state::<Splash>().boot(&app);
}
