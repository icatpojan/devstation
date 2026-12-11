use std::collections::BTreeMap;

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::paths::Paths;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct LinkedSite {
    pub name: String,
    pub path: String,
}

/// Per-site overrides.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct SiteSettings {
    /// PHP minor version (e.g. "8.3"); `None` = global default.
    pub php: Option<String>,
    /// Node major/version (e.g. "22"); `None` = global default.
    pub node: Option<String>,
    /// Serve over HTTPS with a locally trusted certificate.
    pub secured: bool,
    /// Reverse-proxy to this URL instead of serving files (e.g. a Vite/Next dev server).
    pub proxy: Option<String>,
    /// Web root relative to the project folder; auto-detected when `None`.
    pub web_root: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ServiceSettings {
    pub version: Option<String>,
    pub port: u16,
    pub autostart: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct MailSettings {
    pub enabled: bool,
    pub port: u16,
}

impl Default for MailSettings {
    fn default() -> Self {
        Self { enabled: true, port: 2525 }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub tld: String,
    pub http_port: u16,
    pub https_port: u16,
    pub default_php: Option<String>,
    pub default_node: Option<String>,
    pub nginx_version: Option<String>,
    pub parked: Vec<String>,
    pub linked: Vec<LinkedSite>,
    pub sites: BTreeMap<String, SiteSettings>,
    pub services: BTreeMap<String, ServiceSettings>,
    pub mail: MailSettings,
    pub php_workers: u8,
    pub manage_hosts: bool,
    pub autostart_web: bool,
    pub editor: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tld: "test".into(),
            http_port: 80,
            https_port: 443,
            default_php: None,
            default_node: None,
            nginx_version: None,
            parked: vec![],
            linked: vec![],
            sites: BTreeMap::new(),
            services: BTreeMap::new(),
            mail: MailSettings::default(),
            php_workers: 4,
            manage_hosts: true,
            autostart_web: false,
            editor: "code".into(),
        }
    }
}

impl Config {
    pub fn load(paths: &Paths) -> Self {
        std::fs::read_to_string(paths.config_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &Paths) -> Result<()> {
        let file = paths.config_file();
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, &file)?;
        Ok(())
    }

    pub fn site(&self, name: &str) -> SiteSettings {
        self.sites.get(name).cloned().unwrap_or_default()
    }
}
