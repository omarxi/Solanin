use crate::net::{
    download_bytes_limited, download_bytes_with_progress, open_external_url, shared_client,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::Duration;

const RELEASES_LATEST_API: &str = "https://api.github.com/repos/omarxi/Solanin/releases/latest";
#[allow(dead_code)]
const MAX_UPDATER_DOWNLOAD_BYTES: usize = 128 * 1024 * 1024;
const MAX_CHECKSUMS_BYTES: usize = 256 * 1024;

pub fn supports_in_place_update() -> bool {
    #[cfg(target_os = "windows")]
    {
        true
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var("APPIMAGE")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

#[derive(Debug, Clone)]
pub struct AppUpdateInfo {
    pub version: String,
    pub body: String,
    pub html_url: String,
    #[allow(dead_code)]
    pub appimage_url: Option<String>,
    #[allow(dead_code)]
    pub appimage_name: Option<String>,
    #[allow(dead_code)]
    pub exe_url: Option<String>,
    #[allow(dead_code)]
    pub exe_name: Option<String>,
    #[allow(dead_code)]
    pub setup_url: Option<String>,
    #[allow(dead_code)]
    pub setup_name: Option<String>,
    #[allow(dead_code)]
    pub checksums_url: Option<String>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub fn parse_semver(v: &str) -> (u64, u64, u64) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.').map(|p| {
        p.chars()
            .take_while(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0)
    });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn find_checksum_for_asset(checksums_text: &str, asset_name: &str) -> Option<String> {
    let target = asset_name.trim().to_ascii_lowercase();
    for line in checksums_text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(file_part) = parts.next() else {
            continue;
        };
        let fname = file_part
            .trim_start_matches('*')
            .rsplit(&['/', '\\'][..])
            .next()
            .unwrap_or(file_part)
            .to_ascii_lowercase();
        if fname == target && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

#[allow(dead_code)]
fn verify_update_checksum(
    bytes: &[u8],
    asset_name: Option<&str>,
    checksums_url: Option<&str>,
) -> Result<(), String> {
    let (Some(name), Some(url)) = (asset_name, checksums_url) else {
        return Ok(());
    };
    let checksum_bytes =
        download_bytes_limited(url, MAX_CHECKSUMS_BYTES, Duration::from_secs(15), false)?;
    let text = String::from_utf8(checksum_bytes)
        .map_err(|_| "Invalid UTF-8 in release SHA256SUMS.txt".to_string())?;
    let Some(expected) = find_checksum_for_asset(&text, name) else {
        return Ok(());
    };
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    if actual != expected {
        return Err(format!(
            "Update checksum mismatch for {name}: expected {expected}, got {actual}"
        ));
    }
    Ok(())
}

pub fn check_for_update() -> Result<Option<AppUpdateInfo>, String> {
    let resp = shared_client()
        .get(RELEASES_LATEST_API)
        .timeout(Duration::from_secs(10))
        .send()
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let rel: GhRelease = resp.json().map_err(|e| e.to_string())?;
    let current = parse_semver(env!("CARGO_PKG_VERSION"));
    let latest = parse_semver(&rel.tag_name);

    if latest <= current {
        return Ok(None);
    }

    let mut appimage_url = None;
    let mut appimage_name = None;
    let mut exe_url = None;
    let mut exe_name = None;
    let mut setup_url = None;
    let mut setup_name = None;
    let mut checksums_url = None;

    for a in rel.assets {
        let lower = a.name.to_lowercase();
        if lower.ends_with(".appimage") {
            appimage_name = Some(a.name);
            appimage_url = Some(a.browser_download_url);
        } else if lower == "solanin-setup.exe" {
            setup_name = Some(a.name);
            setup_url = Some(a.browser_download_url);
        } else if lower == "solanin.exe" || lower == "solanin-portable.exe" {
            exe_name = Some(a.name);
            exe_url = Some(a.browser_download_url);
        } else if lower == "sha256sums.txt" {
            checksums_url = Some(a.browser_download_url);
        }
    }

    Ok(Some(AppUpdateInfo {
        version: rel.tag_name,
        body: rel.body,
        html_url: rel.html_url,
        appimage_url,
        appimage_name,
        exe_url,
        exe_name,
        setup_url,
        setup_name,
        checksums_url,
    }))
}

#[allow(dead_code)]
fn save_post_update_notes(data_dir: &std::path::Path, version: &str, body: &str) {
    let path = data_dir.join("just_updated.json");
    let payload = serde_json::json!({
        "version": version,
        "body": body,
    });
    let _ = std::fs::write(path, payload.to_string());
}

/// Reads and deletes `just_updated.json` only if the running version matches the saved update version.
pub fn take_post_update_notes(data_dir: &std::path::Path) -> Option<(String, String)> {
    let path = data_dir.join("just_updated.json");
    let content = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let val: serde_json::Value = serde_json::from_str(&content).ok()?;
    let version = val.get("version")?.as_str()?.to_string();
    if parse_semver(&version) != parse_semver(env!("CARGO_PKG_VERSION")) {
        return None;
    }
    let body = val
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Some((version, body))
}

pub fn apply_update_and_restart<F>(
    info: &AppUpdateInfo,
    data_dir: &std::path::Path,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(u64, Option<u64>, f64),
{
    #[cfg(target_os = "linux")]
    {
        if let Ok(appimage) = std::env::var("APPIMAGE") {
            let Some(ref url) = info.appimage_url else {
                let _ = open_external_url(&info.html_url);
                return Ok(());
            };
            let target = std::path::PathBuf::from(&appimage);
            let tmp = target.with_extension("AppImage.new");
            let bytes = download_bytes_with_progress(
                url,
                MAX_UPDATER_DOWNLOAD_BYTES,
                Duration::from_secs(180),
                false,
                &mut on_progress,
            )?;
            verify_update_checksum(
                &bytes,
                info.appimage_name.as_deref(),
                info.checksums_url.as_deref(),
            )?;

            std::fs::write(&tmp, bytes).map_err(|e| format!("Failed to write update: {e}"))?;

            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = std::fs::metadata(&tmp) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = std::fs::set_permissions(&tmp, perms);
            }

            std::fs::rename(&tmp, &target)
                .map_err(|e| format!("Failed to replace AppImage: {e}"))?;
            save_post_update_notes(data_dir, &info.version, &info.body);
            std::process::Command::new(&target)
                .spawn()
                .map_err(|e| format!("Failed to restart Solanin: {e}"))?;
            std::process::exit(0);
        } else {
            let _ = open_external_url(&info.html_url);
            Ok(())
        }
    }

    #[cfg(target_os = "windows")]
    {
        let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_dir = current_exe
            .parent()
            .ok_or_else(|| "Invalid executable path".to_string())?;
        let is_installed = exe_dir.join("unins000.exe").exists();

        if is_installed {
            if let Some(ref setup_url) = info.setup_url {
                let safe_ver: String = info
                    .version
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
                    .collect();
                let setup_path =
                    std::env::temp_dir().join(format!("solanin-setup-{safe_ver}.exe"));
                let bytes = download_bytes_with_progress(
                    setup_url,
                    MAX_UPDATER_DOWNLOAD_BYTES,
                    Duration::from_secs(180),
                    false,
                    &mut on_progress,
                )?;
                verify_update_checksum(
                    &bytes,
                    info.setup_name.as_deref(),
                    info.checksums_url.as_deref(),
                )?;
                std::fs::write(&setup_path, bytes)
                    .map_err(|e| format!("Failed to save installer: {e}"))?;
                save_post_update_notes(data_dir, &info.version, &info.body);
                std::process::Command::new(&setup_path)
                    .arg("/SILENT")
                    .arg("/relaunch=1")
                    .spawn()
                    .map_err(|e| format!("Failed to launch installer: {e}"))?;
                std::process::exit(0);
            }
        }

        if let Some(ref exe_url) = info.exe_url {
            let old_exe = current_exe.with_extension("exe.old");
            let _ = std::fs::remove_file(&old_exe);
            let bytes = download_bytes_with_progress(
                exe_url,
                MAX_UPDATER_DOWNLOAD_BYTES,
                Duration::from_secs(180),
                false,
                &mut on_progress,
            )?;
            verify_update_checksum(
                &bytes,
                info.exe_name.as_deref(),
                info.checksums_url.as_deref(),
            )?;
            std::fs::rename(&current_exe, &old_exe)
                .map_err(|e| format!("Failed to stage update: {e}"))?;
            if let Err(e) = std::fs::write(&current_exe, bytes) {
                let _ = std::fs::rename(&old_exe, &current_exe);
                return Err(format!("Failed to write update: {e}"));
            }
            save_post_update_notes(data_dir, &info.version, &info.body);
            std::process::Command::new(&current_exe)
                .spawn()
                .map_err(|e| format!("Failed to restart Solanin: {e}"))?;
            std::process::exit(0);
        }

        let _ = open_external_url(&info.html_url);
        Ok(())
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = (data_dir, on_progress);
        let _ = open_external_url(&info.html_url);
        Ok(())
    }
}

pub fn cleanup_old_exe() {
    #[cfg(target_os = "windows")]
    if let Ok(current_exe) = std::env::current_exe() {
        let old_exe = current_exe.with_extension("exe.old");
        if old_exe.exists() {
            let _ = std::fs::remove_file(old_exe);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_semver_tags() {
        assert_eq!(parse_semver("v2.0.0"), (2, 0, 0));
        assert_eq!(parse_semver("1.2.3-beta"), (1, 2, 3));
        assert_eq!(parse_semver("V10.4"), (10, 4, 0));
        assert!(parse_semver("v2.0.0") > parse_semver("1.2.0"));
    }

    #[test]
    fn parses_sha256sums_file() {
        let h1 = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        let h2 = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        let text = format!("{h1}  dist/solanin-x86_64.AppImage\n{h2} *solanin-setup.exe\n");
        assert_eq!(
            find_checksum_for_asset(&text, "solanin-x86_64.AppImage").as_deref(),
            Some(h1)
        );
        assert_eq!(
            find_checksum_for_asset(&text, "solanin-setup.exe").as_deref(),
            Some(h2)
        );
        assert_eq!(find_checksum_for_asset(&text, "missing.exe"), None);
    }
}
