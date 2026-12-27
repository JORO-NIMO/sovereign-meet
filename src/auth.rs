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

use crate::credentials;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserAccount {
    pub username: String,
    pub email: String,
    pub password_hash: String,
    pub is_verified: bool,
    verification_code: String,
    failed_attempts: u8,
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
    sessions: HashMap<[u8; 32], SessionRecord>, // Key: session token digest
    backup_logs: Vec<BackupAuditEntry>,
}

const STORE_VERSION: u32 = 3;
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
        if !credentials::password_allowed(&password) {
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
                let admin_pass = admin_password.as_str();
                if !admin_pass.is_empty() {
                    let admin_email = "admin@safespaceshub.com".to_string();
                    let admin_user = "admin".to_string();
                    let pass_hash =
                        credentials::hash_secret(admin_pass).map_err(|_| invalid_store())?;

                    let admin_account = UserAccount {
                        username: admin_user.clone(),
                        email: admin_email.clone(),
                        password_hash: pass_hash,
                        is_verified: true,
                        verification_code: String::new(),
                        failed_attempts: 0,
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

    fn session_ttl_seconds() -> u64 {
        std::env::var("GRAFANA_SESSION_TTL_SECONDS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|seconds| (60..=604_800).contains(seconds))
            .unwrap_or(DEFAULT_SESSION_TTL_SECONDS)
    }

    fn create_session(&mut self, email: &str, token: &str) {
        let now = Self::now_secs();
        self.sessions.retain(|_, s| s.expires_at > now);
        let expires_at = now.saturating_add(Self::session_ttl_seconds());

        self.sessions.insert(
            credentials::digest(token),
            SessionRecord {
                email: email.to_string(),
                expires_at,
            },
        );
    }

    /// Register a pending account with separate Argon2id hashes for password and challenge.
    pub fn register(
        &mut self,
        username: &str,
        email: &str,
        password: &str,
    ) -> GrafanaResult<(String, String)> {
        let u_clean = username.trim().to_string();
        let e_clean = email.trim().to_lowercase();
        let p_clean = password;

        if u_clean.len() < 2 {
            return Err(GrafanaError::InvalidParam);
        }
        if !e_clean.contains('@') || !e_clean.contains('.') {
            return Err(GrafanaError::InvalidParam);
        }
        if !credentials::password_allowed(p_clean) {
            return Err(GrafanaError::InvalidParam);
        }

        if self.users.contains_key(&e_clean) || self.usernames.contains_key(&u_clean.to_lowercase())
        {
            return Err(GrafanaError::InvalidParam);
        }

        let code = credentials::challenge()?;
        let expires = Self::now_secs() + 600; // 10 minutes
        let pass_hash = credentials::hash_secret(p_clean)?;

        let account = UserAccount {
            username: u_clean.clone(),
            email: e_clean.clone(),
            password_hash: pass_hash,
            is_verified: false,
            verification_code: credentials::hash_secret(&code)?,
            failed_attempts: 0,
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
        if user.is_admin || user.is_verified || user.failed_attempts >= 5 {
            return Err(GrafanaError::InvalidParam);
        }
        if now >= user.verification_expires {
            return Err(GrafanaError::Timeout);
        }
        if c_clean.len() != 6
            || !c_clean.bytes().all(|c| c.is_ascii_digit())
            || !credentials::verify_secret(c_clean, &user.verification_code)
        {
            user.failed_attempts += 1;
            self.save_to_disk().map_err(|_| GrafanaError::Io)?;
            return Err(GrafanaError::InvalidParam);
        }
        let token = credentials::session_token()?;
        user.failed_attempts = 0;
        let previous = user.clone();
        user.is_verified = true;
        user.verification_code.clear();
        user.verification_expires = 0;
        let verified = user.clone();
        if self.save_to_disk().is_err() {
            self.users.insert(e_clean, previous);
            return Err(GrafanaError::Io);
        }
        self.create_session(&e_clean, &token);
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

        if !credentials::password_allowed(password)
            || !credentials::verify_secret(password, &user.password_hash)
        {
            return Err(GrafanaError::PermissionDenied);
        }

        if !user.is_verified {
            return Err(GrafanaError::ConsensusRejected);
        }

        let user_clone = user.clone();
        let token = credentials::session_token()?;
        self.create_session(&email, &token);

        Ok((token, user_clone))
    }

    pub fn get_user_by_token(&self, token: &str) -> Option<UserAccount> {
        let session = self.sessions.get(&credentials::digest(token.trim()))?;
        if session.expires_at <= Self::now_secs() {
            return None;
        }
        self.users.get(&session.email).cloned()
    }

    pub fn session_expires_at(&self, token: &str) -> Option<u64> {
        let session = self.sessions.get(&credentials::digest(token.trim()))?;
        (session.expires_at > Self::now_secs()).then_some(session.expires_at)
    }

    pub fn logout(&mut self, token: &str) {
        self.sessions.remove(&credentials::digest(token.trim()));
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
                || !credentials::valid_format(&user.password_hash)
                || user.failed_attempts > 5
                || (!user.is_verified && !credentials::valid_format(&user.verification_code))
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
    fn credential_policy_and_session_revocation() {
        let mut reg = AuthRegistry::with_vault_path(None).unwrap();
        assert!(reg
            .register("tiny", "tiny@example.invalid", "short-pass")
            .is_err());
        let password = "  synthetic passphrase  ";
        let (email, code) = reg
            .register("north", "north@example.invalid", password)
            .unwrap();
        assert!(reg.users[&email].password_hash.starts_with("$argon2id$"));
        assert_ne!(reg.users[&email].verification_code, code);
        let (first, _) = reg.verify_email(&email, &code).unwrap();
        assert!(reg.login(&email, password.trim()).is_err());
        let (second, _) = reg.login(&email, password).unwrap();
        assert_ne!(first, second);
        reg.logout(&first);
        assert!(reg.get_user_by_token(&first).is_none());
        assert!(reg.get_user_by_token(&second).is_some());
    }

    #[test]
    fn challenge_attempt_limit_survives_reload() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.json").to_str().unwrap().to_owned();
        let mut reg = AuthRegistry::with_vault_path(Some(path.clone())).unwrap();
        let (email, code) = reg
            .register(
                "member",
                "challenge@example.invalid",
                "test only passphrase",
            )
            .unwrap();
        let wrong = if code.starts_with('0') {
            "1".repeat(6)
        } else {
            "0".repeat(6)
        };
        for _ in 0..5 {
            assert!(reg.verify_email(&email, &wrong).is_err());
        }
        let mut reloaded = AuthRegistry::with_vault_path(Some(path)).unwrap();
        assert!(reloaded.verify_email(&email, &code).is_err());
        assert!(reloaded.sessions.is_empty());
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
            .register("testuser", "test@domain.com", "synthetic test passphrase")
            .unwrap();
        assert_eq!(email, "test@domain.com");
        assert_eq!(code.len(), 6);

        // 2. Login before verify must fail
        let err = reg
            .login("testuser", "synthetic test passphrase")
            .unwrap_err();
        assert_eq!(err, GrafanaError::ConsensusRejected);

        // 3. Verify
        let (token, user) = reg.verify_email("test@domain.com", &code).unwrap();
        assert!(token.starts_with("tok_"));
        assert!(user.is_verified);
        assert!(credentials::valid_format(&user.password_hash));

        // 4. Login succeeds after verification
        let (tok2, _) = reg.login("testuser", "synthetic test passphrase").unwrap();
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
                "synthetic test passphrase",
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
        let (token, user) = reg2
            .login("persistent_user", "synthetic test passphrase")
            .unwrap();
        assert_eq!(user.email, "persist@safespaceshub.com");
        assert!(user.is_verified);
        assert!(user.allow_cloud_sync);
        assert!(user.backup_data.is_some());
        assert!(token.starts_with("tok_"));

        // Cleanup
        let _ = fs::remove_file(&test_vault_path);
    }
}
