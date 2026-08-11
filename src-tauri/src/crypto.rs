use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// Path to the stored machine fingerprint used for key derivation consistency checks.
fn fingerprint_path() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    Path::new(&home).join(".config").join("portkit").join(".machine_key")
}

/// Compute the current machine fingerprint from environment variables.
fn current_fingerprint() -> String {
    let computer = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "portkit".to_string());
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "default".to_string());
    format!("{}:{}", computer, user)
}

/// Derive a 256-bit key from machine-specific data.
/// Uses computer name + username + a static salt as key material.
/// On first use, stores the fingerprint so future mismatches can be detected.
fn derive_key() -> Result<[u8; 32], String> {
    let computer = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "portkit".to_string());
    let user = std::env::var("USERNAME").unwrap_or_else(|_| "default".to_string());
    let salt = "portkit-credential-store-v1";

    // Warn if env vars fell back to defaults (e.g., running as SYSTEM)
    if computer == "portkit" || user == "default" {
        log::warn!(
            "Crypto key derivation using fallback values (COMPUTERNAME={}, USERNAME={}). \
             Credentials may not decrypt correctly if environment differs from when they were created.",
            computer, user
        );
    }

    let mut hasher = Sha256::new();
    hasher.update(computer.as_bytes());
    hasher.update(b":");
    hasher.update(user.as_bytes());
    hasher.update(b":");
    hasher.update(salt.as_bytes());

    Ok(hasher.finalize().into())
}

/// Store the current machine fingerprint to disk (called after successful encryption).
fn store_fingerprint() {
    let fp_path = fingerprint_path();
    if let Some(parent) = fp_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&fp_path, current_fingerprint());
}

/// Verify that the current machine fingerprint matches the stored one.
/// Returns Ok(()) if no stored fingerprint exists (first use) or if it matches.
/// Returns Err with a descriptive message if there's a mismatch.
fn verify_fingerprint() -> Result<(), String> {
    let fp_path = fingerprint_path();
    if !fp_path.exists() {
        return Ok(()); // First use, no stored fingerprint yet
    }

    let stored = std::fs::read_to_string(&fp_path)
        .map_err(|e| format!("Failed to read machine fingerprint: {}", e))?;

    let stored_trimmed = stored.trim();
    if stored_trimmed.is_empty() {
        return Ok(()); // Empty fingerprint file, treat as first use
    }

    let current = current_fingerprint();
    if stored_trimmed != current {
        return Err(format!(
            "Machine identity mismatch! Credentials were encrypted under '{}' but current identity is '{}'. \
             This can happen if you renamed your PC, changed Windows username, or are running as a different user (e.g., Administrator). \
             Stored credentials cannot be decrypted. Re-initialize MariaDB to set new passwords.",
            stored_trimmed, current
        ));
    }

    Ok(())
}

/// Encrypt a plaintext string. Returns base64-encoded ciphertext (nonce prepended).
pub fn encrypt(plaintext: &str) -> Result<String, String> {
    let key = derive_key()?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Cipher init failed: {}", e))?;

    // Generate random 96-bit nonce
    let mut nonce_bytes = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let ciphertext = cipher.encrypt(nonce, plaintext.as_bytes())
        .map_err(|e| format!("Encryption failed: {}", e))?;

    // Prepend nonce to ciphertext, then base64 encode
    let mut combined = Vec::with_capacity(12 + ciphertext.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&ciphertext);

    // Store fingerprint on successful encryption so we can detect mismatches later
    store_fingerprint();

    Ok(BASE64.encode(&combined))
}

/// Decrypt a base64-encoded ciphertext (nonce prepended). Returns plaintext string.
pub fn decrypt(encoded: &str) -> Result<String, String> {
    // Check machine fingerprint before attempting decryption
    verify_fingerprint()?;

    let key = derive_key()?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| format!("Cipher init failed: {}", e))?;

    let combined = BASE64.decode(encoded)
        .map_err(|e| format!("Base64 decode failed: {}", e))?;

    if combined.len() < 13 {
        return Err("Invalid encrypted data (too short)".to_string());
    }

    let (nonce_bytes, ciphertext) = combined.split_at(12);
    let nonce = Nonce::from_slice(nonce_bytes);

    let plaintext = cipher.decrypt(nonce, ciphertext)
        .map_err(|_| {
            "Decryption failed — the encryption key has changed. \
             This usually means COMPUTERNAME or USERNAME environment variable differs from when \
             the credential was stored. Re-initialize MariaDB to set a new password.".to_string()
        })?;

    String::from_utf8(plaintext)
        .map_err(|e| format!("UTF-8 decode failed: {}", e))
}
