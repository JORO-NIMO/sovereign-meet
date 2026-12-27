//! Authentication primitives shared by the test adapter and future identity service.
use crate::error::{GrafanaError, GrafanaResult};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};

fn random<const N: usize>() -> GrafanaResult<[u8; N]> {
    let mut bytes = [0; N];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| GrafanaError::Io)?;
    Ok(bytes)
}

pub fn password_allowed(password: &str) -> bool {
    password.len() <= 1024 && password.chars().count() >= 15 && !password.trim().is_empty()
}

fn hasher() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

pub fn hash_secret(secret: &str) -> GrafanaResult<String> {
    let salt = SaltString::encode_b64(&random::<16>()?).map_err(|_| GrafanaError::Io)?;
    hasher()
        .hash_password(secret.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| GrafanaError::Io)
}

fn validated_hash(encoded: &str) -> Option<PasswordHash<'_>> {
    let parsed = PasswordHash::new(encoded).ok()?;
    // Never accept work factors selected by an imported, untrusted ledger.
    let params = Params::try_from(&parsed).ok()?;
    let expected = Params::default();
    (parsed.algorithm.as_str() == "argon2id"
        && parsed.version == Some(19)
        && params.m_cost() == expected.m_cost()
        && params.t_cost() == expected.t_cost()
        && params.p_cost() == expected.p_cost()
        && parsed.salt.is_some()
        && parsed.hash.as_ref()?.len() == 32)
        .then_some(parsed)
}

pub fn valid_format(encoded: &str) -> bool {
    validated_hash(encoded).is_some()
}

pub fn verify_secret(secret: &str, encoded: &str) -> bool {
    validated_hash(encoded)
        .is_some_and(|hash| hasher().verify_password(secret.as_bytes(), &hash).is_ok())
}

pub fn challenge() -> GrafanaResult<String> {
    // Rejection sampling keeps all six-digit values equally likely.
    loop {
        let n = u32::from_le_bytes(random()?);
        if n < u32::MAX - u32::MAX % 900_000 {
            return Ok((100_000 + n % 900_000).to_string());
        }
    }
}

pub fn session_token() -> GrafanaResult<String> {
    let bytes = random::<32>()?;
    let mut token = String::with_capacity(68);
    token.push_str("tok_");
    for byte in bytes {
        use std::fmt::Write;
        write!(&mut token, "{byte:02x}").map_err(|_| GrafanaError::Io)?;
    }
    Ok(token)
}

pub fn digest(token: &str) -> [u8; 32] {
    Sha256::digest(token.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_salts_and_strict_hash_parameters() {
        let secret = "only for this test";
        let a = hash_secret(secret).unwrap();
        assert_ne!(a, hash_secret(secret).unwrap());
        assert!(verify_secret(secret, &a));
        assert!(!verify_secret(secret, &"a".repeat(64)));
        assert!(!valid_format(&a.replace("argon2id", "argon2i")));
        assert!(!valid_format(&a.replace("m=19456", "m=999999999")));
    }
}
