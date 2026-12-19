//! The latest published release, so the app can offer an update instead of waiting for a store.

use std::cmp::Ordering;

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

/// Newest first; drafts and pre-releases are skipped so only stable releases
/// are offered. A pre-release build still sees the next stable release.
fn pick_release(releases: &serde_json::Value) -> Option<&serde_json::Value> {
    releases.as_array()?.iter().find(|release| {
        release.get("draft").and_then(|draft| draft.as_bool()) != Some(true)
            && release.get("prerelease").and_then(|pre| pre.as_bool()) != Some(true)
            && release
                .get("tag_name")
                .and_then(|tag| tag.as_str())
                .is_none_or(|tag| !is_prerelease(tag))
    })
}

fn is_prerelease(tag: &str) -> bool {
    let without_build = tag.trim_start_matches('v').split('+').next().unwrap_or("");
    without_build.contains('-')
}

#[derive(Debug, PartialEq, Eq)]
struct Version<'a> {
    core: [u64; 3],
    pre: Option<Vec<&'a str>>,
}

fn parse_version(text: &str) -> Version<'_> {
    let text = text.trim().trim_start_matches('v');
    let without_build = text.split('+').next().unwrap_or("");
    let (core, pre) = match without_build.split_once('-') {
        Some((core, pre)) if !pre.is_empty() => (core, Some(pre.split('.').collect())),
        Some((core, _)) => (core, None),
        None => (without_build, None),
    };
    let mut parts = core.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    Version {
        core: [
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        ],
        pre,
    }
}

fn compare_identifier(latest: &str, current: &str) -> Ordering {
    match (latest.parse::<u64>(), current.parse::<u64>()) {
        (Ok(latest), Ok(current)) => latest.cmp(&current),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => latest.cmp(current),
    }
}

fn compare_prerelease(latest: &[&str], current: &[&str]) -> Ordering {
    for (new, old) in latest.iter().zip(current) {
        let ordering = compare_identifier(new, old);
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    latest.len().cmp(&current.len())
}

fn is_newer(latest: &str, current: &str) -> bool {
    let latest = parse_version(latest);
    let current = parse_version(current);
    if latest.core != current.core {
        return latest.core > current.core;
    }
    match (latest.pre.as_deref(), current.pre.as_deref()) {
        (None, None) | (Some(_), None) => false,
        (None, Some(_)) => true,
        (Some(new), Some(old)) => compare_prerelease(new, old) == Ordering::Greater,
    }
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
    fn suffix_is_not_newer_than_the_release() {
        assert!(!is_newer("1.0.0-beta.1", "1.0.0"));
        assert!(is_newer("1.0.0", "1.0.0-beta.1"));
    }

    #[test]
    fn pre_release_updates_to_the_final_release() {
        assert!(is_newer("v1.0.1", "1.0.1-pre"));
        assert!(!is_newer("1.0.1-pre", "1.0.1"));
    }

    #[test]
    fn pre_release_identifiers_follow_semver() {
        assert!(is_newer("1.0.1-pre.2", "1.0.1-pre"));
        assert!(!is_newer("1.0.1-pre", "1.0.1-pre.2"));
        assert!(is_newer("1.0.1-pre.10", "1.0.1-pre.2"));
        assert!(!is_newer("1.0.1-pre.2", "1.0.1-pre.rc"));
        assert!(is_newer("1.0.1-pre.rc", "1.0.1-pre.2"));
        assert!(is_newer("1.0.1-rc", "1.0.1-pre"));
    }

    #[test]
    fn build_metadata_is_ignored() {
        assert!(!is_newer("1.0.1+build.7", "1.0.1"));
    }

    #[test]
    fn drafts_are_skipped() {
        let releases = serde_json::json!([
            { "tag_name": "v2.0.0", "draft": true, "prerelease": false },
            { "tag_name": "v1.5.0", "draft": false, "prerelease": false }
        ]);
        assert_eq!(pick_release(&releases).unwrap()["tag_name"], "v1.5.0");
    }

    #[test]
    fn pre_releases_are_skipped() {
        let releases = serde_json::json!([
            { "tag_name": "v1.0.1-pre", "draft": false, "prerelease": true },
            { "tag_name": "v1.0.0", "draft": false, "prerelease": false }
        ]);
        assert_eq!(pick_release(&releases).unwrap()["tag_name"], "v1.0.0");

        let unflagged = serde_json::json!([
            { "tag_name": "v1.0.1-pre", "draft": false, "prerelease": false },
            { "tag_name": "v1.0.0", "draft": false, "prerelease": false }
        ]);
        assert_eq!(pick_release(&unflagged).unwrap()["tag_name"], "v1.0.0");
    }

    #[test]
    fn empty_list_has_no_release() {
        assert!(pick_release(&serde_json::json!([])).is_none());
    }
}
