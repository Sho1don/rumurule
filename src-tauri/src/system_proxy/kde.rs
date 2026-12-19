//! KDE proxy settings stored in `kioslaverc`.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use rumurule_core::{proxy, Endpoints};

/// KDE apps read this file from the user's config directory.
pub const FILE_NAME: &str = "kioslaverc";
const GROUP: &str = "Proxy Settings";

pub fn available() -> bool {
    Command::new("kwriteconfig6")
        .arg("--help")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Copy the current file aside. Returns whether there was anything to keep.
pub fn snapshot(path: &Path, backup: &Path) -> Result<bool, String> {
    if !path.exists() {
        return Ok(false);
    }
    fs::copy(path, backup)
        .map_err(|e| format!("cannot back up {}: {e}", path.display()))?;
    Ok(true)
}

/// Write every proxy key and ask KDE to reload the configuration.
pub fn apply(endpoints: Endpoints) -> Result<(), String> {
    for (key, value) in proxy::kde_settings(endpoints) {
        let mut command = Command::new("kwriteconfig6");
        command.args([
            "--file",
            FILE_NAME,
            "--group",
            GROUP,
            "--key",
            key,
            "--notify",
        ]);
        if key == "ReversedException" {
            command.args(["--type", "bool"]);
        }
        let output = command
            .arg(&value)
            .output()
            .map_err(|e| format!("cannot run kwriteconfig6: {e}"))?;
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!("kwriteconfig6 failed for {key}: {error}"));
        }
    }
    Ok(())
}

/// Put the file back exactly as it was, or remove it when it did not exist.
pub fn restore(path: &Path, backup: &Path, existed: bool) -> Result<(), String> {
    if existed {
        fs::copy(backup, path)
            .map_err(|e| format!("cannot restore {}: {e}", path.display()))?;
        notify_restored(path);
        return Ok(());
    }

    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("cannot remove {}: {e}", path.display())),
    }
}

/// Keys in the proxy group of a restored `kioslaverc`, so each one can be rewritten with `--notify`.
fn restored_keys(raw: &str) -> Vec<(String, String)> {
    let mut keys = Vec::new();
    let mut in_group = false;
    for line in raw.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_group = &line[1..line.len() - 1] == GROUP;
            continue;
        }
        if !in_group {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim();
        if !key.is_empty() && !value.is_empty() {
            keys.push((key.to_string(), value.to_string()));
        }
    }
    keys
}

/// A plain copy restores the file but does not tell running KDE apps; rewrite each restored key with `--notify` so they reload the proxy.
fn notify_restored(path: &Path) {
    let Ok(raw) = fs::read_to_string(path) else {
        return;
    };
    for (key, value) in restored_keys(&raw) {
        let mut command = Command::new("kwriteconfig6");
        command.args(["--file", FILE_NAME, "--group", GROUP, "--key", &key]);
        if key == "ReversedException" {
            command.args(["--type", "bool"]);
        }
        command.arg("--notify").arg(value);
        let _ = command.status();
    }
}

/// Default location inside a config directory.
pub fn config_path(config_dir: &Path) -> PathBuf {
    config_dir.join(FILE_NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_keys_reads_only_the_proxy_group() {
        let raw = "# comment\n[Other]\nProxyType=1\n[Proxy Settings]\nProxyType=0\nhttpProxy=http://127.0.0.1 10809\nNoProxyFor=localhost,10.0.0.0/8\n";
        let keys = restored_keys(raw);
        assert_eq!(keys.len(), 3);
        assert_eq!(keys[0], ("ProxyType".into(), "0".into()));
        assert_eq!(keys[1].0, "httpProxy");
        assert_eq!(keys[1].1, "http://127.0.0.1 10809");
        assert_eq!(keys[2].1, "localhost,10.0.0.0/8");
    }
}
