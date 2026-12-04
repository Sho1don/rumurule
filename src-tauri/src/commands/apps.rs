//! Installed launchable apps for the Android per-app filter.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppEntry {
    /// Android package name, which is what the VPN filter takes.
    pub package: String,
    /// Name shown to the user.
    pub label: String,
    /// Base64 PNG of the launcher icon; empty when the icon cannot be drawn.
    #[serde(default)]
    pub icon: String,
}

#[cfg(target_os = "android")]
#[tauri::command]
pub fn apps_list(app: tauri::AppHandle) -> Result<Vec<AppEntry>, String> {
    crate::vpn::apps(&app)
}

#[cfg(not(target_os = "android"))]
#[tauri::command]
pub fn apps_list() -> Result<Vec<AppEntry>, String> {
    Ok(Vec::new())
}
