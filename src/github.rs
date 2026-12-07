use crate::models::{ModEntry, ModReleaseOption, ReleaseNote};
use crate::net::shared_client;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GhRelease {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<GhReleaseAsset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CachedRepoReleases {
    #[serde(default)]
    etag: Option<String>,
    #[serde(default)]
    releases: Vec<GhRelease>,
}

fn is_valid_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg != "."
        && seg != ".."
        && seg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Normalizes `"owner/repo"` or `"https://github.com/owner/repo(...)"` into a validated `"owner/repo"` slug.
pub fn normalize_github_repo(input: &str) -> Option<String> {
    let mut s = input.trim();
    if s.is_empty() {
        return None;
    }
    for prefix in [
        "https://github.com/",
        "http://github.com/",
        "https://www.github.com/",
        "http://www.github.com/",
        "github.com/",
    ] {
        if let Some(rest) = s
            .get(..prefix.len())
            .filter(|h| h.eq_ignore_ascii_case(prefix))
            .map(|_| &s[prefix.len()..])
        {
            s = rest;
            break;
        }
    }
    let s = s.split(['?', '#']).next().unwrap_or(s).trim_matches('/');
    let mut parts = s.split('/');
    let owner = parts.next()?.trim();
    let mut repo = parts.next()?.trim();
    if let Some(stripped) = repo.strip_suffix(".git") {
        repo = stripped;
    }
    // Reject arbitrary non-GitHub URLs (e.g. `https://evil.com/a/b`)
    if owner.contains(':') || repo.contains(':') {
        return None;
    }
    if !is_valid_segment(owner) || !is_valid_segment(repo) {
        return None;
    }
    Some(format!("{owner}/{repo}"))
}

pub fn repo_web_url(repo: &str) -> Option<String> {
    let slug = normalize_github_repo(repo)?;
    Some(format!("https://github.com/{slug}"))
}

pub fn repo_releases_url(repo: &str) -> Option<String> {
    let slug = normalize_github_repo(repo)?;
    Some(format!("https://github.com/{slug}/releases"))
}

fn clean_version_tag(tag: &str) -> String {
    let trimmed = tag.trim();
    let stripped = trimmed.trim_start_matches(['v', 'V']);
    if stripped.is_empty() {
        trimmed.to_string()
    } else {
        stripped.to_string()
    }
}

fn extract_sha256_digest(digest: Option<&str>) -> Option<String> {
    let raw = digest?.trim();
    let hex_part = raw
        .strip_prefix("sha256:")
        .or_else(|| raw.strip_prefix("SHA256:"))
        .unwrap_or(raw)
        .trim();
    if hex_part.len() == 64 && hex_part.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex_part.to_ascii_lowercase())
    } else {
        None
    }
}

/// Selects the best `.dll` or `.zip` asset from a GitHub release.
pub fn select_release_asset<'a>(
    assets: &'a [GhReleaseAsset],
    filter: Option<&str>,
) -> Option<&'a GhReleaseAsset> {
    let candidates: Vec<&GhReleaseAsset> = assets
        .iter()
        .filter(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with(".dll") || lower.ends_with(".zip")
        })
        .collect();

    if candidates.is_empty() {
        return None;
    }

    if let Some(f) = filter.map(str::trim).filter(|s| !s.is_empty()) {
        let f_lower = f.to_ascii_lowercase();
        if let Some(exact) = candidates
            .iter()
            .find(|a| a.name.to_ascii_lowercase() == f_lower)
        {
            return Some(exact);
        }
        if let Some(sub) = candidates
            .iter()
            .find(|a| a.name.to_ascii_lowercase().contains(&f_lower))
        {
            return Some(sub);
        }
    }

    candidates
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".dll"))
        .or_else(|| {
            candidates
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".zip"))
        })
        .copied()
}

/// Applies fetched GitHub releases to an official `ModEntry` (version, download URL, SHA-256, and changelog).
pub fn apply_releases_to_mod(m: &mut ModEntry, releases: &[GhRelease]) {
    let published: Vec<&GhRelease> = releases.iter().filter(|r| !r.draft).collect();
    if published.is_empty() {
        return;
    }

    let latest = published
        .iter()
        .find(|r| !r.prerelease && select_release_asset(&r.assets, m.github_asset_filter.as_deref()).is_some())
        .or_else(|| {
            published
                .iter()
                .find(|r| select_release_asset(&r.assets, m.github_asset_filter.as_deref()).is_some())
        })
        .or_else(|| published.iter().find(|r| !r.prerelease))
        .unwrap_or(&published[0]);

    let new_version = clean_version_tag(&latest.tag_name);
    if !new_version.is_empty() {
        m.version = new_version;
    }

    if let Some(date) = latest
        .published_at
        .as_deref()
        .and_then(|s| s.get(..10))
    {
        m.updated_at = date.to_string();
    }

    if let Some(asset) = select_release_asset(&latest.assets, m.github_asset_filter.as_deref()) {
        let url_changed = m.download_url != asset.browser_download_url;
        m.download_url = asset.browser_download_url.clone();
        if let Some(digest) = extract_sha256_digest(asset.digest.as_deref()) {
            m.sha256 = Some(digest);
        } else if url_changed {
            // Avoid failing integrity checks with a stale hash from an older catalog version.
            m.sha256 = None;
        }
    }

    // Populate selectable historical releases (newest first) for version rollback.
    let mut available_releases: Vec<ModReleaseOption> = Vec::new();
    for rel in published.iter().take(12) {
        let ver = clean_version_tag(&rel.tag_name);
        if ver.is_empty() || available_releases.iter().any(|r| r.version == ver) {
            continue;
        }
        if let Some(asset) = select_release_asset(&rel.assets, m.github_asset_filter.as_deref()) {
            available_releases.push(ModReleaseOption {
                version: ver,
                date: rel
                    .published_at
                    .as_deref()
                    .and_then(|s| s.get(..10))
                    .unwrap_or("")
                    .to_string(),
                download_url: asset.browser_download_url.clone(),
                sha256: extract_sha256_digest(asset.digest.as_deref()),
                prerelease: rel.prerelease,
            });
        }
    }
    if !available_releases.is_empty() {
        m.available_releases = available_releases;
    }

    let mut merged: Vec<ReleaseNote> = Vec::new();
    for rel in published.iter().take(10) {
        let ver = clean_version_tag(&rel.tag_name);
        if ver.is_empty() {
            continue;
        }
        let date = rel
            .published_at
            .as_deref()
            .and_then(|s| s.get(..10))
            .unwrap_or("")
            .to_string();
        let body = rel.body.as_deref().unwrap_or("").trim();
        let notes = if !body.is_empty() {
            body.to_string()
        } else if let Some(title) = rel.name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            title.to_string()
        } else {
            String::new()
        };
        if !merged.iter().any(|n| n.version == ver) {
            merged.push(ReleaseNote {
                version: ver,
                date,
                notes,
            });
        }
    }

    for existing in m.changelog.clone() {
        if !merged.iter().any(|n| n.version == existing.version) {
            merged.push(existing);
        }
    }
    if !merged.is_empty() {
        m.changelog = merged;
    }
}

fn fetch_repo_releases(slug: &str, cached: Option<&CachedRepoReleases>) -> Option<CachedRepoReleases> {
    let url = format!("https://api.github.com/repos/{slug}/releases?per_page=10");
    let mut req = shared_client()
        .get(&url)
        .timeout(Duration::from_secs(10))
        .header("Accept", "application/vnd.github+json");

    if let Some(etag) = cached.and_then(|c| c.etag.as_deref()) {
        req = req.header("If-None-Match", etag);
    }

    let resp = match req.send() {
        Ok(r) => r,
        Err(_) => return cached.cloned(),
    };

    if resp.status().as_u16() == 304 {
        return cached.cloned();
    }

    if !resp.status().is_success() {
        return cached.cloned();
    }

    let new_etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    match resp.json::<Vec<GhRelease>>() {
        Ok(releases) => Some(CachedRepoReleases {
            etag: new_etag,
            releases,
        }),
        Err(_) => cached.cloned(),
    }
}

fn load_github_cache(cache_path: &Path) -> HashMap<String, CachedRepoReleases> {
    if cache_path.exists() {
        std::fs::read_to_string(cache_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        HashMap::new()
    }
}

fn save_github_cache(cache_path: &Path, cache: &HashMap<String, CachedRepoReleases>) {
    if let Ok(json) = serde_json::to_string_pretty(cache) {
        let tmp = cache_path.with_extension("json.tmp");
        if std::fs::write(&tmp, &json).is_ok() && std::fs::rename(&tmp, cache_path).is_err() {
            let _ = std::fs::write(cache_path, &json);
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// Syncs mods linked to a `github_repo` with their latest GitHub Releases in parallel,
/// using ETag conditional caching to avoid GitHub's unauthenticated rate limit.
pub fn sync_github_mods(mods: &mut [ModEntry], cache_path: &Path) {
    let mut unique_repos: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for m in mods.iter() {
        if let Some(slug) = m.github_repo.as_deref().and_then(normalize_github_repo) {
            if seen.insert(slug.clone()) {
                unique_repos.push(slug);
            }
        }
    }

    if unique_repos.is_empty() {
        return;
    }

    let mut cache = load_github_cache(cache_path);
    let results: Vec<(String, Option<CachedRepoReleases>)> = std::thread::scope(|s| {
        let handles: Vec<_> = unique_repos
            .iter()
            .map(|slug| {
                let cached = cache.get(slug).cloned();
                let slug_owned = slug.clone();
                s.spawn(move || {
                    let fetched = fetch_repo_releases(&slug_owned, cached.as_ref());
                    (slug_owned, fetched)
                })
            })
            .collect();

        handles
            .into_iter()
            .filter_map(|h| h.join().ok())
            .collect()
    });

    for (slug, maybe_entry) in results {
        if let Some(entry) = maybe_entry {
            cache.insert(slug, entry);
        }
    }

    save_github_cache(cache_path, &cache);

    for m in mods.iter_mut() {
        if let Some(slug) = m.github_repo.as_deref().and_then(normalize_github_repo) {
            m.github_repo = Some(slug.clone());
            if let Some(entry) = cache.get(&slug) {
                apply_releases_to_mod(m, &entry.releases);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::InstallTarget;

    #[test]
    fn normalizes_github_repo_inputs() {
        assert_eq!(
            normalize_github_repo("omarxi/Solanin").as_deref(),
            Some("omarxi/Solanin")
        );
        assert_eq!(
            normalize_github_repo("https://github.com/omarxi/Solanin.git").as_deref(),
            Some("omarxi/Solanin")
        );
        assert_eq!(
            normalize_github_repo("https://github.com/omarxi/Solanin/releases/latest").as_deref(),
            Some("omarxi/Solanin")
        );
        assert_eq!(normalize_github_repo("https://evil.com/a/b"), None);
        assert_eq!(normalize_github_repo("../etc/passwd"), None);
        assert_eq!(normalize_github_repo("only-one-part"), None);
    }

    #[test]
    fn selects_best_release_asset() {
        let assets = vec![
            GhReleaseAsset {
                name: "SHA256SUMS.txt".to_string(),
                browser_download_url: "https://example.com/SHA256SUMS.txt".to_string(),
                digest: None,
            },
            GhReleaseAsset {
                name: "ModPack.zip".to_string(),
                browser_download_url: "https://example.com/ModPack.zip".to_string(),
                digest: None,
            },
            GhReleaseAsset {
                name: "MyPlugin.dll".to_string(),
                browser_download_url: "https://example.com/MyPlugin.dll".to_string(),
                digest: None,
            },
        ];

        assert_eq!(select_release_asset(&assets, None).unwrap().name, "MyPlugin.dll");
        assert_eq!(
            select_release_asset(&assets, Some(".zip")).unwrap().name,
            "ModPack.zip"
        );
    }

    #[test]
    fn applies_releases_and_merges_changelog() {
        let mut m = ModEntry {
            id: "test-mod".to_string(),
            name: "Test Mod".to_string(),
            version: "1.0.0".to_string(),
            author: "Author".to_string(),
            summary: String::new(),
            description: String::new(),
            instructions: String::new(),
            download_url: "https://old.example/old.dll".to_string(),
            icon_url: None,
            previews: Vec::new(),
            image_url: None,
            video_url: None,
            sha256: Some("oldstalehash".to_string()),
            install_target: InstallTarget::BepInExPlugins,
            tags: Vec::new(),
            updated_at: "2026-01-01".to_string(),
            changelog: vec![ReleaseNote {
                version: "1.0.0".to_string(),
                date: "2026-01-01".to_string(),
                notes: "Initial release".to_string(),
            }],
            user_submitted: false,
            virustotal_url: None,
            github_repo: Some("author/test-mod".to_string()),
            github_asset_filter: None,
            downloads: 0,
            available_releases: Vec::new(),
        };

        let digest_hex = "a".repeat(64);
        let releases = vec![
            GhRelease {
                tag_name: "v1.2.0".to_string(),
                name: Some("Release 1.2.0".to_string()),
                body: Some("- Fixed crash\n- Added feature".to_string()),
                draft: false,
                prerelease: false,
                published_at: Some("2026-12-01T12:00:00Z".to_string()),
                assets: vec![GhReleaseAsset {
                    name: "TestMod.dll".to_string(),
                    browser_download_url: "https://github.com/author/test-mod/releases/download/v1.2.0/TestMod.dll".to_string(),
                    digest: Some(format!("sha256:{digest_hex}")),
                }],
            },
            GhRelease {
                tag_name: "v1.0.0".to_string(),
                name: None,
                body: Some("Initial release from GH".to_string()),
                draft: false,
                prerelease: false,
                published_at: Some("2026-01-01T00:00:00Z".to_string()),
                assets: vec![],
            },
        ];

        apply_releases_to_mod(&mut m, &releases);

        assert_eq!(m.version, "1.2.0");
        assert_eq!(m.updated_at, "2026-12-01");
        assert_eq!(
            m.download_url,
            "https://github.com/author/test-mod/releases/download/v1.2.0/TestMod.dll"
        );
        assert_eq!(m.sha256.as_deref(), Some(digest_hex.as_str()));
        assert_eq!(m.changelog.len(), 2);
        assert_eq!(m.changelog[0].version, "1.2.0");
        assert_eq!(m.changelog[1].version, "1.0.0");
    }
}
