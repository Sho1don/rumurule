use std::{collections::HashMap, env, time::Duration};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use crate::model::SubscriptionNotice;

/// `RUMURULE_SUB_UA` picks the user agent: some panels only answer known clients.
pub const DEFAULT_USER_AGENT: &str = "Happ/1.0";

/// Device identity sent to panels that bind a subscription to one device.
#[derive(Debug, Clone)]
pub struct Device {
    pub hwid: String,
    pub os: String,
    pub model: String,
    pub app_version: String,
}

impl Device {
    fn headers(&self) -> Result<HeaderMap, String> {
        let mut headers = HeaderMap::new();
        let mut insert = |name: &'static str, value: &str| -> Result<(), String> {
            let value = HeaderValue::from_str(value).map_err(|e| e.to_string())?;
            headers.insert(HeaderName::from_static(name), value);
            Ok(())
        };

        insert("x-hwid", &self.hwid)?;
        insert("x-device-os", &self.os)?;
        insert("x-device-model", &self.model)?;
        insert("x-device-name", &self.model)?;
        insert("x-ver-os", "1.0")?;
        insert("x-ver-app", &self.app_version)?;
        Ok(headers)
    }
}

/// Body plus the human readable name the panel advertises for it.
#[derive(Debug, Clone)]
pub struct Fetched {
    pub body: String,
    pub title: Option<String>,
    /// Traffic allowance from `subscription-userinfo`; 0 means unlimited.
    pub limit: Option<u64>,
    /// Traffic used so far from the same header, when reported.
    pub used: Option<u64>,
    /// Subscription expiry as a Unix timestamp, when reported.
    pub expire: Option<u64>,
    /// Provider text and call-to-action shown above the server list.
    pub notice: SubscriptionNotice,
}

/// Fetch over HTTP(S); with `device` set, HWID headers let the panel bind the subscription to this device.
pub async fn fetch(url: &str, device: Option<&Device>) -> Result<Fetched, String> {
    let user_agent = env::var("RUMURULE_SUB_UA").unwrap_or_else(|_| DEFAULT_USER_AGENT.to_string());

    let mut builder = reqwest::Client::builder()
        .user_agent(user_agent)
        .timeout(Duration::from_secs(20));

    if let Some(device) = device {
        builder = builder.default_headers(device.headers()?);
    }

    let client = builder.build().map_err(|e| e.to_string())?;

    let response = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("subscription returned HTTP {}", response.status()));
    }

    // Panels name their subscription in `profile-title`, often base64 encoded.
    let headers = response.headers().clone();
    let body = response.text().await.map_err(|e| e.to_string())?;
    // Panels that cannot set headers put the same keys in leading `#` lines, which keeps the values next to the configs.
    let comments = comment_headers(&body);
    let pick = |name: &str| {
        header_text(&headers, name).or_else(|| comments.get(name).cloned())
    };

    let title = pick("profile-title").and_then(|raw| decode_title(&raw));
    let raw_info = pick("subscription-userinfo").unwrap_or_default();
    let info = parse_userinfo(&raw_info);
    let notice = SubscriptionNotice {
        text: pick("sub-info-text").and_then(|raw| decode_text(&raw)),
        color: pick("sub-info-color"),
        button_text: pick("sub-info-button-text").and_then(|raw| decode_text(&raw)),
        button_link: pick("sub-info-button-link"),
        announce: pick("announce").and_then(|raw| decode_text(&raw)),
    };

    Ok(Fetched {
        body,
        title,
        limit: info.as_ref().map(|info| info.total),
        used: info.as_ref().and_then(|info| info.used),
        expire: info.and_then(|info| info.expire),
        notice,
    })
}

/// Header value as UTF-8: a button label may carry an emoji, and `to_str` rejects that even though the bytes are valid.
fn header_text(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(name)
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
}

/// Leading `#key: value` lines that some panels put before the configs.
fn comment_headers(body: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in body.lines() {
        let Some(rest) = line.trim_start().strip_prefix('#') else {
            break;
        };
        if let Some((key, value)) = rest.split_once(':') {
            map.insert(key.trim().to_lowercase(), value.trim().to_string());
        }
    }
    map
}

struct UserInfo {
    /// 0 is a real answer (no limit); the header being missing is not.
    total: u64,
    used: Option<u64>,
    expire: Option<u64>,
}

fn parse_userinfo(raw: &str) -> Option<UserInfo> {
    let mut total = None;
    let mut upload = None;
    let mut download = None;
    let mut expire = None;
    for part in raw.split(';') {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "total" => total = value.parse().ok(),
            "upload" => upload = value.parse::<u64>().ok(),
            "download" => download = value.parse::<u64>().ok(),
            "expire" => expire = value.parse::<u64>().ok(),
            _ => {}
        }
    }
    let used = match (upload, download) {
        (Some(upload), Some(download)) => Some(upload.saturating_add(download)),
        (Some(one), None) | (None, Some(one)) => Some(one),
        (None, None) => None,
    };
    total.map(|total| UserInfo {
        total,
        used,
        expire,
    })
}

fn decode_text(raw: &str) -> Option<String> {
    let text = raw.trim();
    let decoded = match text.strip_prefix("base64:") {
        Some(encoded) => {
            let bytes = STANDARD.decode(encoded.trim()).ok()?;
            String::from_utf8(bytes).ok()?
        }
        None => text.to_string(),
    };
    let decoded = decoded.trim().to_string();
    (!decoded.is_empty()).then_some(decoded)
}

fn decode_title(raw: &str) -> Option<String> {
    let text = raw.trim();
    let decoded = match text.strip_prefix("base64:") {
        Some(encoded) => {
            let bytes = STANDARD.decode(encoded.trim()).ok()?;
            String::from_utf8(bytes).ok()?
        }
        None => text.to_string(),
    };

    let decoded = decoded.trim().to_string();
    (!decoded.is_empty()).then_some(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_headers_cover_the_panel_contract() {
        let device = Device {
            hwid: "11111111-2222-3333-4444-555555555555".into(),
            os: "Linux".into(),
            model: "RumuRule".into(),
            app_version: "0.1.0".into(),
        };
        let headers = device.headers().unwrap();
        assert_eq!(headers["x-hwid"], device.hwid);
        assert_eq!(headers["x-device-os"], "Linux");
        assert_eq!(headers["x-ver-app"], "0.1.0");
    }

    #[test]
    fn userinfo_reports_the_allowance_and_usage() {
        let raw = "upload=0; download=1048576; total=107374182400; expire=1767225600";
        let info = parse_userinfo(raw).unwrap();
        assert_eq!(info.total, 107374182400);
        assert_eq!(info.used, Some(1048576));
        assert_eq!(info.expire, Some(1767225600));

        assert_eq!(parse_userinfo("total=0").map(|info| info.total), Some(0));
        assert!(parse_userinfo("upload=1; download=2").is_none());
        assert!(parse_userinfo("total=not-a-number").is_none());
    }

    #[test]
    fn header_text_keeps_utf8_values() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "sub-info-button-text",
            HeaderValue::from_bytes("💳 Пополнить".as_bytes()).unwrap(),
        );
        assert_eq!(
            header_text(&headers, "sub-info-button-text").as_deref(),
            Some("💳 Пополнить")
        );
    }

    #[test]
    fn notice_text_accepts_base64_and_plain_text() {
        assert_eq!(
            decode_text("base64:0JHQsNC70LDQvdGB0LA=").as_deref(),
            Some("Баланса")
        );
        assert_eq!(decode_text(" Пополнить ").as_deref(), Some("Пополнить"));
        assert_eq!(decode_text("   "), None);
    }

    #[test]
    fn title_accepts_base64_and_plain_text() {
        assert_eq!(decode_title("base64:RXhhbXBsZSBWUE4=").as_deref(), Some("Example VPN"));
        assert_eq!(decode_title(" Example VPN ").as_deref(), Some("Example VPN"));
        assert_eq!(decode_title("   "), None);
    }
}
