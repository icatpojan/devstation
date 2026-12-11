//! PHP version management (Windows builds from windows.php.net).

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;

use crate::config::Config;
use crate::download::{self, ProgressFn};
use crate::paths::Paths;
use crate::platform::exe;
use crate::util::{self, fwd};

const RELEASES_URL: &str = "https://windows.php.net/downloads/releases/releases.json";
const BASE_URL: &str = "https://windows.php.net/downloads/releases/";

#[derive(Serialize, Clone, Debug)]
pub struct PhpRelease {
    pub version: String,
    pub minor: String,
    pub url: String,
    pub installed: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct PhpInstall {
    pub version: String,
    pub minor: String,
    pub path: String,
    pub is_default: bool,
    pub ini_path: String,
    pub fcgi_port: u16,
}

#[derive(Serialize, Clone, Debug)]
pub struct PhpExtension {
    pub name: String,
    pub enabled: bool,
    pub zend: bool,
}

/// Archived builds that are no longer in releases.json but still useful.
const ARCHIVED: &[(&str, &str)] = &[
    ("8.0.30", "archives/php-8.0.30-nts-Win32-vs16-x64.zip"),
    ("7.4.33", "archives/php-7.4.33-nts-Win32-vc15-x64.zip"),
];

pub async fn available(client: &reqwest::Client, paths: &Paths) -> Result<Vec<PhpRelease>> {
    let json: serde_json::Value = client
        .get(RELEASES_URL)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .context("cannot parse PHP releases.json")?;
    let inst = installed_versions(paths);
    let mut out = vec![];
    if let Some(obj) = json.as_object() {
        for (_minor, info) in obj {
            let Some(version) = info.get("version").and_then(|v| v.as_str()) else { continue };
            let Some(build) = info.as_object().and_then(|o| {
                o.iter()
                    .find(|(k, _)| k.starts_with("nts-") && k.ends_with("-x64"))
                    .map(|(_, v)| v)
            }) else {
                continue;
            };
            let Some(path) = build.pointer("/zip/path").and_then(|p| p.as_str()) else { continue };
            out.push(PhpRelease {
                version: version.to_string(),
                minor: util::minor_of(version),
                url: format!("{BASE_URL}{path}"),
                installed: inst.iter().any(|v| v == version),
            });
        }
    }
    for (v, p) in ARCHIVED {
        if !out.iter().any(|r| r.minor == util::minor_of(v)) {
            out.push(PhpRelease {
                version: v.to_string(),
                minor: util::minor_of(v),
                url: format!("{BASE_URL}{p}"),
                installed: inst.iter().any(|i| i == v),
            });
        }
    }
    out.sort_by(|a, b| util::version_cmp(&b.version, &a.version));
    Ok(out)
}

/// Full versions installed, newest first.
pub fn installed_versions(paths: &Paths) -> Vec<String> {
    util::list_version_dirs(&paths.php_root())
        .into_iter()
        .filter(|v| paths.php_dir(v).join(exe("php")).exists())
        .collect()
}

/// Highest installed patch for every minor: ("8.3", "8.3.14").
pub fn installed_minors(paths: &Paths) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for v in installed_versions(paths) {
        let m = util::minor_of(&v);
        if !out.iter().any(|(om, _)| *om == m) {
            out.push((m, v));
        }
    }
    out
}

/// Resolves a spec ("8.3") to an installed directory.
pub fn resolve(paths: &Paths, spec: &str) -> Option<(String, PathBuf)> {
    let v = util::best_match(&installed_versions(paths), spec)?;
    Some((v.clone(), paths.php_dir(&v)))
}

/// The effective default minor version.
pub fn default_minor(paths: &Paths, cfg: &Config) -> Option<String> {
    let minors = installed_minors(paths);
    if let Some(d) = &cfg.default_php {
        if minors.iter().any(|(m, _)| m == d) {
            return Some(d.clone());
        }
    }
    minors.first().map(|(m, _)| m.clone())
}

pub fn list(paths: &Paths, cfg: &Config) -> Vec<PhpInstall> {
    let def = default_minor(paths, cfg);
    let minors = installed_minors(paths);
    installed_versions(paths)
        .into_iter()
        .map(|v| {
            let minor = util::minor_of(&v);
            let dir = paths.php_dir(&v);
            PhpInstall {
                is_default: def.as_deref() == Some(minor.as_str())
                    && minors.iter().any(|(_, full)| *full == v),
                fcgi_port: fcgi_base_port(&minor),
                ini_path: dir.join("php.ini").to_string_lossy().to_string(),
                path: dir.to_string_lossy().to_string(),
                minor,
                version: v,
            }
        })
        .collect()
}

/// Deterministic FastCGI base port: 8.3 -> 10830, 7.4 -> 10740.
pub fn fcgi_base_port(minor: &str) -> u16 {
    let p = util::version_parts(minor);
    let (a, b) = (p.first().copied().unwrap_or(8), p.get(1).copied().unwrap_or(0));
    10000 + ((a * 10 + b) * 10) as u16
}

pub async fn install(client: &reqwest::Client, paths: &Paths, version: &str, url: &str, progress: ProgressFn) -> Result<()> {
    let target = paths.php_dir(version);
    let archive = paths.downloads().join(format!("php-{version}.zip"));
    download::install_archive(client, url, &archive, &target, progress).await?;
    configure_ini(paths, &target, version)?;
    Ok(())
}

pub fn uninstall(paths: &Paths, version: &str) -> Result<()> {
    let dir = paths.php_dir(version);
    if !dir.exists() {
        bail!("PHP {version} is not installed");
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

const DEFAULT_EXTENSIONS: &[&str] = &[
    "curl", "fileinfo", "gd", "gd2", "intl", "mbstring", "exif", "openssl", "pdo_mysql", "pdo_pgsql",
    "pdo_sqlite", "sqlite3", "mysqli", "pgsql", "sodium", "zip", "bcmath", "gmp", "sockets",
];

/// Creates php.ini from php.ini-development with sensible dev defaults.
pub fn configure_ini(paths: &Paths, dir: &Path, version: &str) -> Result<()> {
    let ini = dir.join("php.ini");
    if ini.exists() {
        return Ok(());
    }
    let template = std::fs::read_to_string(dir.join("php.ini-development"))
        .context("php.ini-development not found in PHP package")?;
    let minor = util::minor_of(version);
    let err_log = fwd(&paths.logs().join(format!("php{minor}-errors.log")));
    let mut out = String::with_capacity(template.len() + 1024);
    for line in template.lines() {
        let t = line.trim();
        let replaced = if let Some(ext) = t.strip_prefix(";extension=") {
            if DEFAULT_EXTENSIONS.contains(&ext.trim()) {
                Some(format!("extension={}", ext.trim()))
            } else {
                None
            }
        } else if t.starts_with("; extension_dir = \"ext\"") || t.starts_with(";extension_dir = \"ext\"") {
            Some(format!("extension_dir = \"{}\"", fwd(&dir.join("ext"))))
        } else if t.starts_with("memory_limit") {
            Some("memory_limit = 512M".into())
        } else if t.starts_with("upload_max_filesize") {
            Some("upload_max_filesize = 512M".into())
        } else if t.starts_with("post_max_size") {
            Some("post_max_size = 512M".into())
        } else if t.starts_with("max_execution_time") {
            Some("max_execution_time = 300".into())
        } else if t.starts_with(";error_log = php_errors.log") {
            Some(format!("error_log = \"{err_log}\""))
        } else if t == "SMTP = localhost" {
            Some("SMTP = 127.0.0.1".into())
        } else if t == "smtp_port = 25" {
            let cfg = Config::load(paths);
            Some(format!("smtp_port = {}", cfg.mail.port))
        } else if t.starts_with(";date.timezone") {
            Some("date.timezone = UTC".into())
        } else {
            None
        };
        out.push_str(replaced.as_deref().unwrap_or(line));
        out.push_str("\r\n");
    }
    std::fs::write(&ini, out)?;
    Ok(())
}

pub fn extensions(dir: &Path) -> Result<Vec<PhpExtension>> {
    let ini = std::fs::read_to_string(dir.join("php.ini")).context("php.ini not found")?;
    let mut exts: Vec<PhpExtension> = vec![];
    let ext_dir = dir.join("ext");
    if let Ok(rd) = std::fs::read_dir(&ext_dir) {
        for e in rd.filter_map(|e| e.ok()) {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(n) = name.strip_prefix("php_").and_then(|n| n.strip_suffix(".dll")) {
                let zend = n == "opcache" || n.starts_with("xdebug");
                exts.push(PhpExtension { name: n.to_string(), enabled: false, zend });
            }
        }
    }
    for line in ini.lines() {
        let t = line.trim();
        let val = t
            .strip_prefix("extension=")
            .or_else(|| t.strip_prefix("zend_extension="))
            .or_else(|| t.strip_prefix("extension ="))
            .or_else(|| t.strip_prefix("zend_extension ="));
        if let Some(v) = val {
            let n = normalize_ext(v);
            if let Some(e) = exts.iter_mut().find(|e| e.name == n) {
                e.enabled = true;
            }
        }
    }
    exts.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(exts)
}

fn normalize_ext(v: &str) -> String {
    let v = v.trim().trim_matches('"');
    let v = v.rsplit(['/', '\\']).next().unwrap_or(v);
    v.trim_start_matches("php_").trim_end_matches(".dll").to_string()
}

pub fn set_extension(dir: &Path, name: &str, enabled: bool) -> Result<()> {
    let ini_path = dir.join("php.ini");
    let ini = std::fs::read_to_string(&ini_path)?;
    let zend = name == "opcache" || name.starts_with("xdebug");
    let key = if zend { "zend_extension" } else { "extension" };
    let mut found = false;
    let mut out = String::with_capacity(ini.len() + 64);
    for line in ini.lines() {
        let t = line.trim();
        let commented = t.starts_with(';');
        let body = t.trim_start_matches(';').trim();
        let is_ext = body
            .strip_prefix(&format!("{key}="))
            .or_else(|| body.strip_prefix(&format!("{key} =")))
            .map(normalize_ext)
            .map(|n| n == name)
            .unwrap_or(false);
        if is_ext && !found {
            found = true;
            if enabled {
                out.push_str(&format!("{key}={name}"));
            } else if commented {
                out.push_str(line);
            } else {
                out.push(';');
                out.push_str(t);
            }
        } else if is_ext && !commented && !enabled {
            out.push(';');
            out.push_str(t);
        } else {
            out.push_str(line);
        }
        out.push_str("\r\n");
    }
    if !found && enabled {
        out.push_str(&format!("{key}={name}\r\n"));
    }
    std::fs::write(&ini_path, out)?;
    Ok(())
}

/// php.ini key lookup/update used for quick settings (memory_limit, etc.).
pub fn ini_get(dir: &Path, key: &str) -> Option<String> {
    let ini = std::fs::read_to_string(dir.join("php.ini")).ok()?;
    ini.lines().find_map(|l| {
        let t = l.trim();
        let (k, v) = t.split_once('=')?;
        (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
    })
}

pub fn ini_set(dir: &Path, key: &str, value: &str) -> Result<()> {
    let path = dir.join("php.ini");
    let ini = std::fs::read_to_string(&path)?;
    let mut found = false;
    let mut out = String::new();
    for l in ini.lines() {
        let t = l.trim().trim_start_matches(';').trim();
        if !found && t.split_once('=').map(|(k, _)| k.trim() == key).unwrap_or(false) {
            out.push_str(&format!("{key} = {value}"));
            found = true;
        } else {
            out.push_str(l);
        }
        out.push_str("\r\n");
    }
    if !found {
        out.push_str(&format!("{key} = {value}\r\n"));
    }
    std::fs::write(path, out)?;
    Ok(())
}

pub fn php_exe(dir: &Path) -> PathBuf {
    dir.join(exe("php"))
}

pub fn php_cgi_exe(dir: &Path) -> Result<PathBuf> {
    let p = dir.join(exe("php-cgi"));
    if p.exists() {
        Ok(p)
    } else {
        Err(anyhow!("php-cgi not found in {}", dir.display()))
    }
}

pub async fn install_composer(client: &reqwest::Client, paths: &Paths, progress: ProgressFn) -> Result<()> {
    download::download(
        client,
        "https://getcomposer.org/download/latest-stable/composer.phar",
        &paths.composer_phar(),
        progress,
    )
    .await
}
