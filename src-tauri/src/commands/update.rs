//! The latest published release, so the app can offer an update instead of waiting for a store.

use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
    pub apk_url: Option<String>,
}

/// Each platform has its own repository and its own release list.
fn releases_url() -> &'static str {
    if cfg!(target_os = "android") {
        "https://api.github.com/repos/Sho1don/rumurule-mobile/releases"
    } else {
        "https://api.github.com/repos/Sho1don/rumurule/releases"
    }
}

#[tauri::command]
pub async fn update_check(app: tauri::AppHandle) -> Option<UpdateInfo> {
    let current = app.package_info().version.to_string();
    let releases: serde_json::Value = reqwest::Client::builder()
        .user_agent("RumuRule")
        .timeout(std::time::Duration::from_secs(6))
        .build()
        .ok()?
        .get(releases_url())
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;

    let release = pick_release(&releases)?;
    let version = release.get("tag_name")?.as_str()?.trim_start_matches('v');
    if !is_newer(version, &current) {
        return None;
    }

    let apk_url = if cfg!(target_os = "android") {
        release
            .get("assets")
            .and_then(|assets| assets.as_array())
            .and_then(|assets| {
                assets.iter().find_map(|asset| {
                    let name = asset.get("name")?.as_str()?;
                    if !name.ends_with(".apk") {
                        return None;
                    }
                    Some(asset.get("browser_download_url")?.as_str()?.to_string())
                })
            })
    } else {
        // Linux packages differ per distribution: the release page is the safe target.
        None
    };

    Some(UpdateInfo {
        version: version.to_string(),
        url: release.get("html_url")?.as_str()?.to_string(),
        apk_url,
    })
}

/// Newest first; drafts are the only ones to skip, because a pre-release still
/// tells a stable build that something newer exists.
fn pick_release(releases: &serde_json::Value) -> Option<&serde_json::Value> {
    releases
        .as_array()?
        .iter()
        .find(|release| release.get("draft").and_then(|draft| draft.as_bool()) != Some(true))
}

/// Numeric parts only: `v1.2.3-beta.1` compares as 1.2.3.
fn parts(text: &str) -> Vec<u64> {
    text.trim_start_matches('v')
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .take(3)
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn is_newer(latest: &str, current: &str) -> bool {
    let latest = parts(latest);
    let current = parts(current);
    for i in 0..3 {
        let new = latest.get(i).copied().unwrap_or(0);
        let old = current.get(i).copied().unwrap_or(0);
        if new != old {
            return new > old;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{is_newer, pick_release};

    #[test]
    fn newer_patch_wins() {
        assert!(is_newer("v1.0.1", "1.0.0"));
    }

    #[test]
    fn minor_beats_patch() {
        assert!(is_newer("1.1", "1.0.9"));
    }

    #[test]
    fn same_version_is_not_newer() {
        assert!(!is_newer("v1.0", "1.0.0"));
    }

    #[test]
    fn older_is_not_newer() {
        assert!(!is_newer("0.9.4", "1.0.0"));
    }

    #[test]
    fn a_bigger_patch_does_not_beat_a_bigger_minor() {
        assert!(!is_newer("1.0.9", "1.1.0"));
    }

    #[test]
    fn suffix_is_ignored() {
        assert!(!is_newer("1.0.0-beta.1", "1.0.0"));
    }

    #[test]
    fn drafts_are_skipped() {
        let releases = serde_json::json!([
            { "tag_name": "v2.0.0", "draft": true },
            { "tag_name": "v1.5.0", "draft": false }
        ]);
        assert_eq!(pick_release(&releases).unwrap()["tag_name"], "v1.5.0");
    }

    #[test]
    fn empty_list_has_no_release() {
        assert!(pick_release(&serde_json::json!([])).is_none());
    }
}
