use std::{fs, path::PathBuf, sync::Mutex};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use rumurule_core::{
    fetch, panel_error, parse_configs, parse_link, parse_subscription, Entry, Imported, Profile,
    Store, Subscription,
};
#[cfg(desktop)]
use rumurule_core::TunnelMode;

use crate::commands::settings::{apply_proxy, SettingsStore};
use crate::system_proxy::SystemProxy;
use crate::xray::{emit_progress, Status, LOG_EVENT};

pub struct Profiles {
    path: PathBuf,
    store: Mutex<Store>,
}

impl Profiles {
    /// A saved entry with its full config, for batch probes.
    pub fn entries(&self) -> Vec<Entry> {
        let store = self.store.lock().expect("profiles poisoned");
        store.entries.clone()
    }

    pub fn entry(&self, id: &str) -> Option<Entry> {
        let store = self.store.lock().expect("profiles poisoned");
        store
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
    }

    pub fn open(app: &AppHandle) -> Result<Self, String> {
        let dir = app
            .path()
            .app_config_dir()
            .map_err(|e| format!("cannot resolve config dir: {e}"))?;
        fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        #[cfg(unix)]
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
            .map_err(|e| format!("cannot protect {}: {e}", dir.display()))?;
        let path = dir.join("profiles.json");
        let store = Store::load(&path).map_err(|e| e.to_string())?;
        Ok(Self {
            path,
            store: Mutex::new(store),
        })
    }

    fn persist(&self, store: &Store) -> Result<(), String> {
        store.save(&self.path).map_err(|e| e.to_string())
    }
}

/// The core config for one entry with the split rules applied: the window and the tile both use it, and a subscription config needs the rules carried into its own routing table.
pub(crate) fn config_for(
    entry: &Entry,
    settings: &rumurule_core::Settings,
) -> Result<serde_json::Value, String> {
    let mut config = match &entry.config {
        Some(config) => rumurule_core::config::proxy_config(config),
        None => {
            let profile = parse_link(&entry.link).map_err(|e| e.to_string())?;
            rumurule_core::config::build_config(&profile)
        }
    };
    rumurule_core::config::apply_split(&mut config, &settings.split);
    Ok(config)
}

/// Entry as exposed to the UI: the full Xray config stays on the backend.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    pub id: String,
    pub link: String,
    pub profile: Profile,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subscription: Option<String>,
    pub pinned: bool,
}

impl From<&Entry> for EntryView {
    fn from(entry: &Entry) -> Self {
        Self {
            id: entry.id.clone(),
            link: entry.link.clone(),
            profile: entry.profile.clone(),
            subscription: entry.subscription.clone(),
            pinned: entry.pinned,
        }
    }
}

fn views(entries: &[Entry]) -> Vec<EntryView> {
    entries.iter().map(EntryView::from).collect()
}

/// Validate a subscription body and return its servers (JSON configs or links).
fn prepare(body: &str) -> Result<Vec<Imported>, String> {
    if let Some(configs) = parse_configs(body) {
        return Ok(configs);
    }

    let imported = parse_subscription(body);
    if let Some(message) = panel_error(&imported) {
        return Err(format!("panel returned an error instead of servers: {message}"));
    }
    if imported.is_empty() {
        return Err("subscription contains no supported links".into());
    }
    Ok(imported)
}

fn insert(store: &mut Store, items: Vec<Imported>, subscription_id: &str) -> usize {
    let count = items.len();
    for item in items {
        let owner = Some(subscription_id.to_string());
        match item.config {
            Some(config) => store.upsert_config(config, item.profile, owner),
            None => store.upsert(&item.link, item.profile, owner),
        };
    }
    count
}

#[tauri::command]
pub fn profiles_list(state: State<'_, Profiles>) -> Vec<EntryView> {
    views(&state.store.lock().expect("profiles poisoned").entries)
}

#[tauri::command]
pub fn profile_add(state: State<'_, Profiles>, link: String) -> Result<EntryView, String> {
    let link = link.trim().to_string();
    let profile = parse_link(&link).map_err(|e| e.to_string())?;

    let mut store = state.store.lock().expect("profiles poisoned");
    let entry = store.upsert(&link, profile, None);
    state.persist(&store)?;
    Ok(EntryView::from(&entry))
}

#[tauri::command]
pub fn profile_rename(
    state: State<'_, Profiles>,
    id: String,
    name: String,
) -> Result<Vec<EntryView>, String> {
    let mut store = state.store.lock().expect("profiles poisoned");
    if !store.rename_entry(&id, &name) {
        return Err(format!("unknown profile {id}"));
    }
    state.persist(&store)?;
    Ok(views(&store.entries))
}

#[tauri::command]
pub fn profile_pin(
    state: State<'_, Profiles>,
    id: String,
    pinned: bool,
) -> Result<Vec<EntryView>, String> {
    let mut store = state.store.lock().expect("profiles poisoned");
    if !store.set_entry_pinned(&id, pinned) {
        return Err(format!("unknown profile {id}"));
    }
    state.persist(&store)?;
    Ok(views(&store.entries))
}

#[tauri::command]
pub fn profile_remove(state: State<'_, Profiles>, id: String) -> Result<Vec<EntryView>, String> {
    let mut store = state.store.lock().expect("profiles poisoned");
    store.remove_entry(&id);
    state.persist(&store)?;
    Ok(views(&store.entries))
}

#[tauri::command]
pub fn subscription_rename(
    state: State<'_, Profiles>,
    id: String,
    title: String,
) -> Result<Vec<Subscription>, String> {
    let mut store = state.store.lock().expect("profiles poisoned");
    if !store.rename_subscription(&id, title.trim()) {
        return Err(format!("unknown subscription {id}"));
    }
    state.persist(&store)?;
    Ok(store.subscriptions.clone())
}

#[tauri::command]
pub fn subscriptions_list(state: State<'_, Profiles>) -> Vec<Subscription> {
    state
        .store
        .lock()
        .expect("profiles poisoned")
        .subscriptions
        .clone()
}

#[tauri::command]
pub async fn subscription_add(
    state: State<'_, Profiles>,
    settings: State<'_, SettingsStore>,
    url: String,
) -> Result<Vec<EntryView>, String> {
    let url = url.trim().to_string();
    let device = settings.device();
    let fetched = fetch(&url, device.as_ref()).await?;
    let items = prepare(&fetched.body)?;

    let mut store = state.store.lock().expect("profiles poisoned");
    let limit = fetched.limit;
    let used = fetched.used;
    let expire = fetched.expire;
    let notice = fetched.notice.clone();
    let title = fetched.title.unwrap_or_else(|| title_for(&url));
    let subscription = store.add_subscription(&url, title);
    store.set_subscription_usage(&subscription.id, limit, used, expire);
    store.set_subscription_notice(&subscription.id, notice);
    insert(&mut store, items, &subscription.id);
    state.persist(&store)?;
    Ok(views(&store.entries))
}

#[tauri::command]
pub async fn subscription_refresh(
    state: State<'_, Profiles>,
    settings: State<'_, SettingsStore>,
    id: String,
) -> Result<Vec<EntryView>, String> {
    let url = {
        let store = state.store.lock().expect("profiles poisoned");
        let subscription = store
            .find_subscription(&id)
            .ok_or_else(|| format!("unknown subscription {id}"))?;
        subscription.url.clone()
    };

    let device = settings.device();
    let fetched = fetch(&url, device.as_ref()).await?;
    let items = prepare(&fetched.body)?;

    let mut store = state.store.lock().expect("profiles poisoned");
    let pinned: Vec<String> = store
        .entries
        .iter()
        .filter(|entry| entry.subscription.as_deref() == Some(id.as_str()) && entry.pinned)
        .map(|entry| entry.id.clone())
        .collect();

    store.set_subscription_usage(&id, fetched.limit, fetched.used, fetched.expire);
    store.set_subscription_notice(&id, fetched.notice.clone());
    if let Some(title) = fetched.title {
        store.set_subscription_title(&id, title);
    }
    store.clear_subscription_entries(&id);
    insert(&mut store, items, &id);
    for id in pinned {
        store.set_entry_pinned(&id, true);
    }
    state.persist(&store)?;
    Ok(views(&store.entries))
}

#[tauri::command]
pub fn subscription_remove(
    state: State<'_, Profiles>,
    id: String,
) -> Result<Vec<EntryView>, String> {
    let mut store = state.store.lock().expect("profiles poisoned");
    store.remove_subscription(&id);
    state.persist(&store)?;
    Ok(views(&store.entries))
}

/// Connect using a stored profile or a ready-made subscription config.
#[tauri::command(async)]
pub fn connect_entry(
    app: AppHandle,
    profiles: State<'_, Profiles>,
    settings: State<'_, SettingsStore>,
    proxy: State<'_, SystemProxy>,
    xray: State<'_, crate::xray::XrayManager>,
    id: String,
) -> Result<Status, String> {
    // A tile session owns its own core and bridge; the window takes over.
    #[cfg(target_os = "android")]
    crate::headless::stop();

    let entry = {
        let store = profiles.store.lock().expect("profiles poisoned");
        store
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
            .ok_or_else(|| format!("unknown profile {id}"))?
    };

    let snapshot = settings.snapshot();
    let config = config_for(&entry, &snapshot)?;

    // Put the previous desktop proxy back before replacing the session: a failed start must not leave apps pointed at dead ports.
    if let Err(error) = proxy.disable() {
        let _ = app.emit(LOG_EVENT, format!("system proxy: {error}"));
    }

    // Android has no root helper: the core runs as the app user and serves the local proxy ports.
    #[cfg(desktop)]
    let started = match snapshot.tunnel_mode {
        TunnelMode::Tun => xray.start_tun(&app, &config),
        TunnelMode::Proxy => xray.start_config(&app, &config),
    };
    #[cfg(mobile)]
    let started = {
        let _ = snapshot.tunnel_mode;
        let started = xray.start_config(&app, &rumurule_core::config::proxy_config(&config));
        if let Ok(ref status) = started {
            // The core is up: let Android capture traffic into the interface and hand the fd to the userspace bridge, and report a refused consent or a bridge that dies, or the tunnel is simply gone.
            let opened = crate::vpn::start(&app).and_then(|fd| {
                crate::bridge::start(app.clone(), fd, crate::bridge::MTU)
                    .inspect_err(|_| crate::vpn::stop(&app))
            });
            if let Err(error) = opened {
                let _ = app.emit(LOG_EVENT, format!("vpn: {error}"));
            }
            let _ = status;
        }
        started
    };
    let status = match started {
        Ok(status) => status,
        Err(error) => {
            if let Err(rollback) = proxy.disable() {
                let _ = app.emit(LOG_EVENT, format!("system proxy: {rollback}"));
            }
            return Err(error);
        }
    };

    apply_proxy(&app, &settings, &proxy, &status);
    emit_progress(&app, 1.0, "connected");
    Ok(status)
}

fn title_for(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|parsed| {
            parsed
                .path_segments()
                .and_then(|mut segments| segments.next_back().map(str::to_string))
                .filter(|segment| !segment.is_empty())
        })
        .or_else(|| url::Url::parse(url).ok().and_then(|p| p.host_str().map(str::to_string)))
        .unwrap_or_else(|| "subscription".into())
}
