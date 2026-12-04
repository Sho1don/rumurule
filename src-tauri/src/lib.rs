mod commands;
#[cfg(target_os = "android")]
mod headless;
mod session;
mod single;
mod splash;
mod system_proxy;
mod theme;
#[cfg(desktop)]
mod tray;
#[cfg(target_os = "android")]
mod bridge;
// The privileged paths live on the desktop; a phone reaches the same ends through the app-local core, so they are unused there.
#[cfg_attr(mobile, allow(dead_code))]
mod tun;
#[cfg(target_os = "android")]
mod vpn;
#[cfg_attr(mobile, allow(dead_code))]
mod window;
mod xray;

use std::sync::atomic::AtomicBool;
#[cfg(desktop)]
use std::sync::atomic::Ordering;

use tauri::{Manager, RunEvent};

use commands::profiles::Profiles;
use commands::settings::SettingsStore;
use system_proxy::SystemProxy;
use xray::XrayManager;

/// Set when the user quit from the tray, so the "keep running while the tray exists" rule does not hold the process back.
#[derive(Default)]
pub struct Quitting(pub AtomicBool);

/// Platform id for the UI: desktop-only rows have nothing to do on a phone.
#[tauri::command]
fn platform() -> &'static str {
    std::env::consts::OS
}

/// `libayatana-appindicator3` announces its deprecation through `g_log`; that advice is for application authors, not users, so the one line is dropped here and every other GLib message passes through.
#[cfg(target_os = "linux")]
fn quiet_appindicator_notice() {
    glib::log_set_writer_func(|level, fields| {
        let notice = fields.iter().any(|field| {
            field.key() == "MESSAGE"
                && field
                    .value_str()
                    .is_some_and(|text| text.contains("libayatana-appindicator-glib"))
        });
        if notice {
            glib::LogWriterOutput::Handled
        } else {
            glib::log_writer_default(level, fields)
        }
    });
}

/// Wayland takes the app id from the program name and KWin looks up the desktop entry by it; renaming the binary to `slop.rumurule` lets KWin find the .desktop file and icons instead of "unknown application".
#[cfg(target_os = "linux")]
fn name_application() {
    glib::set_prgname(Some("slop.rumurule"));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    {
        name_application();
        quiet_appindicator_notice();
    }

    // A second launch hands over to the running copy and stops here, before it opens ports or puts a second icon in the tray.
    let listener = match single::claim() {
        single::Claim::Owner(listener) => Some(listener),
        single::Claim::AlreadyRunning => return,
        single::Claim::Unavailable => None,
    };

    #[allow(unused_mut)]
    let mut builder = tauri::Builder::default();
    // The core on a phone reports its session through the system VPN service.
    #[cfg(target_os = "android")]
    {
        builder = builder.plugin(vpn::init());
    }

    builder
        .manage(XrayManager::default())
        .manage(commands::ping::ServerChecks::default())
        .manage(Quitting::default())
        .manage(window::WindowState::default())
        .manage(splash::Splash::default())
        .setup(move |app| {
            #[cfg(target_os = "android")]
            {
                xray::binary::prepare(app.handle());
                headless::set_app(app.handle().clone());
            }
            let profiles = Profiles::open(app.handle()).map_err(std::io::Error::other)?;
            app.manage(profiles);
            let settings = SettingsStore::open(app.handle()).map_err(std::io::Error::other)?;
            app.manage(settings);
            let proxy = SystemProxy::open(app.handle()).map_err(std::io::Error::other)?;
            app.manage(proxy);
            theme::spawn_watcher(app.handle().clone());
            #[cfg(desktop)]
            if let Err(error) = tray::build(app.handle()) {
                eprintln!("[tray] {error}");
            }
            session::spawn(app.handle().clone());
            window::apply_override(app);
            splash::guard_startup(app.handle());
            if let Some(window) = app.get_webview_window("main") {
                window::lock_zoom(&window);
            }
            if let Some(listener) = listener {
                let handle = app.handle().clone();
                single::listen(listener, move || single::bring_forward(&handle));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            platform,
            commands::tunnel::core_name,
            commands::tunnel::profile_from_link,
            commands::tunnel::disconnect,
            commands::tunnel::tunnel_status,
            commands::update::update_check,
            commands::tunnel::tun_prereqs,
            commands::tunnel::helper_install,
            commands::tunnel::setup_state,
            #[cfg(target_os = "android")]
            commands::tile::tile_prepare,
            #[cfg(target_os = "android")]
            commands::tile::tile_status,
            commands::profiles::profiles_list,
            commands::profiles::profile_add,
            commands::profiles::profile_rename,
            commands::profiles::profile_pin,
            commands::profiles::profile_remove,
            commands::profiles::subscriptions_list,
            commands::profiles::subscription_add,
            commands::profiles::subscription_refresh,
            commands::profiles::subscription_rename,
            commands::profiles::subscription_remove,
            commands::profiles::connect_entry,
            commands::ping::ping_entry,
            commands::ping::check_servers,
            commands::ping::check_results,
            commands::settings::settings_get,
            commands::settings::settings_set_hwid,
            commands::settings::settings_set_show_address,
            commands::settings::settings_set_developer,
            commands::settings::settings_set_system_proxy,
            commands::settings::settings_set_ping,
            commands::settings::settings_set_split,
            commands::settings::settings_set_tunnel_mode,
            commands::settings::settings_reset_hwid,
            commands::settings::settings_set_apps,
            commands::apps::apps_list,
            commands::about::app_info,
            commands::links::open_url,
            commands::links::system_bars,
            theme::system_theme,
            #[cfg(desktop)]
            tray::tray_set_locale,
            splash::ui_boot
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api: _api, .. } = event {
                // With a tray the window is destroyed, not hidden: a hidden webview keeps WebKit alive and costs more than the whole Rust side; the tray rebuilds it.
                #[cfg(desktop)]
                if window.app_handle().try_state::<tray::Tray>().is_some() {
                    _api.prevent_close();
                    if let Some(webview) = window.app_handle().get_webview_window(window.label()) {
                        window::remember(&webview);
                    }
                    let app = window.app_handle().clone();
                    let _ = window.destroy();
                    // WebKit writes its storage while unwinding asynchronously, and the process is stopped after that, so the last tab and server survive a close.
                    std::thread::spawn(move || {
                        std::thread::sleep(window::FLUSH);
                        window::release_web_processes(&app);
                    });
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build RumuRule")
        .run(|app, event| match event {
            // Destroying the last window asks the app to exit; the tray keeps it alive so the session and its fuse survive.
            RunEvent::ExitRequested { api: _api, .. } => {
                #[cfg(desktop)]
                if app.try_state::<tray::Tray>().is_some() && !app.state::<Quitting>().0.load(Ordering::Relaxed) {
                    _api.prevent_exit();
                }
            }
            RunEvent::Exit => {
                let proxy = app.state::<SystemProxy>();
                let _ = proxy.disable();
                #[cfg(target_os = "android")]
                bridge::stop();
                let manager = app.state::<XrayManager>();
                let _ = manager.stop();
                #[cfg(target_os = "android")]
                vpn::stop(app);
            }
            _ => {}
        });
}
