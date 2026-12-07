use crate::github::sync_github_mods;
use crate::models::{AppState, InstallTarget, ModCatalog, ModEntry, ReleaseNote};
use crate::net::shared_client;
use crate::paths::{detect_game_dir, LauncherPaths};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

#[derive(Deserialize)]
struct OfficialModOverride {
    mod_id: String,
    version: String,
    download_url: String,
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    changelog: Vec<ReleaseNote>,
    #[serde(default)]
    virustotal_url: Option<String>,
}

#[derive(Deserialize)]
struct ModStatRow {
    mod_id: String,
    #[serde(default)]
    downloads: u64,
}

#[derive(Deserialize)]
struct CommunityModRow {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    instructions: String,
    download_url: String,
    #[serde(default)]
    icon_url: Option<String>,
    #[serde(default)]
    previews: Vec<String>,
    #[serde(default)]
    sha256: Option<String>,
    #[serde(default)]
    virustotal_url: Option<String>,
    #[serde(default)]
    changelog: Vec<ReleaseNote>,
    #[serde(default)]
    is_official: bool,
    #[serde(default)]
    github_repo: Option<String>,
    #[serde(default)]
    github_asset_filter: Option<String>,
}

/// Atomically writes `contents` to `path` via a sibling `.tmp` file so crashes never leave a half-written JSON file.
fn atomic_write(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory '{}': {e}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, contents)
        .map_err(|e| format!("Failed to write temporary file '{}': {e}", tmp.display()))?;
    // On Windows, `rename` fails if the destination exists; fall back to direct write if rename fails.
    if std::fs::rename(&tmp, path).is_err() {
        std::fs::write(path, contents)
            .map_err(|e| format!("Failed to write '{}': {e}", path.display()))?;
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(())
}

pub fn load_state(paths: &LauncherPaths) -> AppState {
    let mut state: AppState = if paths.state_file.exists() {
        std::fs::read_to_string(&paths.state_file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        AppState::default()
    };

    if state.config.game_dir.is_none() {
        state.config.game_dir = detect_game_dir();
    }
    state.ensure_profiles_initialized();

    state
}

pub fn save_state(paths: &LauncherPaths, state: &AppState) -> Result<(), String> {
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Failed to serialize state: {e}"))?;
    atomic_write(&paths.state_file, &json)
}

pub fn load_cached_catalog(paths: &LauncherPaths) -> Option<ModCatalog> {
    if paths.catalog_cache_file.exists() {
        std::fs::read_to_string(&paths.catalog_cache_file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    } else {
        None
    }
}

pub fn fetch_catalog(url: &str, paths: &LauncherPaths) -> Result<ModCatalog, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("Catalog URL is empty".to_string());
    }

    let body = if let Some(local_path) = trimmed.strip_prefix("file://") {
        std::fs::read_to_string(Path::new(local_path))
            .map_err(|e| format!("Failed to read local catalog file: {e}"))?
    } else if Path::new(trimmed).exists() {
        std::fs::read_to_string(Path::new(trimmed))
            .map_err(|e| format!("Failed to read local catalog file: {e}"))?
    } else {
        // Append a cache-busting timestamp so GitHub Raw / CDN proxies never serve a stale catalog after publishing.
        let unix_ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let sep = if trimmed.contains('?') { '&' } else { '?' };
        let fetch_url = format!("{trimmed}{sep}t={unix_ts}");

        let resp = shared_client()
            .get(&fetch_url)
            .header("Cache-Control", "no-cache")
            .timeout(Duration::from_secs(15))
            .send()
            .map_err(|e| format!("Failed to fetch catalog: {e}"))?;

        if !resp.status().is_success() {
            return Err(format!("Catalog server returned HTTP {}", resp.status()));
        }

        resp.text()
            .map_err(|e| format!("Failed to read catalog response: {e}"))?
    };

    let mut catalog: ModCatalog =
        serde_json::from_str(&body).map_err(|e| format!("Invalid catalog JSON: {e}"))?;

    // Merge optional official overrides & community mods from Supabase if configured.
    if let (Some(sb_url), Some(sb_key)) = (&catalog.supabase_url, &catalog.supabase_anon_key) {
        let sb_url = sb_url.trim().trim_end_matches('/');
        let sb_key = sb_key.trim();
        if !sb_url.is_empty() && !sb_key.is_empty() {
            let client = shared_client();

            let ov_endpoint = format!("{sb_url}/rest/v1/official_mod_overrides?select=*");
            if let Ok(ov_resp) = client
                .get(&ov_endpoint)
                .timeout(Duration::from_secs(10))
                .header("apikey", sb_key)
                .header("Authorization", format!("Bearer {sb_key}"))
                .send()
            {
                if ov_resp.status().is_success() {
                    if let Ok(overrides) = ov_resp.json::<Vec<OfficialModOverride>>() {
                        for ov in overrides {
                            if let Some(m) = catalog.mods.iter_mut().find(|m| m.id == ov.mod_id) {
                                m.version = ov.version;
                                m.download_url = ov.download_url;
                                m.sha256 = ov.sha256;
                                if ov.virustotal_url.is_some() {
                                    m.virustotal_url = ov.virustotal_url;
                                }
                                if !ov.changelog.is_empty() {
                                    let mut merged = ov.changelog;
                                    for existing_note in m.changelog.clone() {
                                        if !merged.iter().any(|n| n.version == existing_note.version)
                                        {
                                            merged.push(existing_note);
                                        }
                                    }
                                    m.changelog = merged;
                                }
                            }
                        }
                    }
                }
            }

            let endpoint =
                format!("{sb_url}/rest/v1/community_mods?select=*&order=created_at.desc");
            if let Ok(resp) = client
                .get(&endpoint)
                .timeout(Duration::from_secs(10))
                .header("apikey", sb_key)
                .header("Authorization", format!("Bearer {sb_key}"))
                .send()
            {
                if resp.status().is_success() {
                    if let Ok(rows) = resp.json::<Vec<CommunityModRow>>() {
                        for r in rows {
                            if !catalog.mods.iter().any(|m| m.id == r.id) {
                                catalog.mods.push(ModEntry {
                                    id: r.id,
                                    name: r.name,
                                    version: r.version,
                                    author: r.author,
                                    summary: r.summary,
                                    description: r.description,
                                    instructions: r.instructions,
                                    download_url: r.download_url,
                                    icon_url: r.icon_url,
                                    previews: r.previews,
                                    image_url: None,
                                    video_url: None,
                                    sha256: r.sha256,
                                    install_target: InstallTarget::BepInExPlugins,
                                    tags: if r.is_official {
                                        Vec::new()
                                    } else {
                                        vec!["community".to_string()]
                                    },
                                    updated_at: String::new(),
                                    changelog: r.changelog,
                                    user_submitted: !r.is_official,
                                    virustotal_url: r.virustotal_url,
                                    github_repo: r.github_repo,
                                    github_asset_filter: r.github_asset_filter,
                                    downloads: 0,
                                    available_releases: Vec::new(),
                                });
                            }
                        }
                    }
                }
            }

            // Fetch optional anonymous download counts (gracefully ignored if table isn't created yet).
            let stats_endpoint = format!("{sb_url}/rest/v1/mod_stats?select=mod_id,downloads");
            if let Ok(stats_resp) = client
                .get(&stats_endpoint)
                .timeout(Duration::from_secs(6))
                .header("apikey", sb_key)
                .header("Authorization", format!("Bearer {sb_key}"))
                .send()
            {
                if stats_resp.status().is_success() {
                    if let Ok(rows) = stats_resp.json::<Vec<ModStatRow>>() {
                        for row in rows {
                            if let Some(m) = catalog.mods.iter_mut().find(|m| m.id == row.mod_id) {
                                m.downloads = row.downloads;
                            }
                        }
                    }
                }
            }
        }
    }

    // Sync mods linked to a GitHub repository with their latest GitHub Releases.
    sync_github_mods(&mut catalog.mods, &paths.github_cache_file);

    // Cache the fully merged catalog locally for offline use (including community mods, overrides & GitHub releases).
    if let Ok(serialized) = serde_json::to_string_pretty(&catalog) {
        let _ = atomic_write(&paths.catalog_cache_file, &serialized);
    }

    Ok(catalog)
}

/// Best-effort anonymous install counter increment via Supabase RPC `increment_mod_download`.
pub fn report_mod_download(catalog: &ModCatalog, mod_id: &str) {
    if mod_id.starts_with("local-") || mod_id.trim().is_empty() {
        return;
    }
    let (Some(sb_url), Some(sb_key)) = (&catalog.supabase_url, &catalog.supabase_anon_key) else {
        return;
    };
    let sb_url = sb_url.trim().trim_end_matches('/').to_string();
    let sb_key = sb_key.trim().to_string();
    if sb_url.is_empty() || sb_key.is_empty() {
        return;
    }
    let id = mod_id.to_string();
    std::thread::spawn(move || {
        let endpoint = format!("{sb_url}/rest/v1/rpc/increment_mod_download");
        let _ = shared_client()
            .post(&endpoint)
            .timeout(Duration::from_secs(6))
            .header("apikey", &sb_key)
            .header("Authorization", format!("Bearer {sb_key}"))
            .json(&serde_json::json!({ "p_mod_id": id }))
            .send();
    });
}
