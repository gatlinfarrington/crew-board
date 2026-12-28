use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::Aead};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};

use crate::error::AppError;

/// Valid pre-computed Argon2id PHC hash used solely for constant-time dummy verification
/// when a login email does not exist, mitigating timing-based user enumeration.
const DUMMY_PHC_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

pub async fn hash_password(password: String) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|h| h.to_string())
            .map_err(|e| AppError::Internal(format!("argon2 hash failed: {e}")))
    })
    .await
    .map_err(|e| AppError::Internal(format!("password hashing task join error: {e}")))?
}

pub async fn verify_password(password: String, password_hash: String) -> Result<bool, AppError> {
    tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&password_hash)
            .map_err(|e| AppError::Internal(format!("invalid stored password hash: {e}")))?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok())
    })
    .await
    .map_err(|e| AppError::Internal(format!("password verify task join error: {e}")))?
}

pub async fn dummy_verify_password(password: String) {
    let _ = tokio::task::spawn_blocking(move || {
        if let Ok(parsed) = PasswordHash::new(DUMMY_PHC_HASH) {
            let _ = Argon2::default().verify_password(password.as_bytes(), &parsed);
        }
    })
    .await;
}

/// Generates a 256-bit cryptographically random session token and its SHA-256 database hash.
pub fn generate_session_token() -> Result<(String, [u8; 32]), AppError> {
    let mut raw_bytes = [0u8; 32];
    getrandom::fill(&mut raw_bytes)
        .map_err(|e| AppError::Internal(format!("CSPRNG failure: {e}")))?;
    let token = URL_SAFE_NO_PAD.encode(raw_bytes);
    let hash = hash_session_token(&token);
    Ok((token, hash))
}

/// Generates a 192-bit (>=128-bit) cryptographically random URL-safe status token for public job tracking.
pub fn generate_status_token() -> Result<String, AppError> {
    let mut raw_bytes = [0u8; 24];
    getrandom::fill(&mut raw_bytes)
        .map_err(|e| AppError::Internal(format!("CSPRNG failure: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(raw_bytes))
}

pub fn hash_session_token(token: &str) -> [u8; 32] {
    let digest = Sha256::digest(token.as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(digest.as_slice());
    out
}

/// Encrypts a secret (e.g. TOTP seed) with AES-256-GCM, prepending a fresh 12-byte random nonce.
pub fn encrypt_secret(key: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>, AppError> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| AppError::Internal(format!("invalid AES-256-GCM key: {e}")))?;
    let mut nonce_bytes = [0u8; 12];
    getrandom::fill(&mut nonce_bytes)
        .map_err(|e| AppError::Internal(format!("CSPRNG failure: {e}")))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| AppError::Internal(format!("secret encryption failed: {e}")))?;

    let mut out = Vec::with_capacity(12 + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypts an AES-256-GCM blob produced by [`encrypt_secret`].
pub fn decrypt_secret(key: &[u8; 32], blob: &[u8]) -> Result<Vec<u8>, AppError> {
    if blob.len() < 12 + 16 {
        return Err(AppError::Internal("corrupted encrypted secret blob".into()));
    }
    let (nonce_bytes, ciphertext) = blob.split_at(12);
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| AppError::Internal(format!("invalid AES-256-GCM key: {e}")))?;
    let nonce = Nonce::from_slice(nonce_bytes);
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|e| AppError::Internal(format!("secret decryption failed: {e}")))
}

/// Generates 8 single-use recovery codes (`XXXX-XXXX`) and their hex-encoded SHA-256 hashes.
pub fn generate_recovery_codes() -> Result<(Vec<String>, Vec<String>), AppError> {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut plain = Vec::with_capacity(8);
    let mut hashes = Vec::with_capacity(8);

    for _ in 0..8 {
        let mut buf = [0u8; 8];
        getrandom::fill(&mut buf)
            .map_err(|e| AppError::Internal(format!("CSPRNG failure: {e}")))?;
        let chars: String = buf
            .iter()
            .map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char)
            .collect();
        let formatted = format!("{}-{}", &chars[..4], &chars[4..]);
        hashes.push(hash_recovery_code(&formatted));
        plain.push(formatted);
    }

    Ok((plain, hashes))
}

pub fn hash_recovery_code(code: &str) -> String {
    let normalized: String = code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let digest = Sha256::digest(normalized.as_bytes());
    let mut hex = String::with_capacity(64);
    for byte in digest.as_slice() {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}
