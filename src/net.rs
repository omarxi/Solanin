use std::io::Read;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const USER_AGENT: &str = concat!("Solanin/", env!("CARGO_PKG_VERSION"));

static HTTP_CLIENT: OnceLock<reqwest::blocking::Client> = OnceLock::new();

/// Shared HTTP client with connection pooling and consistent User-Agent.
pub fn shared_client() -> &'static reqwest::blocking::Client {
    HTTP_CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .user_agent(USER_AGENT)
            .build()
            .expect("Failed to initialize HTTP client")
    })
}

/// Returns true only for safe external HTTP(S) URLs (blocks `file://`, `javascript:`, control chars, etc.).
pub fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// Opens an external HTTP(S) URL in the user's default browser after validating the scheme.
pub fn open_external_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !is_safe_http_url(trimmed) {
        return Err(format!("Refusing to open non-HTTP(S) URL: {trimmed}"));
    }
    open::that(trimmed).map_err(|e| format!("Could not open URL: {e}"))
}

/// Downloads a remote URL (or local `file://` path when `allow_file` is true) up to `max_bytes`.
pub fn download_bytes_limited(
    url: &str,
    max_bytes: usize,
    timeout: Duration,
    allow_file: bool,
) -> Result<Vec<u8>, String> {
    download_bytes_with_progress(url, max_bytes, timeout, allow_file, |_, _, _| {})
}

/// Streaming download with throttled progress callbacks: `(downloaded_bytes, total_bytes, bytes_per_sec)`.
pub fn download_bytes_with_progress<F>(
    url: &str,
    max_bytes: usize,
    timeout: Duration,
    allow_file: bool,
    mut on_progress: F,
) -> Result<Vec<u8>, String>
where
    F: FnMut(u64, Option<u64>, f64),
{
    let trimmed = url.trim();
    if allow_file {
        if let Some(local) = trimmed.strip_prefix("file://") {
            let meta = std::fs::metadata(local)
                .map_err(|e| format!("Failed to inspect local file '{local}': {e}"))?;
            if meta.len() as usize > max_bytes {
                return Err(format!(
                    "File exceeds maximum allowed size ({} MB)",
                    max_bytes / (1024 * 1024)
                ));
            }
            let bytes = std::fs::read(local)
                .map_err(|e| format!("Failed to read local file '{local}': {e}"))?;
            let len = bytes.len() as u64;
            on_progress(len, Some(len), 0.0);
            return Ok(bytes);
        }
    }

    if !is_safe_http_url(trimmed) {
        return Err(format!("Unsupported download URL scheme: {trimmed}"));
    }

    let mut resp = shared_client()
        .get(trimmed)
        .timeout(timeout)
        .send()
        .map_err(|e| format!("Download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let total = resp.content_length();
    if let Some(len) = total {
        if len as usize > max_bytes {
            return Err(format!(
                "Download exceeds maximum allowed size ({} MB)",
                max_bytes / (1024 * 1024)
            ));
        }
    }

    let mut buf = Vec::with_capacity(total.map(|n| (n as usize).min(4 * 1024 * 1024)).unwrap_or(0));
    let mut chunk = [0u8; 64 * 1024];
    let started = Instant::now();
    let mut last_emit = Instant::now() - Duration::from_secs(1);

    loop {
        let n = resp
            .read(&mut chunk)
            .map_err(|e| format!("Failed to read download stream: {e}"))?;
        if n == 0 {
            break;
        }
        if buf.len().saturating_add(n) > max_bytes {
            return Err(format!(
                "Download exceeds maximum allowed size ({} MB)",
                max_bytes / (1024 * 1024)
            ));
        }
        buf.extend_from_slice(&chunk[..n]);

        if last_emit.elapsed() >= Duration::from_millis(80) {
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            let bps = buf.len() as f64 / elapsed;
            on_progress(buf.len() as u64, total, bps);
            last_emit = Instant::now();
        }
    }

    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    on_progress(buf.len() as u64, total.or(Some(buf.len() as u64)), buf.len() as f64 / elapsed);
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_http_urls() {
        assert!(is_safe_http_url("https://example.com/file.dll"));
        assert!(is_safe_http_url("HTTP://EXAMPLE.COM/test"));
        assert!(!is_safe_http_url(""));
        assert!(!is_safe_http_url("file:///etc/passwd"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
        assert!(!is_safe_http_url("https://example.com/\nfoo"));
        assert!(!is_safe_http_url("steam://rungameid/2186320"));
    }
}
