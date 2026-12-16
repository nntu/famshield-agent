use argon2::{
    password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier},
    Argon2,
};
use chrono::{DateTime, Duration, Utc};
use famshield_storage::StorageEngine;
use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::secret_protection::{protect_secret, unprotect_secret};

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("Argon2 hashing error: {0}")]
    Hashing(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Invalid recovery key")]
    InvalidRecoveryKey,

    #[error("Account locked until {0}")]
    Locked(String),

    #[error("Invalid credentials")]
    InvalidCredentials,

    #[error("Master PIN has not been configured")]
    NotConfigured,

    #[error("Secret protection error: {0}")]
    Protection(String),

    #[error("PIN must be between 4 and 16 digits/characters")]
    InvalidPinFormat,
}

pub const META_PIN_HASH: &str = "master_pin_hash";
pub const META_RECOVERY_KEY_HASH: &str = "recovery_key_hash";
pub const META_RECOVERY_CHALLENGE: &str = "recovery_challenge_code";
pub const META_FAILED_ATTEMPTS: &str = "master_pin_failed_attempts";
pub const META_LOCKED_UNTIL: &str = "master_pin_locked_until";

pub const RECOVERY_SUPPORT_EMAIL: &str = "ngoctuct@gmail.com";
const DEFAULT_STANDALONE_RECOVERY_PUBKEY_HEX: &str =
    "03b856cc2cb88d0abe4cf8092986ada99219c88d17c4300af14192f91b1b234e64";

fn standalone_recovery_pubkey_hex() -> &'static str {
    option_env!("FAMSHIELD_STANDALONE_RECOVERY_PUBKEY")
        .unwrap_or(DEFAULT_STANDALONE_RECOVERY_PUBKEY_HEX)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoveryChallengeInfo {
    pub challenge_code: String,
    pub mode: String,
    pub device_id: String,
    pub support_email: String,
}

const LOCKOUT_THRESHOLD: u32 = 5;
const INITIAL_LOCKOUT_SECONDS: i64 = 30;
const MAX_LOCKOUT_SECONDS: i64 = 15 * 60;

pub struct MasterPinAuthenticator;

impl MasterPinAuthenticator {
    fn storage_error(error: impl std::fmt::Display) -> AuthError {
        AuthError::Storage(error.to_string())
    }

    fn reset_throttle(storage: &StorageEngine) -> Result<(), AuthError> {
        storage
            .set_meta(META_FAILED_ATTEMPTS, "0")
            .map_err(Self::storage_error)?;
        storage
            .set_meta(META_LOCKED_UNTIL, "")
            .map_err(Self::storage_error)?;
        Ok(())
    }

    fn failed_attempts(storage: &StorageEngine) -> Result<u32, AuthError> {
        storage
            .get_meta(META_FAILED_ATTEMPTS)
            .map_err(Self::storage_error)?
            .map(|value| {
                value.parse::<u32>().map_err(|_| {
                    AuthError::Storage("invalid Master PIN failed-attempt counter".into())
                })
            })
            .transpose()
            .map(|value| value.unwrap_or(0))
    }

    fn locked_until(storage: &StorageEngine) -> Result<Option<DateTime<Utc>>, AuthError> {
        storage
            .get_meta(META_LOCKED_UNTIL)
            .map_err(Self::storage_error)?
            .filter(|value| !value.is_empty())
            .map(|value| {
                DateTime::parse_from_rfc3339(&value)
                    .map(|timestamp| timestamp.with_timezone(&Utc))
                    .map_err(|_| AuthError::Storage("invalid Master PIN lock timestamp".into()))
            })
            .transpose()
    }

    /// Check if Master PIN has already been configured in local storage.
    pub fn is_pin_configured(storage: &StorageEngine) -> bool {
        storage
            .get_meta(META_PIN_HASH)
            .ok()
            .flatten()
            .map(|value| !value.is_empty())
            .unwrap_or(false)
    }

    /// Validates PIN/secret format and generates an Argon2id password hash with OS-generated salt.
    pub fn hash_pin(pin: &str) -> Result<String, AuthError> {
        let trimmed = pin.trim();
        if trimmed.len() < 4 || trimmed.len() > 64 {
            return Err(AuthError::InvalidPinFormat);
        }

        let argon2 = Argon2::default();

        let password_hash = argon2
            .hash_password(trimmed.as_bytes())
            .map_err(|e| AuthError::Hashing(e.to_string()))?
            .to_string();

        Ok(password_hash)
    }

    /// Verifies supplied PIN against stored Argon2id password hash string.
    pub fn verify_pin(pin: &str, stored_hash: &str) -> Result<bool, AuthError> {
        let parsed_hash =
            PasswordHash::new(stored_hash).map_err(|e| AuthError::Hashing(e.to_string()))?;

        let argon2 = Argon2::default();
        match argon2.verify_password(pin.as_bytes(), &parsed_hash) {
            Ok(()) => Ok(true),
            Err(argon2::password_hash::Error::PasswordInvalid) => Ok(false),
            Err(e) => Err(AuthError::Hashing(e.to_string())),
        }
    }

    /// Generate an emergency recovery key: FAM-XXXX-XXXX-XXXX
    pub fn generate_recovery_key() -> String {
        use rand::RngExt;
        let charset: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
        let mut rng = rand::rng();
        let mut part = || {
            (0..4)
                .map(|_| charset[rng.random_range(0..charset.len())] as char)
                .collect::<String>()
        };
        format!("FAM-{}-{}-{}", part(), part(), part())
    }

    /// Set a new Master PIN and return generated Recovery Key
    pub fn set_master_pin(storage: &StorageEngine, pin: &str) -> Result<String, AuthError> {
        let hash = Self::hash_pin(pin)?;
        let protected_hash = protect_secret(&hash)?;
        storage
            .set_meta(META_PIN_HASH, &protected_hash)
            .map_err(|e| AuthError::Storage(e.to_string()))?;

        let recovery_key = Self::generate_recovery_key();
        let rec_hash = Self::hash_pin(&recovery_key)?;
        let protected_rec_hash = protect_secret(&rec_hash)?;
        storage
            .set_meta(META_RECOVERY_KEY_HASH, &protected_rec_hash)
            .map_err(|e| AuthError::Storage(e.to_string()))?;

        Self::reset_throttle(storage)?;

        Ok(recovery_key)
    }

    /// Reset PIN using Emergency Recovery Key (Offline Self-Service)
    pub fn reset_pin_with_recovery_key(
        storage: &StorageEngine,
        recovery_key: &str,
        new_pin: &str,
    ) -> Result<(), AuthError> {
        let stored_rec_hash = storage
            .get_meta(META_RECOVERY_KEY_HASH)
            .map_err(|e| AuthError::Storage(e.to_string()))?
            .ok_or(AuthError::InvalidRecoveryKey)?;
        let unprotected_rec_hash = unprotect_secret(&stored_rec_hash)?;

        if !Self::verify_pin(recovery_key, &unprotected_rec_hash.plaintext)? {
            return Err(AuthError::InvalidRecoveryKey);
        }
        if unprotected_rec_hash.needs_migration {
            storage
                .set_meta(
                    META_RECOVERY_KEY_HASH,
                    &protect_secret(&unprotected_rec_hash.plaintext)?,
                )
                .map_err(Self::storage_error)?;
        }

        let new_hash = Self::hash_pin(new_pin)?;
        let protected_hash = protect_secret(&new_hash)?;
        storage
            .set_meta(META_PIN_HASH, &protected_hash)
            .map_err(|e| AuthError::Storage(e.to_string()))?;

        Self::reset_throttle(storage)?;

        Ok(())
    }

    /// Reset PIN with elevated administrator authority (CLI or UAC)
    pub fn reset_pin_elevated(storage: &StorageEngine, new_pin: &str) -> Result<(), AuthError> {
        let new_hash = Self::hash_pin(new_pin)?;
        let protected_hash = protect_secret(&new_hash)?;
        storage
            .set_meta(META_PIN_HASH, &protected_hash)
            .map_err(|e| AuthError::Storage(e.to_string()))?;
        Self::reset_throttle(storage)?;
        Ok(())
    }

    /// Verify Master PIN against storage with persistent exponential lockout.
    pub fn verify_storage_pin(storage: &StorageEngine, pin: &str) -> Result<bool, AuthError> {
        Self::verify_storage_pin_at(storage, pin, Utc::now())
    }

    /// Clock-injected verification used by deterministic security tests.
    pub fn verify_storage_pin_at(
        storage: &StorageEngine,
        pin: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, AuthError> {
        if let Some(locked_until) = Self::locked_until(storage)? {
            if locked_until > now {
                return Err(AuthError::Locked(locked_until.to_rfc3339()));
            }
        }

        let stored_hash = storage
            .get_meta(META_PIN_HASH)
            .map_err(Self::storage_error)?
            .ok_or(AuthError::NotConfigured)?;
        let unprotected = unprotect_secret(&stored_hash)?;

        if Self::verify_pin(pin, &unprotected.plaintext)? {
            if unprotected.needs_migration {
                storage
                    .set_meta(META_PIN_HASH, &protect_secret(&unprotected.plaintext)?)
                    .map_err(Self::storage_error)?;
            }
            Self::reset_throttle(storage)?;
            return Ok(true);
        }

        let failed_attempts = Self::failed_attempts(storage)?.saturating_add(1);
        storage
            .set_meta(META_FAILED_ATTEMPTS, &failed_attempts.to_string())
            .map_err(Self::storage_error)?;

        if failed_attempts >= LOCKOUT_THRESHOLD {
            let exponent = (failed_attempts - LOCKOUT_THRESHOLD).min(5);
            let lockout_seconds =
                (INITIAL_LOCKOUT_SECONDS * (1_i64 << exponent)).min(MAX_LOCKOUT_SECONDS);
            let locked_until = now + Duration::seconds(lockout_seconds);
            storage
                .set_meta(META_LOCKED_UNTIL, &locked_until.to_rfc3339())
                .map_err(Self::storage_error)?;
            return Err(AuthError::Locked(locked_until.to_rfc3339()));
        }

        Ok(false)
    }

    /// Standard RFC 2104 HMAC-SHA256 using sha2::Sha256 (zero extra dependencies).
    fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
        const BLOCK_SIZE: usize = 64;
        let mut key_block = [0u8; BLOCK_SIZE];
        if key.len() > BLOCK_SIZE {
            let mut hasher = Sha256::new();
            hasher.update(key);
            let digest = hasher.finalize();
            key_block[..32].copy_from_slice(&digest);
        } else {
            key_block[..key.len()].copy_from_slice(key);
        }

        let mut i_key_pad = [0x36u8; BLOCK_SIZE];
        let mut o_key_pad = [0x5cu8; BLOCK_SIZE];
        for i in 0..BLOCK_SIZE {
            i_key_pad[i] ^= key_block[i];
            o_key_pad[i] ^= key_block[i];
        }

        let mut inner = Sha256::new();
        inner.update(i_key_pad);
        inner.update(message);
        let inner_hash = inner.finalize();

        let mut outer = Sha256::new();
        outer.update(o_key_pad);
        outer.update(inner_hash);
        let outer_hash = outer.finalize();

        let mut out = [0u8; 32];
        out.copy_from_slice(&outer_hash);
        out
    }

    fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
        if a.len() != b.len() {
            return false;
        }
        let mut diff = 0u8;
        for (x, y) in a.iter().zip(b.iter()) {
            diff |= x ^ y;
        }
        diff == 0
    }

    fn resolve_cloud_recovery_secret(storage: &StorageEngine) -> Option<Vec<u8>> {
        if let Ok(Some(protected)) = storage.get_meta("enrolled_command_signing_key") {
            if !protected.trim().is_empty() {
                if let Ok(unprotected) = unprotect_secret(&protected) {
                    if !unprotected.plaintext.trim().is_empty() {
                        return Some(unprotected.plaintext.into_bytes());
                    }
                }
            }
        }
        None
    }

    fn decode_base64url_nopad(input: &str) -> Option<Vec<u8>> {
        let clean: String = input.chars().filter(|c| !c.is_whitespace()).collect();
        if clean.is_empty() {
            return None;
        }
        let val = |b: u8| -> Option<u32> {
            match b {
                b'A'..=b'Z' => Some((b - b'A') as u32),
                b'a'..=b'z' => Some((b - b'a' + 26) as u32),
                b'0'..=b'9' => Some((b - b'0' + 52) as u32),
                b'-' | b'+' => Some(62),
                b'_' | b'/' => Some(63),
                _ => None,
            }
        };
        let bytes = clean.as_bytes();
        let mut out = Vec::with_capacity((bytes.len() * 3) / 4);
        let mut i = 0;
        while i + 4 <= bytes.len() {
            let n = (val(bytes[i])? << 18)
                | (val(bytes[i + 1])? << 12)
                | (val(bytes[i + 2])? << 6)
                | val(bytes[i + 3])?;
            out.push((n >> 16) as u8);
            out.push((n >> 8) as u8);
            out.push(n as u8);
            i += 4;
        }
        let rem = bytes.len() - i;
        if rem == 2 {
            let n = (val(bytes[i])? << 18) | (val(bytes[i + 1])? << 12);
            out.push((n >> 16) as u8);
        } else if rem == 3 {
            let n = (val(bytes[i])? << 18) | (val(bytes[i + 1])? << 12) | (val(bytes[i + 2])? << 6);
            out.push((n >> 16) as u8);
            out.push((n >> 8) as u8);
        } else if rem == 1 {
            return None;
        }
        Some(out)
    }

    /// Compute Cloud Challenge-Response Khóa 2 (`XXXX-XXXX-XXXX`) from device signing key and Khóa 1.
    pub fn compute_recovery_response(secret_key: &[u8], challenge_code: &str) -> String {
        let normalized_challenge = challenge_code.trim().to_uppercase();
        let message = format!("FAMSHIELD-RECOVERY-V1:{}", normalized_challenge);
        let mac = Self::hmac_sha256(secret_key, message.as_bytes());
        let hex = famshield_core::hex::encode_hex(&mac[..6]).to_uppercase();
        format!("{}-{}-{}", &hex[0..4], &hex[4..8], &hex[8..12])
    }

    fn verify_standalone_p256_response(
        challenge_code: &str,
        response_code: &str,
        pubkey_hex: &str,
    ) -> Result<bool, AuthError> {
        let Ok(pubkey_bytes) = famshield_core::decode_hex(pubkey_hex.trim()) else {
            return Err(AuthError::Protection(
                "Invalid standalone recovery public key".to_string(),
            ));
        };
        let Ok(verifying_key) = VerifyingKey::from_sec1_bytes(&pubkey_bytes) else {
            return Err(AuthError::Protection(
                "Invalid SEC1 P-256 public key".to_string(),
            ));
        };
        let Some(sig_bytes) = Self::decode_base64url_nopad(response_code.trim()) else {
            return Ok(false);
        };
        let Ok(signature) = Signature::from_slice(&sig_bytes) else {
            return Ok(false);
        };
        let message = format!(
            "FAMSHIELD-RECOVERY-V1:{}",
            challenge_code.trim().to_uppercase()
        );
        Ok(verifying_key.verify(message.as_bytes(), &signature).is_ok())
    }

    /// Generate or return the active Khóa 1 (Challenge Code) stored in DB without expiration.
    pub fn get_or_create_recovery_challenge(
        storage: &StorageEngine,
        force_new: bool,
    ) -> Result<RecoveryChallengeInfo, AuthError> {
        let enrolled_device_id = storage
            .get_meta("enrolled_device_id")
            .map_err(Self::storage_error)?
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let has_signing_key = storage
            .get_meta("enrolled_command_signing_key")
            .map_err(Self::storage_error)?
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);

        let is_cloud = enrolled_device_id.is_some() && has_signing_key;
        let mode = if is_cloud {
            "OnlineManaged".to_string()
        } else {
            "StandaloneFree".to_string()
        };
        let device_id = enrolled_device_id.unwrap_or_else(|| "standalone-local".to_string());

        if !force_new {
            if let Some(existing) = storage
                .get_meta(META_RECOVERY_CHALLENGE)
                .map_err(Self::storage_error)?
            {
                let trimmed = existing.trim().to_string();
                let expected_prefix = if is_cloud { "FS1-C-" } else { "FS1-S-" };
                if trimmed.starts_with(expected_prefix) {
                    return Ok(RecoveryChallengeInfo {
                        challenge_code: trimmed,
                        mode,
                        device_id,
                        support_email: RECOVERY_SUPPORT_EMAIL.to_string(),
                    });
                }
            }
        }

        use rand::RngExt;
        let charset: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
        let mut rng = rand::rng();
        let nonce: String = (0..8)
            .map(|_| charset[rng.random_range(0..charset.len())] as char)
            .collect();

        let dev_tag: String = if is_cloud {
            device_id
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(10)
                .collect::<String>()
                .to_uppercase()
        } else {
            "LOCAL".to_string()
        };
        let dev_tag = if dev_tag.is_empty() {
            "DEV".to_string()
        } else {
            dev_tag
        };

        let mode_tag = if is_cloud { "C" } else { "S" };
        let challenge_code = format!("FS1-{}-{}-{}", mode_tag, dev_tag, nonce);

        storage
            .set_meta(META_RECOVERY_CHALLENGE, &challenge_code)
            .map_err(Self::storage_error)?;

        Ok(RecoveryChallengeInfo {
            challenge_code,
            mode,
            device_id,
            support_email: RECOVERY_SUPPORT_EMAIL.to_string(),
        })
    }

    /// Verify Khóa 2 against the active Khóa 1 stored in DB (one-time use, no time expiry, rate-limited).
    pub fn verify_recovery_response(
        storage: &StorageEngine,
        response_code: &str,
    ) -> Result<bool, AuthError> {
        Self::verify_recovery_response_with_pubkey(
            storage,
            response_code,
            standalone_recovery_pubkey_hex(),
        )
    }

    fn verify_recovery_response_with_pubkey(
        storage: &StorageEngine,
        response_code: &str,
        standalone_pubkey_hex: &str,
    ) -> Result<bool, AuthError> {
        let now = Utc::now();
        if let Some(locked_until) = Self::locked_until(storage)? {
            if locked_until > now {
                return Err(AuthError::Locked(locked_until.to_rfc3339()));
            }
        }

        let Some(challenge_code) = storage
            .get_meta(META_RECOVERY_CHALLENGE)
            .map_err(Self::storage_error)?
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            return Ok(false);
        };

        let matched = if challenge_code.starts_with("FS1-C-") {
            if let Some(secret) = Self::resolve_cloud_recovery_secret(storage) {
                let expected = Self::compute_recovery_response(&secret, &challenge_code);
                let normalize = |s: &str| -> String {
                    s.chars()
                        .filter(|c| c.is_ascii_alphanumeric())
                        .collect::<String>()
                        .to_uppercase()
                };
                Self::constant_time_eq(
                    normalize(&expected).as_bytes(),
                    normalize(response_code).as_bytes(),
                )
            } else {
                false
            }
        } else {
            Self::verify_standalone_p256_response(
                &challenge_code,
                response_code,
                standalone_pubkey_hex,
            )?
        };

        if matched {
            let _ = storage.set_meta(META_RECOVERY_CHALLENGE, "");
            let _ = Self::reset_throttle(storage);
            Ok(true)
        } else {
            let failed_attempts = Self::failed_attempts(storage)?.saturating_add(1);
            storage
                .set_meta(META_FAILED_ATTEMPTS, &failed_attempts.to_string())
                .map_err(Self::storage_error)?;
            if failed_attempts >= LOCKOUT_THRESHOLD {
                let exponent = (failed_attempts - LOCKOUT_THRESHOLD).min(5);
                let lockout_seconds =
                    (INITIAL_LOCKOUT_SECONDS * (1_i64 << exponent)).min(MAX_LOCKOUT_SECONDS);
                let locked_until = now + Duration::seconds(lockout_seconds);
                storage
                    .set_meta(META_LOCKED_UNTIL, &locked_until.to_rfc3339())
                    .map_err(Self::storage_error)?;
                return Err(AuthError::Locked(locked_until.to_rfc3339()));
            }
            Ok(false)
        }
    }

    /// Reset Master PIN after verifying Challenge-Response Khóa 2 (no old Master PIN required).
    pub fn reset_pin_with_challenge_response(
        storage: &StorageEngine,
        response_code: &str,
        new_pin: &str,
    ) -> Result<(), AuthError> {
        if !Self::verify_recovery_response(storage, response_code)? {
            return Err(AuthError::InvalidRecoveryKey);
        }
        Self::reset_pin_elevated(storage, new_pin)
    }
}

#[cfg(test)]
mod challenge_tests {
    use super::*;
    use p256::ecdsa::{signature::Signer, SigningKey};

    fn encode_base64url_nopad(data: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::with_capacity((data.len() * 4).div_ceil(3));
        let mut i = 0;
        while i + 3 <= data.len() {
            let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | (data[i + 2] as u32);
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
            out.push(TABLE[(n & 63) as usize] as char);
            i += 3;
        }
        let rem = data.len() - i;
        if rem == 1 {
            let n = (data[i] as u32) << 16;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
        } else if rem == 2 {
            let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8);
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        }
        out
    }

    #[test]
    fn test_standalone_p256_challenge_response_and_lockout() {
        let storage = StorageEngine::in_memory().unwrap();
        let info =
            MasterPinAuthenticator::get_or_create_recovery_challenge(&storage, false).unwrap();
        assert!(info.challenge_code.starts_with("FS1-S-LOCAL-"));
        assert_eq!(info.support_email, "ngoctuct@gmail.com");

        let info2 =
            MasterPinAuthenticator::get_or_create_recovery_challenge(&storage, false).unwrap();
        assert_eq!(info.challenge_code, info2.challenge_code);

        let priv_bytes = famshield_core::decode_hex(
            "0000000000000000000000000000000000000000000000000000000000000001",
        )
        .unwrap();
        let signing_key = SigningKey::from_slice(&priv_bytes).unwrap();
        let pub_hex = famshield_core::hex::encode_hex(
            signing_key.verifying_key().to_sec1_point(true).as_bytes(),
        );

        let message = format!("FAMSHIELD-RECOVERY-V1:{}", info.challenge_code);
        let sig: Signature = signing_key.sign(message.as_bytes());
        let response = encode_base64url_nopad(&sig.to_bytes());
        assert_eq!(response.len(), 86);

        assert!(
            !MasterPinAuthenticator::verify_recovery_response_with_pubkey(
                &storage,
                "invalid-signature",
                &pub_hex
            )
            .unwrap()
        );

        assert!(
            MasterPinAuthenticator::verify_recovery_response_with_pubkey(
                &storage, &response, &pub_hex
            )
            .unwrap()
        );

        assert!(
            !MasterPinAuthenticator::verify_recovery_response_with_pubkey(
                &storage, &response, &pub_hex
            )
            .unwrap()
        );

        MasterPinAuthenticator::get_or_create_recovery_challenge(&storage, true).unwrap();
        for i in 0..5 {
            let res = MasterPinAuthenticator::verify_recovery_response_with_pubkey(
                &storage, "bad-sig", &pub_hex,
            );
            if i < 4 {
                assert!(!res.unwrap());
            } else {
                assert!(matches!(res, Err(AuthError::Locked(_))));
            }
        }
    }

    #[test]
    fn test_cloud_hmac_challenge_response_roundtrip() {
        let storage = StorageEngine::in_memory().unwrap();
        let signing_key = "cloud-test-signing-key-123";
        let protected = protect_secret(signing_key).unwrap();
        storage
            .set_meta("enrolled_device_id", "dev-abc999")
            .unwrap();
        storage
            .set_meta("enrolled_command_signing_key", &protected)
            .unwrap();

        let info =
            MasterPinAuthenticator::get_or_create_recovery_challenge(&storage, false).unwrap();
        assert!(info.challenge_code.starts_with("FS1-C-DEVABC999-"));

        let response = MasterPinAuthenticator::compute_recovery_response(
            signing_key.as_bytes(),
            &info.challenge_code,
        );
        assert_eq!(response.len(), 14);

        let compact = response.replace('-', "").to_lowercase();
        MasterPinAuthenticator::reset_pin_with_challenge_response(&storage, &compact, "654321")
            .unwrap();
        assert!(MasterPinAuthenticator::verify_storage_pin(&storage, "654321").unwrap());
    }
}
