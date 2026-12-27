//! User Authentication, Email Verification & Voluntary Cloud Sync (filefran.safespaceshub.com)
//!
//! Enforces:
//! 1. Host Authentication: Username, Email & Salted Password with verification codes.
//! 2. Local-First Persistence: Secure local disk ledger (`data/grafana_vault.json`) with atomic writes.
//! 3. Voluntary Cloud Sync: Explicit opt-in backup pushed to `filefran.safespaceshub.com`.
//! 4. Admin Monitoring: Admin dashboard to view opted-in user backups and system health.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{GrafanaError, GrafanaResult};

// =========================================================================
// Pure Rust Standard SHA-256 (FIPS 180-4) Implementation
// Zero external dependencies.
// =========================================================================

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let (chunks, []) = msg.as_chunks::<64>() else {
        unreachable!("SHA-256 padding must produce complete 64-byte chunks");
    };
    for chunk in chunks {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut h_val = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h_val
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h_val = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(h_val);
    }

    let mut hex_str = String::with_capacity(64);
    for val in h {
        hex_str.push_str(&format!("{:08x}", val));
    }
    hex_str
}

pub fn hash_password_salted(password: &str, salt: &str) -> String {
    let combined = format!("{}:{}", salt, password);
    sha256_hex(combined.as_bytes())
}

pub fn generate_salt() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(123456789);
    let seed = format!("{:x}:salt:{}:grafana", now, std::process::id());
    sha256_hex(seed.as_bytes())[..16].to_string()
}

// =========================================================================
// Data Models
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserAccount {
    pub username: String,
    pub email: String,
    pub salt: String,
    pub password_hash: String,
    pub is_verified: bool,
    pub verification_code: String,
    pub verification_expires: u64,
    pub is_admin: bool,
    pub created_at: u64,
    pub allow_cloud_sync: bool,
    pub sync_destination: String,
    pub backup_data: Option<String>,
    pub last_sync_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackupAuditEntry {
    pub username: String,
    pub email: String,
    pub destination: String,
    pub payload_size: usize,
    pub timestamp: u64,
}

#[derive(Debug, Clone)]
struct SessionRecord {
    email: String,
    expires_at: u64,
}

const DEFAULT_SESSION_TTL_SECONDS: u64 = 8 * 60 * 60;

pub struct AuthRegistry {
    pub vault_path: Option<String>,
    users: HashMap<String, UserAccount>, // Key: lowercase email
    usernames: HashMap<String, String>,  // Key: lowercase username -> lowercase email
    sessions: HashMap<String, SessionRecord>, // Key: opaque session token
    backup_logs: Vec<BackupAuditEntry>,
}

const STORE_VERSION: u32 = 2;
const MAX_STORE_SIZE: u64 = 16 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredAccounts {
    version: u32,
    users: Vec<UserAccount>,
    backup_logs: Vec<BackupAuditEntry>,
}

#[derive(Serialize)]
struct StoreSnapshot<'a> {
    version: u32,
    users: Vec<&'a UserAccount>,
    backup_logs: &'a [BackupAuditEntry],
}

fn invalid_store() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Legacy or invalid account store",
    )
}

impl AuthRegistry {
    pub fn open() -> io::Result<Self> {
        let path = match std::env::var("GRAFANA_VAULT_PATH") {
            Ok(value) if !value.trim().is_empty() => value,
            Err(std::env::VarError::NotPresent) => "data/grafana_vault.json".to_owned(),
            _ => return Err(invalid_store()),
        };
        let password = std::env::var("ADMIN_PASSWORD").map_err(|_| invalid_store())?;
        if password.trim().is_empty() {
            return Err(invalid_store());
        }
        Self::initialize(Some(path), Some(password))
    }

    pub fn with_vault_path(vault_path: Option<String>) -> io::Result<Self> {
        Self::initialize(vault_path, None)
    }

    fn initialize(vault_path: Option<String>, password: Option<String>) -> io::Result<Self> {
        let mut reg = Self {
            vault_path,
            users: HashMap::new(),
            usernames: HashMap::new(),
            sessions: HashMap::new(),
            backup_logs: Vec::new(),
        };

        // Attempt to load existing ledger from disk
        let loaded = reg.load_from_disk()?;

        // An administrator is seeded only when its credential is supplied explicitly.
        // This prevents a new production instance from acquiring a known password.
        if loaded == 0 {
            if let Some(admin_password) = password {
                let admin_pass = admin_password.trim();
                if !admin_pass.is_empty() {
                    let admin_email = "admin@safespaceshub.com".to_string();
                    let admin_user = "admin".to_string();
                    let salt = generate_salt();
                    let pass_hash = hash_password_salted(admin_pass, &salt);

                    let admin_account = UserAccount {
                        username: admin_user.clone(),
                        email: admin_email.clone(),
                        salt,
                        password_hash: pass_hash,
                        is_verified: true,
                        verification_code: String::new(),
                        verification_expires: 0,
                        is_admin: true,
                        created_at: Self::now_secs(),
                        allow_cloud_sync: false,
                        sync_destination: String::new(),
                        backup_data: None,
                        last_sync_at: Self::now_secs(),
                    };

                    reg.users.insert(admin_email.clone(), admin_account);
                    reg.usernames.insert(admin_user, admin_email);
                    reg.persist(true)?;
                }
            }
        }

        Ok(reg)
    }

    fn now_secs() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    fn generate_code() -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(123456);
        let code = ((now % 900000) + 100000) as u32;
        code.to_string()
    }

    fn session_ttl_seconds() -> u64 {
        std::env::var("GRAFANA_SESSION_TTL_SECONDS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|seconds| (60..=604_800).contains(seconds))
            .unwrap_or(DEFAULT_SESSION_TTL_SECONDS)
    }

    fn generate_token(email: &str) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let seed = format!(
            "{}:{}:{}:{}",
            email,
            now,
            std::process::id(),
            generate_salt()
        );
        format!("tok_{}", sha256_hex(seed.as_bytes()))
    }

    fn create_session(&mut self, email: &str) -> (String, u64) {
        let now = Self::now_secs();
        self.sessions.retain(|_, s| s.expires_at > now);
        let expires_at = now.saturating_add(Self::session_ttl_seconds());
        let token = Self::generate_token(email);
        self.sessions.insert(
            token.clone(),
            SessionRecord {
                email: email.to_string(),
                expires_at,
            },
        );
        (token, expires_at)
    }

    /// Register a new user with cryptographic salt and sha256 hashing.
    pub fn register(
        &mut self,
        username: &str,
        email: &str,
        password: &str,
    ) -> GrafanaResult<(String, String)> {
        let u_clean = username.trim().to_string();
        let e_clean = email.trim().to_lowercase();
        let p_clean = password.trim();

        if u_clean.len() < 2 {
            return Err(GrafanaError::InvalidParam);
        }
        if !e_clean.contains('@') || !e_clean.contains('.') {
            return Err(GrafanaError::InvalidParam);
        }
        if p_clean.len() < 6 {
            return Err(GrafanaError::InvalidParam);
        }

        if self.users.contains_key(&e_clean) || self.usernames.contains_key(&u_clean.to_lowercase())
        {
            return Err(GrafanaError::InvalidParam);
        }

        let code = Self::generate_code();
        let expires = Self::now_secs() + 1800; // 30 minutes
        let salt = generate_salt();
        let pass_hash = hash_password_salted(p_clean, &salt);

        let account = UserAccount {
            username: u_clean.clone(),
            email: e_clean.clone(),
            salt,
            password_hash: pass_hash,
            is_verified: false,
            verification_code: code.clone(),
            verification_expires: expires,
            is_admin: false,
            created_at: Self::now_secs(),
            allow_cloud_sync: false,
            sync_destination: "https://filefran.safespaceshub.com".to_string(),
            backup_data: None,
            last_sync_at: 0,
        };

        self.usernames
            .insert(u_clean.to_lowercase(), e_clean.clone());
        self.users.insert(e_clean.clone(), account);
        if self.save_to_disk().is_err() {
            self.usernames.remove(&u_clean.to_lowercase());
            self.users.remove(&e_clean);
            return Err(GrafanaError::Io);
        }

        Ok((e_clean, code))
    }

    /// Confirm email using the 6-digit verification code.
    pub fn verify_email(
        &mut self,
        email: &str,
        code: &str,
    ) -> GrafanaResult<(String, UserAccount)> {
        let e_clean = email.trim().to_lowercase();
        let c_clean = code.trim();
        let now = Self::now_secs();

        let user = self
            .users
            .get_mut(&e_clean)
            .ok_or(GrafanaError::PeerNotFound)?;
        if user.is_admin
            || user.is_verified
            || c_clean.is_empty()
            || user.verification_code != c_clean
        {
            return Err(GrafanaError::InvalidParam);
        }
        if now >= user.verification_expires {
            return Err(GrafanaError::Timeout);
        }

        let previous = user.clone();
        user.is_verified = true;
        user.verification_code.clear();
        user.verification_expires = 0;
        let verified = user.clone();
        if self.save_to_disk().is_err() {
            self.users.insert(e_clean, previous);
            return Err(GrafanaError::Io);
        }
        let (token, _) = self.create_session(&e_clean);
        Ok((token, verified))
    }

    /// Login via username or email + password. Returns session token if verified.
    pub fn login(
        &mut self,
        identifier: &str,
        password: &str,
    ) -> GrafanaResult<(String, UserAccount)> {
        let id_clean = identifier.trim().to_lowercase();

        let email = if id_clean.contains('@') {
            id_clean
        } else {
            self.usernames
                .get(&id_clean)
                .cloned()
                .ok_or(GrafanaError::PeerNotFound)?
        };

        let user = self.users.get(&email).ok_or(GrafanaError::PeerNotFound)?;

        let valid = if user.salt.is_empty() {
            // Legacy unsalted fallback for initial admin accounts
            user.password_hash == sha256_hex(password.trim().as_bytes())
        } else {
            user.password_hash == hash_password_salted(password.trim(), &user.salt)
        };

        if !valid {
            return Err(GrafanaError::PermissionDenied);
        }

        if !user.is_verified {
            return Err(GrafanaError::ConsensusRejected);
        }

        let user_clone = user.clone();
        let (token, _) = self.create_session(&email);

        Ok((token, user_clone))
    }

    pub fn get_user_by_token(&self, token: &str) -> Option<UserAccount> {
        let session = self.sessions.get(token.trim())?;
        if session.expires_at <= Self::now_secs() {
            return None;
        }
        self.users.get(&session.email).cloned()
    }

    pub fn session_expires_at(&self, token: &str) -> Option<u64> {
        let session = self.sessions.get(token.trim())?;
        (session.expires_at > Self::now_secs()).then_some(session.expires_at)
    }

    pub fn logout(&mut self, token: &str) {
        self.sessions.remove(token.trim());
    }

    /// Update voluntary cloud sync preference & backup payload for `filefran.safespaceshub.com`.
    pub fn update_cloud_sync(
        &mut self,
        email: &str,
        allow_sync: bool,
        backup_payload: Option<&str>,
    ) -> GrafanaResult<()> {
        let e_clean = email.trim().to_lowercase();
        let now = Self::now_secs();
        let mut audit_log_entry = None;
        let log_count = self.backup_logs.len();
        let previous;

        {
            let user = self
                .users
                .get_mut(&e_clean)
                .ok_or(GrafanaError::PeerNotFound)?;
            previous = user.clone();
            user.allow_cloud_sync = allow_sync;
            if allow_sync {
                if let Some(payload) = backup_payload {
                    user.backup_data = Some(payload.to_string());
                    user.last_sync_at = now;
                    audit_log_entry = Some(BackupAuditEntry {
                        username: user.username.clone(),
                        email: user.email.clone(),
                        destination: user.sync_destination.clone(),
                        payload_size: payload.len(),
                        timestamp: now,
                    });
                }
            } else {
                user.backup_data = None;
            }
        }

        if let Some(entry) = audit_log_entry {
            self.backup_logs.push(entry);
        }

        if self.save_to_disk().is_err() {
            self.users.insert(e_clean, previous);
            self.backup_logs.truncate(log_count);
            return Err(GrafanaError::Io);
        }
        Ok(())
    }

    /// Admin inspection overview: Returns registered users, verification statuses, and backup records.
    pub fn user_count(&self) -> usize {
        self.users.len()
    }

    pub fn get_admin_overview(&self) -> (Vec<UserAccount>, Vec<BackupAuditEntry>) {
        let users: Vec<UserAccount> = self.users.values().cloned().collect();
        (users, self.backup_logs.clone())
    }

    /// Atomically persist user ledger to disk.
    pub fn save_to_disk(&self) -> io::Result<()> {
        self.persist(false)
    }

    fn persist(&self, bootstrap: bool) -> io::Result<()> {
        let Some(path) = self.vault_path.as_deref().map(Path::new) else {
            return Ok(());
        };
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        let snapshot = StoreSnapshot {
            version: STORE_VERSION,
            users: self.users.values().collect(),
            backup_logs: &self.backup_logs,
        };
        serde_json::to_writer(tmp.as_file_mut(), &snapshot).map_err(io::Error::other)?;
        if tmp.as_file().metadata()?.len() > MAX_STORE_SIZE {
            return Err(invalid_store());
        }
        tmp.as_file().sync_all()?;
        if bootstrap {
            tmp.persist_noclobber(path)?;
        } else {
            tmp.persist(path)?;
        }
        Ok(())
    }

    fn load_from_disk(&mut self) -> io::Result<usize> {
        let Some(path) = self.vault_path.as_deref() else {
            return Ok(0);
        };
        match fs::symlink_metadata(path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(err) => return Err(err),
            Ok(meta) if !meta.is_file() || meta.len() > MAX_STORE_SIZE => {
                return Err(invalid_store())
            }
            Ok(_) => {}
        }
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_STORE_SIZE + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_STORE_SIZE {
            return Err(invalid_store());
        }
        let store: StoredAccounts = serde_json::from_slice(&bytes).map_err(|_| invalid_store())?;
        if store.version != STORE_VERSION || store.users.is_empty() {
            return Err(invalid_store());
        }
        for user in store.users {
            let email = user.email.trim().to_lowercase();
            let name = user.username.trim().to_lowercase();
            if email.is_empty()
                || name.is_empty()
                || user.salt.is_empty()
                || user.password_hash.is_empty()
                || (user.is_admin && !user.is_verified)
                || (user.is_verified
                    && (!user.verification_code.is_empty() || user.verification_expires != 0))
                || self.usernames.contains_key(&name)
                || self.users.contains_key(&email)
            {
                return Err(invalid_store());
            }
            self.usernames.insert(name, email.clone());
            self.users.insert(email, user);
        }
        self.backup_logs = store.backup_logs;
        Ok(self.users.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_vector() {
        // Standard NIST test vectors
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn persistence_failure_rolls_back_mutations() {
        let mut reg = AuthRegistry::with_vault_path(None).unwrap();
        let (email, _) = reg
            .register("member", "member@example.invalid", "synthetic-test-only")
            .unwrap();
        reg.vault_path = Some("Cargo.toml/impossible.json".into());
        assert!(matches!(
            reg.register("other", "other@example.invalid", "synthetic-test-only"),
            Err(GrafanaError::Io)
        ));
        assert_eq!(reg.users.len(), 1);
        assert_eq!(reg.usernames.len(), 1);
        assert!(matches!(
            reg.update_cloud_sync(&email, true, Some("test")),
            Err(GrafanaError::Io)
        ));
        assert!(!reg.users[&email].allow_cloud_sync);
        assert!(reg.users[&email].backup_data.is_none());
        assert!(reg.backup_logs.is_empty());
    }

    #[test]
    fn legacy_or_corrupt_stores_are_never_reseeded() {
        let path = format!("target/invalid-store-{}.json", std::process::id());
        for bytes in [
            r#"{"version":1,"users":[],"backup_logs":[]}"#,
            r#"{"version":2,"users":[],"backup_logs":[]}"#,
            r#"{"version":2,"users":[{}],"backup_logs":[]}"#,
            r#"{"version":2,"users":["#,
        ] {
            fs::write(&path, bytes).unwrap();
            let result = AuthRegistry::initialize(
                Some(path.clone()),
                Some(String::from("synthetic-test-only")),
            );
            assert!(
                matches!(result, Err(ref err) if err.kind() == std::io::ErrorKind::InvalidData)
            );
            assert_eq!(fs::read_to_string(&path).unwrap(), bytes);
        }
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn verification_is_single_use_and_never_authenticates_a_verified_account() {
        let mut reg = AuthRegistry::with_vault_path(None).unwrap();
        let (email, code) = reg
            .register(
                "participant",
                "participant@example.invalid",
                "synthetic-test-only",
            )
            .unwrap();
        let account = reg.users.get_mut(&email).unwrap();
        account.is_admin = true;
        assert!(reg.verify_email(&email, &code).is_err());
        reg.users.get_mut(&email).unwrap().is_admin = false;
        let (_, user) = reg.verify_email(&email, &code).unwrap();
        assert!(user.verification_code.is_empty());
        assert_eq!(user.verification_expires, 0);
        // Simulate a verified record restored from an older build.
        let stored = reg.users.get_mut(&email).unwrap();
        stored.verification_code = code.clone();
        stored.verification_expires = u64::MAX;
        assert!(reg.verify_email(&email, &code).is_err());
        assert_eq!(reg.sessions.len(), 1);
    }

    #[test]
    fn verification_requires_durable_commit() {
        let mut reg = AuthRegistry::with_vault_path(None).unwrap();
        let (email, code) = reg
            .register("member", "member@example.invalid", "synthetic-test-only")
            .unwrap();
        reg.vault_path = Some("Cargo.toml/impossible.json".into());
        assert!(matches!(
            reg.verify_email(&email, &code),
            Err(GrafanaError::Io)
        ));
        assert!(reg.sessions.is_empty());
        assert!(!reg.users[&email].is_verified);
    }

    #[test]
    fn test_register_verify_login_lifecycle() {
        let mut reg = AuthRegistry::with_vault_path(None).unwrap();

        // 1. Register
        let (email, code) = reg
            .register("testuser", "test@domain.com", "secret123")
            .unwrap();
        assert_eq!(email, "test@domain.com");
        assert_eq!(code.len(), 6);

        // 2. Login before verify must fail
        let err = reg.login("testuser", "secret123").unwrap_err();
        assert_eq!(err, GrafanaError::ConsensusRejected);

        // 3. Verify
        let (token, user) = reg.verify_email("test@domain.com", &code).unwrap();
        assert!(token.starts_with("tok_"));
        assert!(user.is_verified);
        assert!(!user.salt.is_empty());

        // 4. Login succeeds after verification
        let (tok2, _) = reg.login("testuser", "secret123").unwrap();
        assert!(tok2.starts_with("tok_"));

        // 5. Cloud sync opt-in test
        reg.update_cloud_sync("test@domain.com", true, Some(r#"{"history":["call1"]}"#))
            .unwrap();
        let u = reg.get_user_by_token(&tok2).unwrap();
        assert!(u.allow_cloud_sync);
        assert!(u.backup_data.is_some());
    }

    #[test]
    fn test_disk_persistence_and_reload() {
        let test_vault_path = "target/test_vault.json".to_string();
        let _ = fs::remove_file(&test_vault_path);

        // 1. Create registry with test vault path
        let mut reg1 = AuthRegistry::with_vault_path(Some(test_vault_path.clone())).unwrap();
        let (_, code) = reg1
            .register(
                "persistent_user",
                "persist@safespaceshub.com",
                "MyPassword99",
            )
            .unwrap();
        reg1.verify_email("persist@safespaceshub.com", &code)
            .unwrap();
        reg1.update_cloud_sync(
            "persist@safespaceshub.com",
            true,
            Some(r#"{"preferences":{"mute_on_join":true}}"#),
        )
        .unwrap();
        reg1.save_to_disk().unwrap();

        // 2. Create second fresh registry pointing to the same file
        let mut reg2 = AuthRegistry::with_vault_path(Some(test_vault_path.clone())).unwrap();

        // 3. Verify user was restored from disk and can log in with salted password
        let (token, user) = reg2.login("persistent_user", "MyPassword99").unwrap();
        assert_eq!(user.email, "persist@safespaceshub.com");
        assert!(user.is_verified);
        assert!(user.allow_cloud_sync);
        assert!(user.backup_data.is_some());
        assert!(token.starts_with("tok_"));

        // Cleanup
        let _ = fs::remove_file(&test_vault_path);
    }
}
