//! Server-side LiveKit SFU room-token issuance (HS256 JWT).
//! Media API secrets remain strictly server-side and are never exposed to browsers.
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fmt;

const MIN_SECRET_LEN: usize = 32;
const MIN_TTL_SECS: u64 = 60;
const MAX_TTL_SECS: u64 = 900;

#[derive(Clone)]
pub struct LiveKitConfig {
    url: String,
    api_key: String,
    api_secret: String,
    ttl_secs: u64,
}

impl fmt::Debug for LiveKitConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LiveKitConfig")
            .field("url", &self.url)
            .field("api_key", &"[REDACTED]")
            .field("api_secret", &"[REDACTED]")
            .field("ttl_secs", &self.ttl_secs)
            .finish()
    }
}

pub struct MediaGrant<'a> {
    pub org_id: &'a str,
    pub meeting_id: &'a str,
    pub user_id: &'a str,
    pub can_publish: bool,
    pub can_subscribe: bool,
    pub can_publish_data: bool,
    pub room_admin: bool,
}

#[derive(Serialize)]
struct JwtHeader<'a> {
    alg: &'a str,
    typ: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VideoGrant {
    room_join: bool,
    room: String,
    can_publish: bool,
    can_subscribe: bool,
    can_publish_data: bool,
    room_admin: bool,
}

#[derive(Serialize)]
struct JwtClaims<'a> {
    iss: &'a str,
    sub: &'a str,
    nbf: u64,
    exp: u64,
    video: VideoGrant,
}

impl LiveKitConfig {
    pub fn new(
        url: String,
        api_key: String,
        api_secret: String,
        ttl_secs: u64,
    ) -> Result<Self, &'static str> {
        if !url.starts_with("wss://") || url.contains('@') || url.contains('?') {
            return Err("LiveKit URL must use wss:// without userinfo or query");
        }
        if api_key.trim().is_empty() {
            return Err("LiveKit API key must not be empty");
        }
        if api_secret.len() < MIN_SECRET_LEN {
            return Err("LiveKit API secret must be at least 32 bytes");
        }
        if !(MIN_TTL_SECS..=MAX_TTL_SECS).contains(&ttl_secs) {
            return Err("LiveKit token TTL must be between 60 and 900 seconds");
        }
        Ok(Self {
            url,
            api_key,
            api_secret,
            ttl_secs,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn ttl_secs(&self) -> u64 {
        self.ttl_secs
    }

    pub fn issue_room_token(
        &self,
        grant: &MediaGrant<'_>,
        now_unix: u64,
    ) -> Result<String, &'static str> {
        if grant.org_id.is_empty() || grant.meeting_id.is_empty() || grant.user_id.is_empty() {
            return Err("grant identifiers must not be empty");
        }
        let header = serde_json::to_vec(&JwtHeader {
            alg: "HS256",
            typ: "JWT",
        })
        .map_err(|_| "header serialization failed")?;
        let claims = serde_json::to_vec(&JwtClaims {
            iss: &self.api_key,
            sub: grant.user_id,
            nbf: now_unix,
            exp: now_unix.saturating_add(self.ttl_secs),
            video: VideoGrant {
                room_join: true,
                room: format!("{}:{}", grant.org_id, grant.meeting_id),
                can_publish: grant.can_publish,
                can_subscribe: grant.can_subscribe,
                can_publish_data: grant.can_publish_data,
                room_admin: grant.room_admin,
            },
        })
        .map_err(|_| "claims serialization failed")?;
        let signing_input = format!("{}.{}", b64url(&header), b64url(&claims));
        let sig = hmac_sha256(self.api_secret.as_bytes(), signing_input.as_bytes());
        Ok(format!("{signing_input}.{}", b64url(&sig)))
    }
}

/// Standard RFC 2104 HMAC-SHA256.
fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut k_pad = [0u8; BLOCK];
    if key.len() > BLOCK {
        let hashed = Sha256::digest(key);
        k_pad[..32].copy_from_slice(&hashed);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for i in 0..BLOCK {
        ipad[i] ^= k_pad[i];
        opad[i] ^= k_pad[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn b64url(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_vectors() {
        // RFC 4231 Test Case 1
        let mac1 = hmac_sha256(&[0x0b; 20], b"Hi There");
        assert_eq!(
            hex(&mac1),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        // RFC 4231 Test Case 2
        let mac2 = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex(&mac2),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn config_rejects_insecure_url_short_secret_and_long_ttl() {
        let secret = "s".repeat(32);
        assert!(
            LiveKitConfig::new("ws://plain.invalid".into(), "k".into(), secret.clone(), 600)
                .is_err()
        );
        assert!(
            LiveKitConfig::new("wss://sfu.invalid".into(), "k".into(), "short".into(), 600)
                .is_err()
        );
        assert!(
            LiveKitConfig::new("wss://sfu.invalid".into(), "k".into(), secret.clone(), 3600)
                .is_err()
        );
        let cfg =
            LiveKitConfig::new("wss://sfu.invalid".into(), "key_1".into(), secret, 600).unwrap();
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("key_1"));
        assert!(!dbg.contains("ssss"));
    }

    #[test]
    fn issues_three_part_tenant_scoped_jwt() {
        let cfg = LiveKitConfig::new(
            "wss://sfu.example.invalid".into(),
            "api_key_test".into(),
            "0123456789abcdef0123456789abcdef".into(),
            600,
        )
        .unwrap();
        let token = cfg
            .issue_room_token(
                &MediaGrant {
                    org_id: "org-1",
                    meeting_id: "meet-1",
                    user_id: "user-1",
                    can_publish: true,
                    can_subscribe: true,
                    can_publish_data: true,
                    room_admin: false,
                },
                1_700_000_000,
            )
            .unwrap();
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| !p.is_empty() && !p.contains('=')));
    }
}
