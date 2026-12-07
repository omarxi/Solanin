use crate::models::ModProfile;
use serde::{Deserialize, Serialize};

const SHARE_PREFIX: &str = "SOLANIN1:";
const B64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SharedModpack {
    pub name: String,
    pub mods: Vec<String>,
}

fn base64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(B64_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[(n & 0x3f) as usize] as char);
        }
    }
    out
}

fn b64_val(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a' + 26) as u32),
        b'0'..=b'9' => Some((c - b'0' + 52) as u32),
        b'-' | b'+' => Some(62),
        b'_' | b'/' => Some(63),
        _ => None,
    }
}

fn base64url_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b'=')
        .collect();
    if clean.len() % 4 == 1 {
        return Err("Invalid share code length".to_string());
    }
    let mut out = Vec::with_capacity((clean.len() * 3) / 4);
    for chunk in clean.chunks(4) {
        let v0 = b64_val(chunk[0]).ok_or_else(|| "Invalid character in share code".to_string())?;
        let v1 = b64_val(chunk[1]).ok_or_else(|| "Invalid character in share code".to_string())?;
        out.push(((v0 << 2) | (v1 >> 4)) as u8);
        if chunk.len() > 2 {
            let v2 =
                b64_val(chunk[2]).ok_or_else(|| "Invalid character in share code".to_string())?;
            out.push((((v1 & 0x0f) << 4) | (v2 >> 2)) as u8);
            if chunk.len() > 3 {
                let v3 = b64_val(chunk[3])
                    .ok_or_else(|| "Invalid character in share code".to_string())?;
                out.push((((v2 & 0x03) << 6) | v3) as u8);
            }
        }
    }
    Ok(out)
}

/// Encodes a `ModProfile` (excluding local-only `local-*` IDs) into a compact shareable code.
pub fn encode_profile_share_code(profile: &ModProfile) -> Result<String, String> {
    let shareable_mods: Vec<String> = profile
        .enabled_ids
        .iter()
        .filter(|id| !id.starts_with("local-"))
        .cloned()
        .collect();
    let payload = SharedModpack {
        name: profile.name.clone(),
        mods: shareable_mods,
    };
    let json =
        serde_json::to_vec(&payload).map_err(|e| format!("Failed to serialize profile: {e}"))?;
    Ok(format!("{SHARE_PREFIX}{}", base64url_encode(&json)))
}

/// Decodes a `SOLANIN1:...` share code (or raw JSON) into a `SharedModpack`.
pub fn decode_profile_share_code(input: &str) -> Result<SharedModpack, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Share code is empty".to_string());
    }
    let bytes = if let Some(b64) = trimmed
        .strip_prefix(SHARE_PREFIX)
        .or_else(|| trimmed.strip_prefix("solanin1:"))
    {
        base64url_decode(b64)?
    } else if trimmed.starts_with('{') {
        trimmed.as_bytes().to_vec()
    } else {
        base64url_decode(trimmed)?
    };

    let mut pack: SharedModpack =
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid modpack share code: {e}"))?;
    pack.name = pack.name.trim().chars().take(48).collect();
    if pack.name.is_empty() {
        pack.name = "Imported Pack".to_string();
    }
    pack.mods.retain(|id| !id.trim().is_empty());
    Ok(pack)
}

/// Parses a `solanin://install/<mod-id>` or `solanin://mod/<mod-id>` deep link argument.
pub fn parse_deep_link(arg: &str) -> Option<String> {
    let trimmed = arg.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = if lower.starts_with("solanin://install/") {
        &trimmed["solanin://install/".len()..]
    } else if lower.starts_with("solanin://mod/") {
        &trimmed["solanin://mod/".len()..]
    } else {
        return None;
    };
    let id = rest
        .split(['?', '#', '/'])
        .next()
        .unwrap_or("")
        .trim()
        .replace("%20", " ");
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_profile_share_code() {
        let profile = ModProfile {
            name: "WW2 Overhaul".to_string(),
            mod_ids: vec![
                "determinism".to_string(),
                "local-custom".to_string(),
                "war-goals".to_string(),
            ],
            enabled_ids: vec![
                "determinism".to_string(),
                "local-custom".to_string(),
                "war-goals".to_string(),
            ],
        };
        let code = encode_profile_share_code(&profile).unwrap();
        assert!(code.starts_with("SOLANIN1:"));
        let decoded = decode_profile_share_code(&code).unwrap();
        assert_eq!(decoded.name, "WW2 Overhaul");
        assert_eq!(
            decoded.mods,
            vec!["determinism".to_string(), "war-goals".to_string()]
        );
    }

    #[test]
    fn parses_deep_links() {
        assert_eq!(
            parse_deep_link("solanin://install/determinism").as_deref(),
            Some("determinism")
        );
        assert_eq!(
            parse_deep_link("SOLANIN://mod/war-goals?src=web").as_deref(),
            Some("war-goals")
        );
        assert_eq!(parse_deep_link("https://example.com"), None);
    }
}
