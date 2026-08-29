use std::fs;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use rcgen::{
    BasicConstraints, CertificateParams, DnType, IsCa, KeyPair,
    KeyUsagePurpose, SanType,
};
use time::{Duration, OffsetDateTime};

use crate::config::PortkitConfig;

/// Get the SSL directory path: {base_path}/config/ssl
fn ssl_dir(config: &PortkitConfig) -> PathBuf {
    let base = config.base_path.replace('/', "\\");
    Path::new(&base).join("config").join("ssl")
}

/// Ensure the SSL directory exists
fn ensure_ssl_dir(config: &PortkitConfig) -> Result<PathBuf, String> {
    let dir = ssl_dir(config);
    if !dir.exists() {
        fs::create_dir_all(&dir)
            .map_err(|e| format!("Failed to create SSL directory: {}", e))?;
    }
    Ok(dir)
}

/// Check if a local CA already exists
pub fn ca_exists(config: &PortkitConfig) -> bool {
    let dir = ssl_dir(config);
    dir.join("rootCA.pem").exists() && dir.join("rootCA-key.pem").exists()
}

/// Check if a domain certificate has already been issued
pub fn domain_cert_exists(config: &PortkitConfig, domain: &str) -> bool {
    let dir = ssl_dir(config);
    dir.join(format!("{}.pem", domain)).exists() && dir.join(format!("{}-key.pem", domain)).exists()
}

/// Generate a local Certificate Authority (one-time operation)
pub fn generate_ca(config: &PortkitConfig) -> Result<String, String> {
    let dir = ensure_ssl_dir(config)?;

    let ca_cert_path = dir.join("rootCA.pem");
    let ca_key_path = dir.join("rootCA-key.pem");

    // Don't overwrite existing CA
    if ca_cert_path.exists() && ca_key_path.exists() {
        return Ok("CA already exists".to_string());
    }

    // Generate CA key pair
    let key_pair = KeyPair::generate()
        .map_err(|e| format!("Failed to generate CA key pair: {}", e))?;

    // Configure CA certificate
    let mut params = CertificateParams::default();
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
    ];
    params.distinguished_name.push(DnType::CommonName, "Portkit Local CA");
    params.distinguished_name.push(DnType::OrganizationName, "Portkit");

    // Valid for 10 years
    let now = OffsetDateTime::now_utc();
    params.not_before = now;
    params.not_after = now + Duration::days(3650);

    // Self-sign the CA
    let ca_cert = params.self_signed(&key_pair)
        .map_err(|e| format!("Failed to self-sign CA certificate: {}", e))?;

    // Write CA cert and key
    fs::write(&ca_cert_path, ca_cert.pem())
        .map_err(|e| format!("Failed to write CA certificate: {}", e))?;
    fs::write(&ca_key_path, key_pair.serialize_pem())
        .map_err(|e| format!("Failed to write CA key: {}", e))?;

    Ok("Local CA generated successfully".to_string())
}

/// Load the existing CA key pair and reconstruct CA cert for signing
fn load_ca(config: &PortkitConfig) -> Result<(rcgen::Certificate, KeyPair), String> {
    let dir = ssl_dir(config);

    let _ca_cert_pem = fs::read_to_string(dir.join("rootCA.pem"))
        .map_err(|e| format!("Failed to read CA certificate: {}", e))?;
    let ca_key_pem = fs::read_to_string(dir.join("rootCA-key.pem"))
        .map_err(|e| format!("Failed to read CA key: {}", e))?;

    let ca_key = KeyPair::from_pem(&ca_key_pem)
        .map_err(|e| format!("Failed to parse CA key: {}", e))?;

    // Reconstruct CA params to self-sign again (needed for signing child certs)
    let mut ca_params = CertificateParams::default();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
    ];
    ca_params.distinguished_name.push(DnType::CommonName, "Portkit Local CA");
    ca_params.distinguished_name.push(DnType::OrganizationName, "Portkit");

    let now = OffsetDateTime::now_utc();
    ca_params.not_before = now;
    ca_params.not_after = now + Duration::days(3650);

    let ca_cert = ca_params.self_signed(&ca_key)
        .map_err(|e| format!("Failed to reconstruct CA cert: {}", e))?;

    Ok((ca_cert, ca_key))
}

/// Generate a domain certificate signed by the local CA
pub fn generate_domain_cert(config: &PortkitConfig, domain: &str) -> Result<String, String> {
    let dir = ensure_ssl_dir(config)?;

    // Ensure CA exists
    if !ca_exists(config) {
        generate_ca(config)?;
    }

    let cert_path = dir.join(format!("{}.pem", domain));
    let key_path = dir.join(format!("{}-key.pem", domain));

    // Load CA for signing
    let (ca_cert, ca_key) = load_ca(config)?;

    // Generate domain key pair
    let domain_key = KeyPair::generate()
        .map_err(|e| format!("Failed to generate domain key pair: {}", e))?;

    // Configure domain certificate
    let mut params = CertificateParams::default();
    params.distinguished_name.push(DnType::CommonName, domain);
    params.distinguished_name.push(DnType::OrganizationName, "Portkit");

    // Subject Alternative Names
    params.subject_alt_names = vec![
        SanType::DnsName(domain.try_into().map_err(|e| format!("Invalid domain: {}", e))?),
        SanType::DnsName("localhost".try_into().map_err(|e| format!("Invalid localhost: {}", e))?),
    ];

    // Valid for 1 year
    let now = OffsetDateTime::now_utc();
    params.not_before = now;
    params.not_after = now + Duration::days(365);

    // Sign with our CA
    let domain_cert = params.signed_by(&domain_key, &ca_cert, &ca_key)
        .map_err(|e| format!("Failed to sign domain certificate: {}", e))?;

    // Write domain cert and key
    fs::write(&cert_path, domain_cert.pem())
        .map_err(|e| format!("Failed to write domain certificate: {}", e))?;
    fs::write(&key_path, domain_key.serialize_pem())
        .map_err(|e| format!("Failed to write domain key: {}", e))?;

    Ok(format!("Certificate generated for {}", domain))
}

/// Remove domain certificate files
pub fn remove_domain_cert(config: &PortkitConfig, domain: &str) -> Result<(), String> {
    let dir = ssl_dir(config);

    let cert_path = dir.join(format!("{}.pem", domain));
    let key_path = dir.join(format!("{}-key.pem", domain));

    if cert_path.exists() {
        fs::remove_file(&cert_path)
            .map_err(|e| format!("Failed to remove cert: {}", e))?;
    }
    if key_path.exists() {
        fs::remove_file(&key_path)
            .map_err(|e| format!("Failed to remove key: {}", e))?;
    }

    Ok(())
}

/// Install the local CA into Windows trusted root store via UAC elevation prompt.
/// Spawns an elevated process (UAC popup appears), so the app itself doesn't need admin.
pub fn install_ca_to_trust_store(config: &PortkitConfig) -> Result<String, String> {
    let dir = ssl_dir(config);
    let ca_cert_path = dir.join("rootCA.pem");

    if !ca_cert_path.exists() {
        return Err("CA certificate not found. Generate it first.".to_string());
    }

    let cert_path_str = ca_cert_path.to_string_lossy().to_string();

    // Use PowerShell Start-Process with -Verb RunAs to trigger UAC elevation
    // This shows the familiar "Do you want to allow this app to make changes?" popup
    let ps_command = format!(
        "Start-Process -FilePath 'certutil' -ArgumentList '-addstore','Root','\"{}\"' -Verb RunAs -Wait -WindowStyle Hidden",
        cert_path_str.replace('\'', "''")
    );

    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_command])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to launch elevated process: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let msg = if stderr.trim().is_empty() { stdout } else { stderr };

        // Check if user cancelled the UAC prompt
        if msg.contains("canceled") || msg.contains("cancelled") || msg.contains("The operation was canceled") {
            return Err("Installation cancelled. You can try again later.".to_string());
        }

        return Err(format!("Failed to install CA: {}", msg.trim()));
    }

    Ok("CA installed to Windows trusted root store. Restart your browser for changes to take effect.".to_string())
}

/// Check if the local CA is installed in Windows trust store
pub fn is_ca_installed(config: &PortkitConfig) -> Result<bool, String> {
    let dir = ssl_dir(config);
    let ca_cert_path = dir.join("rootCA.pem");

    if !ca_cert_path.exists() {
        return Ok(false);
    }

    // Use certutil to verify
    let output = std::process::Command::new("certutil")
        .args(["-verifystore", "Root", "Portkit Local CA"])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to run certutil: {}", e))?;

    Ok(output.status.success())
}

/// Get the CA certificate path (for display in UI)
#[allow(dead_code)]
pub fn get_ca_cert_path(config: &PortkitConfig) -> String {
    let dir = ssl_dir(config);
    dir.join("rootCA.pem").to_string_lossy().to_string()
}
