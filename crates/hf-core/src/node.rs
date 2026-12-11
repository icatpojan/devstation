//! Node.js version management (official zip builds).

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::download::{self, ProgressFn};
use crate::paths::Paths;
use crate::platform::exe;
use crate::util;

#[derive(Deserialize)]
struct IndexEntry {
    version: String,
    #[serde(default)]
    lts: serde_json::Value,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    date: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct NodeRelease {
    pub version: String,
    pub major: String,
    pub lts: Option<String>,
    pub date: String,
    pub installed: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct NodeInstall {
    pub version: String,
    pub major: String,
    pub path: String,
    pub is_default: bool,
}

fn dist_file() -> &'static str {
    if cfg!(windows) {
        "win-x64-zip"
    } else if cfg!(target_os = "macos") {
        "osx-arm64-tar"
    } else {
        "linux-x64"
    }
}

/// Latest release of every major >= 16.
pub async fn available(client: &reqwest::Client, paths: &Paths) -> Result<Vec<NodeRelease>> {
    let index: Vec<IndexEntry> = client
        .get("https://nodejs.org/dist/index.json")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
        .context("cannot parse Node.js index")?;
    let inst = installed_versions(paths);
    let mut out: Vec<NodeRelease> = vec![];
    for e in index {
        if !e.files.iter().any(|f| f == dist_file()) {
            continue;
        }
        let v = e.version.trim_start_matches('v').to_string();
        let major = util::major_of(&v);
        if major.parse::<u32>().unwrap_or(0) < 16 || out.iter().any(|r| r.major == major) {
            continue;
        }
        out.push(NodeRelease {
            installed: inst.contains(&v),
            lts: e.lts.as_str().map(|s| s.to_string()),
            date: e.date,
            major,
            version: v,
        });
    }
    out.sort_by(|a, b| util::version_cmp(&b.version, &a.version));
    Ok(out)
}

pub fn installed_versions(paths: &Paths) -> Vec<String> {
    util::list_version_dirs(&paths.node_root())
        .into_iter()
        .filter(|v| paths.node_dir(v).join(exe("node")).exists())
        .collect()
}

pub fn resolve(paths: &Paths, spec: &str) -> Option<(String, PathBuf)> {
    let v = util::best_match(&installed_versions(paths), spec)?;
    Some((v.clone(), paths.node_dir(&v)))
}

pub fn default_version(paths: &Paths, cfg: &Config) -> Option<String> {
    let inst = installed_versions(paths);
    if let Some(d) = &cfg.default_node {
        if let Some(v) = util::best_match(&inst, d) {
            return Some(v);
        }
    }
    inst.first().cloned()
}

pub fn list(paths: &Paths, cfg: &Config) -> Vec<NodeInstall> {
    let def = default_version(paths, cfg);
    installed_versions(paths)
        .into_iter()
        .map(|v| NodeInstall {
            is_default: def.as_deref() == Some(v.as_str()),
            major: util::major_of(&v),
            path: paths.node_dir(&v).to_string_lossy().to_string(),
            version: v,
        })
        .collect()
}

pub async fn install(client: &reqwest::Client, paths: &Paths, version: &str, progress: ProgressFn) -> Result<()> {
    if !cfg!(windows) {
        bail!("Node.js installation is currently implemented for Windows only");
    }
    let url = format!("https://nodejs.org/dist/v{version}/node-v{version}-win-x64.zip");
    let archive = paths.downloads().join(format!("node-v{version}-win-x64.zip"));
    download::install_archive(client, &url, &archive, &paths.node_dir(version), progress).await
}

pub fn uninstall(paths: &Paths, version: &str) -> Result<()> {
    let dir = paths.node_dir(version);
    if !dir.exists() {
        bail!("Node {version} is not installed");
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
