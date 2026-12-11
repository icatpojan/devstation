//! Local certificate authority and per-site TLS certificates.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, KeyUsagePurpose,
};
use serde::Serialize;
use time::{Duration, OffsetDateTime};

use crate::paths::Paths;
use crate::platform;

pub const CA_NAME: &str = "DevStation Local CA";

#[derive(Serialize, Clone, Debug)]
pub struct CaStatus {
    pub exists: bool,
    pub trusted: bool,
    pub path: String,
}

fn ca_paths(paths: &Paths) -> (PathBuf, PathBuf) {
    (paths.certs().join("ca.crt"), paths.certs().join("ca.key"))
}

fn load_or_create_ca(paths: &Paths) -> Result<(Certificate, KeyPair)> {
    let (crt, key) = ca_paths(paths);
    if crt.exists() && key.exists() {
        let key_pair = KeyPair::from_pem(&std::fs::read_to_string(&key)?)?;
        let params = CertificateParams::from_ca_cert_pem(&std::fs::read_to_string(&crt)?)
            .context("cannot parse CA certificate")?;
        let cert = params.self_signed(&key_pair)?;
        return Ok((cert, key_pair));
    }
    let mut params = CertificateParams::default();
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, CA_NAME);
    dn.push(DnType::OrganizationName, "DevStation");
    params.distinguished_name = dn;
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign, KeyUsagePurpose::DigitalSignature];
    params.not_before = OffsetDateTime::now_utc() - Duration::days(1);
    params.not_after = OffsetDateTime::now_utc() + Duration::days(3650);
    let key_pair = KeyPair::generate()?;
    let cert = params.self_signed(&key_pair)?;
    std::fs::create_dir_all(paths.certs())?;
    std::fs::write(&crt, cert.pem())?;
    std::fs::write(&key, key_pair.serialize_pem())?;
    Ok((cert, key_pair))
}

pub fn ensure_ca(paths: &Paths) -> Result<PathBuf> {
    load_or_create_ca(paths)?;
    Ok(ca_paths(paths).0)
}

pub fn status(paths: &Paths) -> CaStatus {
    let (crt, _) = ca_paths(paths);
    CaStatus {
        exists: crt.exists(),
        trusted: crt.exists() && is_trusted(),
        path: crt.to_string_lossy().to_string(),
    }
}

pub fn is_trusted() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let (ok, out) = platform::powershell(&format!(
        "@(Get-ChildItem Cert:\\CurrentUser\\Root | Where-Object {{ $_.Subject -like '*CN={CA_NAME}*' }}).Count"
    ));
    ok && out.trim().parse::<u32>().unwrap_or(0) > 0
}

/// Adds the CA to the current user's trusted root store (Windows shows a
/// confirmation dialog). No administrator rights required.
pub fn trust(paths: &Paths) -> Result<()> {
    let crt = ensure_ca(paths)?;
    if !cfg!(windows) {
        bail!("automatic trust is only implemented on Windows; import {} manually", crt.display());
    }
    let out = platform::command("certutil")
        .args(["-user", "-addstore", "Root"])
        .arg(&crt)
        .output()?;
    if !out.status.success() {
        bail!(
            "certutil failed: {}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(())
}

pub fn untrust() -> Result<()> {
    let (ok, out) = platform::powershell(&format!(
        "Get-ChildItem Cert:\\CurrentUser\\Root | Where-Object {{ $_.Subject -like '*CN={CA_NAME}*' }} | Remove-Item"
    ));
    if !ok {
        bail!("failed to remove CA: {out}");
    }
    Ok(())
}

/// Returns (cert, key) paths for `domain`, issuing them if needed.
pub fn ensure_site_cert(paths: &Paths, domain: &str) -> Result<(PathBuf, PathBuf)> {
    let dir = paths.certs().join("sites");
    std::fs::create_dir_all(&dir)?;
    let crt = dir.join(format!("{domain}.crt"));
    let key = dir.join(format!("{domain}.key"));
    if crt.exists() && key.exists() {
        return Ok((crt, key));
    }
    let (ca_cert, ca_key) = load_or_create_ca(paths)?;
    let mut params = CertificateParams::new(vec![domain.to_string(), format!("*.{domain}")])?;
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, domain);
    dn.push(DnType::OrganizationName, "DevStation");
    params.distinguished_name = dn;
    params.not_before = OffsetDateTime::now_utc() - Duration::days(1);
    params.not_after = OffsetDateTime::now_utc() + Duration::days(820);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature, KeyUsagePurpose::KeyEncipherment];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let key_pair = KeyPair::generate()?;
    let cert = params.signed_by(&key_pair, &ca_cert, &ca_key)?;
    std::fs::write(&crt, format!("{}{}", cert.pem(), ca_cert.pem()))?;
    std::fs::write(&key, key_pair.serialize_pem())?;
    Ok((crt, key))
}

pub fn remove_site_cert(paths: &Paths, domain: &str) {
    let dir = paths.certs().join("sites");
    let _ = std::fs::remove_file(dir.join(format!("{domain}.crt")));
    let _ = std::fs::remove_file(dir.join(format!("{domain}.key")));
}
