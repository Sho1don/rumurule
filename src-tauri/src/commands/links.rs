/// Hand `url` to the system handler; only the schemes a subscription needs.
#[tauri::command]
pub fn open_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    let parsed = url::Url::parse(&url).map_err(|_| "invalid link".to_string())?;
    if !matches!(parsed.scheme(), "http" | "https" | "tg") {
        return Err("unsupported link".into());
    }
    #[cfg(target_os = "android")]
    {
        crate::vpn::open(&app, &url)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

/// Match the Android system bar icons to the app's chosen light or dark theme.
#[tauri::command]
pub fn system_bars(app: tauri::AppHandle, dark: bool) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        crate::vpn::bars(&app, dark)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, dark);
        Ok(())
    }
}
