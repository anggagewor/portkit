/// Integration tests for crypto.rs — encrypt/decrypt, key derivation, fingerprint
use portkit_lib::crypto;
use base64::Engine;

#[test]
fn test_encrypt_decrypt_roundtrip() {
    let plaintext = "my_secret_password_123!@#";
    let encrypted = crypto::encrypt(plaintext).unwrap();

    // Encrypted should be base64, not plaintext
    assert_ne!(encrypted, plaintext);
    assert!(!encrypted.is_empty());

    // Decrypt should return original
    let decrypted = crypto::decrypt(&encrypted).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_encrypt_produces_different_ciphertext_each_time() {
    // Due to random nonce, same plaintext should produce different ciphertext
    let plaintext = "test_password";
    let enc1 = crypto::encrypt(plaintext).unwrap();
    let enc2 = crypto::encrypt(plaintext).unwrap();

    assert_ne!(enc1, enc2, "Same plaintext should produce different ciphertext (random nonce)");

    // But both should decrypt to the same value
    assert_eq!(crypto::decrypt(&enc1).unwrap(), plaintext);
    assert_eq!(crypto::decrypt(&enc2).unwrap(), plaintext);
}

#[test]
fn test_decrypt_invalid_base64() {
    let result = crypto::decrypt("not-valid-base64!!!@@@");
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.contains("Base64") || err.contains("base64") || err.contains("Machine identity"));
}

#[test]
fn test_decrypt_too_short() {
    // Valid base64 but too short (less than 13 bytes: 12 nonce + 1 min ciphertext)
    let short = base64::engine::general_purpose::STANDARD.encode(&[0u8; 5]);
    let result = crypto::decrypt(&short);
    assert!(result.is_err());
    let err = result.unwrap_err();
    assert!(err.contains("too short") || err.contains("Machine identity"));
}

#[test]
fn test_decrypt_corrupted_ciphertext() {
    let plaintext = "test";
    let encrypted = crypto::encrypt(plaintext).unwrap();

    // Corrupt one character in the middle of the ciphertext
    let mut bytes = base64::engine::general_purpose::STANDARD.decode(&encrypted).unwrap();
    if bytes.len() > 15 {
        bytes[15] ^= 0xFF; // flip bits
    }
    let corrupted = base64::engine::general_purpose::STANDARD.encode(&bytes);

    let result = crypto::decrypt(&corrupted);
    assert!(result.is_err());
    // Should mention decryption failure, not panic
    let err = result.unwrap_err();
    assert!(err.contains("Decryption failed") || err.contains("wrong key") || err.contains("encryption key"));
}

#[test]
fn test_encrypt_empty_string() {
    let encrypted = crypto::encrypt("").unwrap();
    assert!(!encrypted.is_empty());
    let decrypted = crypto::decrypt(&encrypted).unwrap();
    assert_eq!(decrypted, "");
}

#[test]
fn test_encrypt_unicode() {
    let plaintext = "密码🔑パスワード";
    let encrypted = crypto::encrypt(plaintext).unwrap();
    let decrypted = crypto::decrypt(&encrypted).unwrap();
    assert_eq!(decrypted, plaintext);
}

#[test]
fn test_encrypt_long_password() {
    let plaintext = "a".repeat(10000);
    let encrypted = crypto::encrypt(&plaintext).unwrap();
    let decrypted = crypto::decrypt(&encrypted).unwrap();
    assert_eq!(decrypted, plaintext);
}
