use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub platform: String,
    pub model: String,
    pub system: String,
    pub kernel: String,
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    let version = app.package_info().version.to_string();

    #[cfg(target_os = "android")]
    {
        let device = crate::vpn::device(&app).unwrap_or_default();
        AppInfo {
            version,
            platform: "android".into(),
            // The code alone: a wrong marketing name is worse than what the system reports.
            model: device.model.trim().to_string(),
            system: device.release,
            kernel: String::new(),
        }
    }

    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        AppInfo {
            version,
            platform: std::env::consts::OS.into(),
            model: String::new(),
            system: String::new(),
            kernel: kernel_version(),
        }
    }
}

#[cfg(target_os = "linux")]
fn kernel_version() -> String {
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|line| line.trim().to_string())
        .unwrap_or_default()
}

#[cfg(not(target_os = "linux"))]
fn kernel_version() -> String {
    String::new()
}
