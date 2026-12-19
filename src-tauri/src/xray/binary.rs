//! Locating the Xray binary and the generated configuration file.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

#[cfg(target_os = "android")]
pub use android::prepare;

/// Where a packaged install keeps the core, next to the helper.
const SYSTEM_XRAY: &str = "/usr/lib/rumurule/xray";

/// Whether the helper may run this binary as root: root-owned file and ancestors, not writable by group or others.
fn trusted_root_binary(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;

    let Ok(canonical) = path.canonicalize() else {
        return false;
    };
    let Ok(metadata) = std::fs::symlink_metadata(&canonical) else {
        return false;
    };
    if !metadata.is_file()
        || metadata.uid() != 0
        || metadata.mode() & 0o022 != 0
        || metadata.mode() & 0o111 == 0
    {
        return false;
    }
    canonical.ancestors().skip(1).all(|ancestor| {
        std::fs::symlink_metadata(ancestor).is_ok_and(|meta| {
            meta.is_dir() && meta.uid() == 0 && meta.mode() & 0o022 == 0
        })
    })
}

/// TUN runs the core as root through the helper, so it may only use a root-owned binary: `RUMURULE_XRAY`, the packaged core, or a root-owned `xray` on `PATH`.
pub(super) fn find_tun_binary(_app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("RUMURULE_XRAY") {
        let path = PathBuf::from(path);
        if trusted_root_binary(&path) {
            return Ok(path.canonicalize().unwrap_or(path));
        }
        return Err(format!(
            "TUN needs a root-owned Xray binary; RUMURULE_XRAY points to an untrusted file: {}",
            path.display()
        ));
    }
    let packaged = Path::new(SYSTEM_XRAY);
    if packaged.is_file() {
        if trusted_root_binary(packaged) {
            return Ok(packaged.to_path_buf());
        }
        return Err(format!(
            "{} is not a root-owned, non-writable file",
            packaged.display()
        ));
    }
    if let Some(path) = find_on_path("xray") {
        if trusted_root_binary(&path) {
            return Ok(path);
        }
        return Err("TUN needs a root-owned Xray binary; the xray on PATH is untrusted".into());
    }
    Err("TUN needs a root-owned Xray binary: install the package, put xray at /usr/lib/rumurule/xray, or point RUMURULE_XRAY to a root-owned core".into())
}

/// Resolution order for proxy mode: `RUMURULE_XRAY`, the copy `fetch-xray.sh` installed, the package copy, then `xray` from `PATH`.
pub(super) fn find_binary(app: &AppHandle) -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("RUMURULE_XRAY") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Ok(path);
        }
        return Err(format!(
            "RUMURULE_XRAY points to a missing file: {}",
            path.display()
        ));
    }

    if let Ok(dir) = app.path().app_data_dir() {
        let bundled = dir.join("bin").join("xray");
        if bundled.is_file() {
            return Ok(bundled);
        }
    }

    if Path::new(SYSTEM_XRAY).is_file() {
        return Ok(PathBuf::from(SYSTEM_XRAY));
    }

    find_on_path("xray").ok_or_else(|| {
        "xray binary not found: install the package, set RUMURULE_XRAY or run scripts/fetch-xray.sh"
            .into()
    })
}

/// Android packs the core as `libxray.so` because only the native library directory may be executed; the geo data rides along as two more libraries and is copied to a plain directory.
#[cfg(target_os = "android")]
mod android {
    use std::{fs, path::{Path, PathBuf}};

    use tauri::Manager;

    /// The directory Android unpacked the native libraries into.
    pub fn native_lib_dir() -> Option<PathBuf> {
        let maps = fs::read_to_string("/proc/self/maps").ok()?;
        for line in maps.lines() {
            let Some(path) = line.split_whitespace().last() else {
                continue;
            };
            if !path.ends_with(".so") {
                continue;
            }
            let Some(dir) = PathBuf::from(path).parent().map(Path::to_path_buf) else {
                continue;
            };
            if dir.join("libxray.so").is_file() {
                return Some(dir);
            }
        }
        None
    }

    /// Copy the geo data out of the package once and export the two paths the core reads.
    pub fn prepare(app: &tauri::AppHandle) {
        let Some(lib) = native_lib_dir() else {
            eprintln!("[android] native library directory not found");
            return;
        };
        let binary = lib.join("libxray.so");

        let assets = app
            .path()
            .app_local_data_dir()
            .map(|dir| dir.join("xray"))
            .ok();
        if let Some(assets) = &assets {
            if fs::create_dir_all(assets).is_ok() {
                for (source, target) in [
                    ("libgeosite.so", "geosite.dat"),
                    ("libgeoip.so", "geoip.dat"),
                ] {
                    let target = assets.join(target);
                    if target.is_file() {
                        continue;
                    }
                    if let Err(error) = fs::copy(lib.join(source), &target) {
                        eprintln!("[android] {source}: {error}");
                    }
                }
            }
        }

        // SAFETY: called once at startup, before any thread reads the environment.
        unsafe {
            if binary.is_file() {
                std::env::set_var("RUMURULE_XRAY", &binary);
            }
            if let Some(assets) = assets.as_ref().filter(|dir| dir.join("geosite.dat").is_file()) {
                std::env::set_var("XRAY_LOCATION_ASSET", assets);
            }
        }
    }
}

/// Point the core at its geo data when it sits next to the binary: Xray defaults to its own directory, and a distro build keeps the files elsewhere.
pub(crate) fn apply_asset_dir(command: &mut std::process::Command, binary: &Path) {
    let Some(dir) = binary.parent() else {
        return;
    };
    if dir.join("geosite.dat").is_file() || dir.join("geoip.dat").is_file() {
        command.env("XRAY_LOCATION_ASSET", dir);
    }
}

fn find_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .and_then(|candidate| candidate.canonicalize().ok())
}

pub(super) fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("cannot resolve config dir: {e}"))?;
    Ok(dir.join("xray.json"))
}

/// Ask the binary for its release, e.g. `26.11.9`.
pub(super) fn version(binary: &Path) -> Result<String, String> {
    let output = std::process::Command::new(binary)
        .arg("version")
        .output()
        .map_err(|e| format!("cannot run {}: {e}", binary.display()))?;
    if !output.status.success() {
        return Err(format!("{} version exited with {}", binary.display(), output.status));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_version(&stdout).ok_or_else(|| "unexpected version output".to_string())
}

/// `Xray 26.11.9 (Xray, Penetrates Everything.) …` → `26.11.9`.
fn parse_version(output: &str) -> Option<String> {
    output
        .lines()
        .next()?
        .split_whitespace()
        .nth(1)
        .filter(|token| token.chars().next().is_some_and(|c| c.is_ascii_digit()))
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::parse_version;

    #[test]
    fn reads_the_release_from_version_output() {
        let output = "Xray 26.11.9 (Xray, Penetrates Everything.) 676eaf6 (go1.27.3 linux/amd64)\n";
        assert_eq!(parse_version(output).as_deref(), Some("26.11.9"));
        assert_eq!(parse_version("garbage"), None);
    }
}
