use crate::models::{AppState, InstallTarget, InstalledMod, LauncherConfig, ModCatalog, ModEntry};
use crate::net::download_bytes_with_progress;
use crate::paths::{resolve_target_dir, LauncherPaths};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::Cursor;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use walkdir::WalkDir;
use zip::ZipArchive;

/// Maximum mod archive/DLL download size (256 MB).
const MAX_MOD_DOWNLOAD_BYTES: usize = 256 * 1024 * 1024;
/// Maximum BepInEx archive download size (64 MB).
const MAX_BEPINEX_DOWNLOAD_BYTES: usize = 64 * 1024 * 1024;

fn sanitize_id(id: &str) -> String {
    let cleaned: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned.chars().all(|c| c == '_') {
        "plugin".to_string()
    } else {
        cleaned
    }
}

fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), String> {
    let expected = expected_hex.trim().to_lowercase();
    if expected.is_empty() {
        return Ok(());
    }
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch: expected {expected}, got {actual}"
        ));
    }
    Ok(())
}

fn is_safe_relative_path(path: &Path) -> bool {
    !path.is_absolute()
        && path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn extract_zip(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let reader = Cursor::new(bytes);
    let mut archive = ZipArchive::new(reader).map_err(|e| format!("Invalid zip archive: {e}"))?;

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry: {e}"))?;
        let Some(rel_path) = file.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        if !is_safe_relative_path(&rel_path) {
            continue;
        }

        let out_path = dest.join(&rel_path);
        if file.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create directory: {e}"))?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create parent directory: {e}"))?;
            }
            let mut out_file = std::fs::File::create(&out_path)
                .map_err(|e| format!("Failed to create extracted file: {e}"))?;
            std::io::copy(&mut file, &mut out_file)
                .map_err(|e| format!("Failed to write extracted file: {e}"))?;
        }
    }

    Ok(())
}

fn filename_from_url(url: &str, fallback_id: &str) -> String {
    let without_query = url.split('?').next().unwrap_or(url);
    let raw = without_query
        .rsplit(&['/', '\\'][..])
        .next()
        .filter(|s| !s.is_empty())
        .map(|s| s.replace("%20", " "))
        .unwrap_or_else(|| format!("{fallback_id}.bin"));

    // Strip any unsafe path characters so a weird URL can never escape staging_dir.
    let safe = Path::new(&raw)
        .file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty() && *s != "." && *s != "..")
        .map(str::to_string);

    safe.unwrap_or_else(|| format!("{fallback_id}.bin"))
}

#[allow(dead_code)]
pub fn install_mod(
    entry: &ModEntry,
    paths: &LauncherPaths,
    config: &LauncherConfig,
    existing: Option<&InstalledMod>,
) -> Result<InstalledMod, String> {
    install_mod_with_progress(entry, paths, config, existing, |_, _, _| {})
}

pub fn install_mod_with_progress<F>(
    entry: &ModEntry,
    paths: &LauncherPaths,
    config: &LauncherConfig,
    existing: Option<&InstalledMod>,
    on_progress: F,
) -> Result<InstalledMod, String>
where
    F: FnMut(u64, Option<u64>, f64),
{
    // Fail fast if the game folder is not configured before downloading anything.
    let _target_dir = resolve_target_dir(&entry.install_target, config)?;

    // 1. Download & verify integrity BEFORE touching any currently installed files.
    let bytes = download_bytes_with_progress(
        &entry.download_url,
        MAX_MOD_DOWNLOAD_BYTES,
        Duration::from_secs(120),
        true,
        on_progress,
    )?;
    if let Some(ref sha) = entry.sha256 {
        verify_sha256(&bytes, sha)?;
    }

    // 2. Extract/stage into a temporary staging folder first so failures leave old files untouched.
    let safe_id = sanitize_id(&entry.id);
    std::fs::create_dir_all(&paths.staging_root)
        .map_err(|e| format!("Failed to create staging root: {e}"))?;

    let tmp_staging = paths.staging_root.join(format!("{safe_id}.staging.tmp"));
    if tmp_staging.exists() {
        let _ = std::fs::remove_dir_all(&tmp_staging);
    }
    std::fs::create_dir_all(&tmp_staging)
        .map_err(|e| format!("Failed to create temporary staging dir: {e}"))?;

    let is_zip = bytes.starts_with(b"PK\x03\x04")
        || entry
            .download_url
            .split('?')
            .next()
            .unwrap_or("")
            .to_lowercase()
            .ends_with(".zip");

    let stage_result = if is_zip {
        extract_zip(&bytes, &tmp_staging)
    } else {
        let fname = filename_from_url(&entry.download_url, &safe_id);
        let dest = tmp_staging.join(fname);
        std::fs::write(&dest, &bytes).map_err(|e| format!("Failed to write staged mod file: {e}"))
    };

    if let Err(err) = stage_result {
        let _ = std::fs::remove_dir_all(&tmp_staging);
        return Err(err);
    }

    // 3. New files are verified & staged. Now safely remove old deployed files if updating.
    let was_enabled = existing.map(|p| p.enabled).unwrap_or(true);
    if let Some(prev) = existing {
        if prev.enabled {
            let mut prev_clone = prev.clone();
            disable_mod(&mut prev_clone)?;
        }
    }

    let staging_dir = paths.staging_root.join(&safe_id);
    if staging_dir.exists() {
        std::fs::remove_dir_all(&staging_dir)
            .map_err(|e| format!("Failed to clean staging dir: {e}"))?;
    }
    std::fs::rename(&tmp_staging, &staging_dir)
        .map_err(|e| format!("Failed to finalize staging dir: {e}"))?;

    // Clean up legacy v1.x staging directory (e.g. `data_dir/mods/<id>`) if it moved.
    if let Some(prev) = existing {
        if prev.staging_dir != staging_dir && prev.staging_dir.exists() {
            let _ = std::fs::remove_dir_all(&prev.staging_dir);
        }
    }

    let mut installed = InstalledMod {
        id: entry.id.clone(),
        name: entry.name.clone(),
        version: entry.version.clone(),
        author: entry.author.clone(),
        description: entry.description.clone(),
        instructions: entry.instructions.clone(),
        install_target: entry.install_target.clone(),
        enabled: false,
        staging_dir,
        deployed_files: Vec::new(),
    };

    if was_enabled {
        enable_mod(&mut installed, config)?;
    }
    Ok(installed)
}

pub fn enable_mod(installed: &mut InstalledMod, config: &LauncherConfig) -> Result<(), String> {
    if installed.enabled {
        return Ok(());
    }

    let target_dir = resolve_target_dir(&installed.install_target, config)?;
    std::fs::create_dir_all(&target_dir).map_err(|e| {
        format!(
            "Failed to create target directory '{}': {e}",
            target_dir.display()
        )
    })?;

    let mut deployed: Vec<PathBuf> = Vec::new();

    for entry in WalkDir::new(&installed.staging_dir).into_iter().flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(&installed.staging_dir)
            .map_err(|e| format!("Path strip error: {e}"))?;
        let dest = target_dir.join(rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create target subdir: {e}"))?;
        }
        std::fs::copy(entry.path(), &dest).map_err(|e| {
            format!(
                "Failed to copy '{}' to '{}': {e}",
                entry.path().display(),
                dest.display()
            )
        })?;
        deployed.push(dest);
    }

    installed.deployed_files = deployed;
    installed.enabled = true;
    Ok(())
}

pub fn disable_mod(installed: &mut InstalledMod) -> Result<(), String> {
    for path in &installed.deployed_files {
        if path.exists() {
            std::fs::remove_file(path)
                .map_err(|e| format!("Failed to remove '{}': {e}", path.display()))?;
        }
    }
    installed.deployed_files.clear();
    installed.enabled = false;
    Ok(())
}

const BEPINEX_LINUX_URL: &str =
    "https://github.com/BepInEx/BepInEx/releases/download/v5.4.23.6/BepInEx_linux_x64_5.4.23.6.zip";
const BEPINEX_MACOS_URL: &str =
    "https://github.com/BepInEx/BepInEx/releases/download/v5.4.23.6/BepInEx_macos_universal_5.4.23.6.zip";
const BEPINEX_WIN_URL: &str =
    "https://github.com/BepInEx/BepInEx/releases/download/v5.4.23.6/BepInEx_win_x64_5.4.23.6.zip";

pub fn is_bepinex_installed(game_dir: &Path) -> bool {
    game_dir
        .join("BepInEx")
        .join("core")
        .join("BepInEx.dll")
        .exists()
}

#[allow(dead_code)]
pub fn install_bepinex(game_dir: &Path) -> Result<(), String> {
    install_bepinex_with_progress(game_dir, |_, _, _| {})
}

pub fn install_bepinex_with_progress<F>(game_dir: &Path, on_progress: F) -> Result<(), String>
where
    F: FnMut(u64, Option<u64>, f64),
{
    if !game_dir.exists() {
        return Err(format!(
            "Game folder does not exist: {}",
            game_dir.display()
        ));
    }

    let is_linux_native = game_dir.join("Ages of Conflict.x86_64").exists();
    let macos_app_name = if cfg!(target_os = "macos") {
        std::fs::read_dir(game_dir).ok().and_then(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .find(|p| p.is_dir() && p.extension().and_then(|s| s.to_str()) == Some("app"))
                .and_then(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_string))
        })
    } else {
        None
    };

    let url = if is_linux_native {
        BEPINEX_LINUX_URL
    } else if macos_app_name.is_some() || cfg!(target_os = "macos") {
        BEPINEX_MACOS_URL
    } else {
        BEPINEX_WIN_URL
    };

    let bytes = download_bytes_with_progress(
        url,
        MAX_BEPINEX_DOWNLOAD_BYTES,
        Duration::from_secs(120),
        false,
        on_progress,
    )?;
    extract_zip(&bytes, game_dir)?;

    let plugins_dir = game_dir.join("BepInEx").join("plugins");
    std::fs::create_dir_all(&plugins_dir)
        .map_err(|e| format!("Failed to create BepInEx/plugins: {e}"))?;

    // Unity 6 (6000.x) destroys BepInEx_Manager on first scene load unless HideManagerGameObject = true.
    let config_dir = game_dir.join("BepInEx").join("config");
    std::fs::create_dir_all(&config_dir)
        .map_err(|e| format!("Failed to create BepInEx/config: {e}"))?;
    let bepinex_cfg = config_dir.join("BepInEx.cfg");
    if bepinex_cfg.exists() {
        if let Ok(content) = std::fs::read_to_string(&bepinex_cfg) {
            let updated = content.replace(
                "HideManagerGameObject = false",
                "HideManagerGameObject = true",
            );
            let _ = std::fs::write(&bepinex_cfg, updated);
        }
    } else {
        let _ = std::fs::write(
            &bepinex_cfg,
            "[Chainloader]\nHideManagerGameObject = true\n",
        );
    }

    let unix_exec = if is_linux_native {
        Some("Ages of Conflict.x86_64".to_string())
    } else {
        macos_app_name
    };
    if let Some(exec_name) = unix_exec {
        let run_sh = game_dir.join("run_bepinex.sh");
        if run_sh.exists() {
            if let Ok(content) = std::fs::read_to_string(&run_sh) {
                let updated = content.replace(
                    "executable_name=\"\"",
                    &format!("executable_name=\"{exec_name}\""),
                );
                let _ = std::fs::write(&run_sh, updated);
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Ok(meta) = std::fs::metadata(&run_sh) {
                    let mut perms = meta.permissions();
                    perms.set_mode(0o755);
                    let _ = std::fs::set_permissions(&run_sh, perms);
                }
            }
        }
    }

    Ok(())
}

/// Toggles `enabled = true/false` in `doorstop_config.ini` (used by Windows/Proton Vanilla launch).
pub fn set_doorstop_enabled(game_dir: &Path, enabled: bool) -> Result<(), String> {
    let cfg_path = game_dir.join("doorstop_config.ini");
    if !cfg_path.exists() {
        return Ok(());
    }
    let content = std::fs::read_to_string(&cfg_path)
        .map_err(|e| format!("Failed to read doorstop_config.ini: {e}"))?;
    let target_val = if enabled { "true" } else { "false" };
    let mut updated_lines = Vec::new();
    let mut replaced = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if !replaced && trimmed.to_ascii_lowercase().starts_with("enabled") && trimmed.contains('=')
        {
            updated_lines.push(format!("enabled = {target_val}"));
            replaced = true;
        } else {
            updated_lines.push(line.to_string());
        }
    }
    if replaced {
        let mut out = updated_lines.join("\n");
        out.push('\n');
        std::fs::write(&cfg_path, out)
            .map_err(|e| format!("Failed to update doorstop_config.ini: {e}"))?;
    }
    Ok(())
}

/// Switches the active profile and enables/disables installed mods to match that profile.
pub fn apply_profile(state: &mut AppState, profile_name: &str) -> Result<String, String> {
    state.ensure_profiles_initialized();
    let target_enabled: HashSet<String> = state
        .profiles
        .iter()
        .find(|p| p.name == profile_name)
        .ok_or_else(|| format!("Profile '{profile_name}' not found"))?
        .enabled_ids
        .iter()
        .cloned()
        .collect();

    let cfg = state.config.clone();
    let mut enabled_cnt = 0usize;
    let mut disabled_cnt = 0usize;

    for (id, inst) in state.installed.iter_mut() {
        let should_enable = target_enabled.contains(id);
        if should_enable && !inst.enabled {
            enable_mod(inst, &cfg)?;
            enabled_cnt += 1;
        } else if !should_enable && inst.enabled {
            disable_mod(inst)?;
            disabled_cnt += 1;
        }
    }

    state.active_profile = profile_name.to_string();
    Ok(format!(
        "Switched to profile '{profile_name}' ({enabled_cnt} enabled, {disabled_cnt} disabled)"
    ))
}

pub fn uninstall_mod(installed: &mut InstalledMod) -> Result<(), String> {
    disable_mod(installed)?;
    if installed.staging_dir.exists() {
        std::fs::remove_dir_all(&installed.staging_dir)
            .map_err(|e| format!("Failed to delete staged mod files: {e}"))?;
    }
    Ok(())
}

/// Scans `BepInEx/plugins` for existing `.dll` files not yet tracked by Solanin,
/// matching them to catalog entries by filename when possible.
pub fn import_untracked_plugins(
    paths: &LauncherPaths,
    state: &mut AppState,
    catalog: &ModCatalog,
) -> usize {
    let Some(ref game_dir) = state.config.game_dir else {
        return 0;
    };
    let plugins_dir = game_dir.join("BepInEx").join("plugins");
    if !plugins_dir.exists() {
        return 0;
    }

    let tracked: HashSet<PathBuf> = state
        .installed
        .values()
        .flat_map(|m| m.deployed_files.iter().cloned())
        .collect();

    let Ok(entries) = std::fs::read_dir(&plugins_dir) else {
        return 0;
    };

    let mut imported = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_dll = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("dll"))
            .unwrap_or(false);
        if !is_dll || tracked.contains(&path) {
            continue;
        }

        let Some(fname) = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("plugin")
            .to_string();

        // Try matching by filename against catalog entries (handling URL-encoded %20)
        let matched = catalog.mods.iter().find(|m| {
            let cat_fname = filename_from_url(&m.download_url, &m.id);
            !state.installed.contains_key(&m.id) && cat_fname.eq_ignore_ascii_case(&fname)
        });

        let (id, name, version, author, description, instructions, install_target) =
            if let Some(m) = matched {
                (
                    m.id.clone(),
                    m.name.clone(),
                    m.version.clone(),
                    m.author.clone(),
                    m.description.clone(),
                    m.instructions.clone(),
                    m.install_target.clone(),
                )
            } else {
                let local_id = format!("local-{}", sanitize_id(&stem).to_lowercase());
                if state.installed.contains_key(&local_id) {
                    continue;
                }
                (
                    local_id,
                    stem,
                    "local".to_string(),
                    "Local".to_string(),
                    String::new(),
                    String::new(),
                    InstallTarget::BepInExPlugins,
                )
            };

        let staging_dir = paths.staging_root.join(sanitize_id(&id));
        if std::fs::create_dir_all(&staging_dir).is_err() {
            continue;
        }
        let staged_file = staging_dir.join(&fname);
        if std::fs::copy(&path, &staged_file).is_err() {
            continue;
        }

        state.installed.insert(
            id.clone(),
            InstalledMod {
                id,
                name,
                version,
                author,
                description,
                instructions,
                install_target,
                enabled: true,
                staging_dir,
                deployed_files: vec![path],
            },
        );
        imported += 1;
    }

    imported
}

fn normalize_match_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Finds a catalog entry matching an unlinked (e.g. `local-*`) installed mod,
/// preferring official (`!user_submitted`) entries so users can switch to its updates.
pub fn find_catalog_match<'a>(
    inst: &InstalledMod,
    catalog: &'a ModCatalog,
) -> Option<&'a ModEntry> {
    if catalog.mods.iter().any(|m| m.id == inst.id) {
        return None;
    }

    let mut local_files: Vec<String> = inst
        .deployed_files
        .iter()
        .filter_map(|p| p.file_name().and_then(|s| s.to_str()).map(str::to_string))
        .collect();
    if local_files.is_empty() {
        if let Ok(entries) = std::fs::read_dir(&inst.staging_dir) {
            for e in entries.flatten() {
                if let Some(name) = e.file_name().to_str() {
                    local_files.push(name.to_string());
                }
            }
        }
    }

    let inst_name_norm = normalize_match_key(&inst.name);
    let matches_entry = |m: &ModEntry| -> bool {
        let cat_fname = filename_from_url(&m.download_url, &m.id);
        if local_files.iter().any(|f| f.eq_ignore_ascii_case(&cat_fname)) {
            return true;
        }
        let cat_name_norm = normalize_match_key(&m.name);
        let cat_id_norm = normalize_match_key(&m.id);
        if !inst_name_norm.is_empty()
            && (inst_name_norm == cat_name_norm || inst_name_norm == cat_id_norm)
        {
            return true;
        }
        local_files.iter().any(|f| {
            let stem = Path::new(f)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let stem_norm = normalize_match_key(stem);
            !stem_norm.is_empty() && (stem_norm == cat_name_norm || stem_norm == cat_id_norm)
        })
    };

    catalog
        .mods
        .iter()
        .find(|m| !m.user_submitted && matches_entry(m))
        .or_else(|| catalog.mods.iter().find(|m| matches_entry(m)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn sha256_verification_works() {
        let data = b"hello solanin";
        let mut hasher = Sha256::new();
        hasher.update(data);
        let expected = hex::encode(hasher.finalize());

        assert!(verify_sha256(data, &expected).is_ok());
        assert!(verify_sha256(data, &expected.to_uppercase()).is_ok());
        assert!(verify_sha256(data, "").is_ok());
        assert!(verify_sha256(data, "deadbeef").is_err());
    }

    #[test]
    fn rejects_unsafe_relative_paths() {
        assert!(is_safe_relative_path(Path::new("plugin.dll")));
        assert!(is_safe_relative_path(Path::new("sub/plugin.dll")));
        assert!(!is_safe_relative_path(Path::new("../evil.dll")));
        assert!(!is_safe_relative_path(Path::new("/etc/passwd")));
    }

    #[test]
    fn filename_from_url_decodes_spaces_and_strips_query() {
        assert_eq!(
            filename_from_url(
                "https://example.com/mods/Provinces%20Of%20Conflict.dll?v=1",
                "poc"
            ),
            "Provinces Of Conflict.dll"
        );
        assert_eq!(filename_from_url("https://example.com/", "fallback"), "fallback.bin");
    }

    #[test]
    fn failed_update_preserves_existing_installed_mod() {
        let tmp = std::env::temp_dir().join(format!("solanin_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let game_dir = tmp.join("game");
        let data_dir = tmp.join("data");
        let src_dir = tmp.join("src");
        std::fs::create_dir_all(&game_dir).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::create_dir_all(&src_dir).unwrap();

        let v1_file = src_dir.join("MyMod.dll");
        std::fs::write(&v1_file, b"v1-binary-data").unwrap();
        let v2_file = src_dir.join("MyMod_v2.dll");
        std::fs::write(&v2_file, b"v2-binary-data").unwrap();

        let paths = LauncherPaths {
            state_file: data_dir.join("state.json"),
            catalog_cache_file: data_dir.join("catalog_cache.json"),
            github_cache_file: data_dir.join("github_cache.json"),
            staging_root: data_dir.join("plugins"),
            data_dir: data_dir.clone(),
        };
        let cfg = LauncherConfig {
            catalog_url: String::new(),
            game_dir: Some(game_dir.clone()),
            ..LauncherConfig::default()
        };

        let entry_v1 = ModEntry {
            id: "my-mod".to_string(),
            name: "My Mod".to_string(),
            version: "1.0.0".to_string(),
            author: "Tester".to_string(),
            summary: String::new(),
            description: String::new(),
            instructions: String::new(),
            download_url: format!("file://{}", v1_file.display()),
            icon_url: None,
            previews: Vec::new(),
            image_url: None,
            video_url: None,
            sha256: None,
            install_target: InstallTarget::BepInExPlugins,
            tags: Vec::new(),
            updated_at: String::new(),
            changelog: Vec::new(),
            user_submitted: false,
            virustotal_url: None,
            github_repo: None,
            github_asset_filter: None,
            downloads: 0,
            available_releases: Vec::new(),
        };

        let installed_v1 = install_mod(&entry_v1, &paths, &cfg, None).unwrap();
        assert!(installed_v1.enabled);
        assert_eq!(installed_v1.deployed_files.len(), 1);
        assert!(installed_v1.deployed_files[0].exists());

        // Attempt an update with a bad SHA-256 checksum; existing v1 must stay intact!
        let mut entry_v2_bad = entry_v1.clone();
        entry_v2_bad.version = "2.0.0".to_string();
        entry_v2_bad.download_url = format!("file://{}", v2_file.display());
        entry_v2_bad.sha256 = Some("00000000000000000000000000000000".to_string());

        let err = install_mod(&entry_v2_bad, &paths, &cfg, Some(&installed_v1));
        assert!(err.is_err());
        assert!(
            installed_v1.deployed_files[0].exists(),
            "existing deployed file must NOT be deleted when update fails"
        );
        assert_eq!(
            std::fs::read(&installed_v1.deployed_files[0]).unwrap(),
            b"v1-binary-data"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn extract_zip_ignores_zip_slip_entries() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("../escaped.dll", opts).unwrap();
            zw.write_all(b"evil").unwrap();
            zw.start_file("safe.dll", opts).unwrap();
            zw.write_all(b"good").unwrap();
            zw.finish().unwrap();
        }
        let tmp = std::env::temp_dir().join(format!("solanin_zip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let dest = tmp.join("extract");
        std::fs::create_dir_all(&dest).unwrap();

        extract_zip(buf.get_ref(), &dest).unwrap();
        assert!(dest.join("safe.dll").exists());
        assert!(!tmp.join("escaped.dll").exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
