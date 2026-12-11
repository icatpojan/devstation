//! Resolves which runtime binary a command should use for a directory.
//!
//! Order: version files in the project (`.php-version`, `.node-version`,
//! `.nvmrc`) → per-site setting → global default.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Result};

use crate::config::Config;
use crate::paths::Paths;
use crate::platform::exe;
use crate::{node, php, services, sites, util};

pub struct Resolved {
    pub program: PathBuf,
    pub prefix_args: Vec<String>,
    /// Directories to prepend to PATH for the child process.
    pub path_dirs: Vec<PathBuf>,
}

fn find_version_file(start: &Path, names: &[&str]) -> Option<String> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        for n in names {
            if let Ok(s) = std::fs::read_to_string(d.join(n)) {
                let v = s.lines().next().unwrap_or("").trim().to_string();
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
        dir = d.parent();
    }
    None
}

fn site_for(paths: &Paths, cfg: &Config, cwd: &Path) -> Option<sites::Site> {
    sites::list(paths, cfg)
        .into_iter()
        .filter(|s| util::path_eq_prefix(cwd, Path::new(&s.path)))
        .max_by_key(|s| s.path.len())
}

pub fn php_dir(paths: &Paths, cfg: &Config, cwd: &Path) -> Result<(String, PathBuf)> {
    let spec = find_version_file(cwd, &[".php-version"])
        .or_else(|| site_for(paths, cfg, cwd).and_then(|s| s.php))
        .or_else(|| php::default_minor(paths, cfg))
        .ok_or_else(|| anyhow!("no PHP version installed — install one in DevStation"))?;
    php::resolve(paths, &spec).ok_or_else(|| anyhow!("PHP {spec} is requested but not installed"))
}

pub fn node_dir(paths: &Paths, cfg: &Config, cwd: &Path) -> Result<(String, PathBuf)> {
    let spec = find_version_file(cwd, &[".node-version", ".nvmrc"])
        .filter(|s| !s.starts_with("lts") && s != "node")
        .or_else(|| site_for(paths, cfg, cwd).and_then(|s| s.node))
        .or_else(|| node::default_version(paths, cfg))
        .ok_or_else(|| anyhow!("no Node.js version installed — install one in DevStation"))?;
    node::resolve(paths, &spec).ok_or_else(|| anyhow!("Node {spec} is requested but not installed"))
}

/// Resolves a tool name (`php`, `composer`, `node`, `npm`, `npx`, `mysql`, …).
pub fn resolve(paths: &Paths, cfg: &Config, tool: &str, cwd: &Path) -> Result<Resolved> {
    match tool {
        "php" | "php-cgi" => {
            let (_, dir) = php_dir(paths, cfg, cwd)?;
            Ok(Resolved { program: dir.join(exe(tool)), prefix_args: vec![], path_dirs: vec![dir] })
        }
        "composer" => {
            let (_, dir) = php_dir(paths, cfg, cwd)?;
            let phar = paths.composer_phar();
            if !phar.exists() {
                bail!("Composer is not installed — install it from DevStation › Tools");
            }
            Ok(Resolved {
                program: dir.join(exe("php")),
                prefix_args: vec![phar.to_string_lossy().to_string()],
                path_dirs: vec![dir, paths.bin()],
            })
        }
        "node" | "npm" | "npx" | "corepack" | "pnpm" | "yarn" => {
            let (_, dir) = node_dir(paths, cfg, cwd)?;
            let program = if tool == "node" {
                dir.join(exe("node"))
            } else if cfg!(windows) {
                dir.join(format!("{tool}.cmd"))
            } else {
                dir.join("bin").join(tool)
            };
            if !program.exists() {
                bail!("{tool} not found for Node in {} (try `corepack enable`)", dir.display());
            }
            Ok(Resolved { program, prefix_args: vec![], path_dirs: vec![dir] })
        }
        other => {
            // Database/service client tools.
            let catalog = crate::catalog::Catalog::load(paths);
            for svc in &catalog.services {
                let wanted = exe(other);
                if !svc.clients.iter().any(|c| c.eq_ignore_ascii_case(&wanted)) {
                    continue;
                }
                if let Some(v) = services::active_version(paths, cfg, svc) {
                    if let Some(p) = services::service_bin(paths, &svc.id, &v, other) {
                        let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_default();
                        return Ok(Resolved { program: p, prefix_args: vec![], path_dirs: vec![dir] });
                    }
                }
            }
            bail!("unknown tool '{other}' (or its service is not installed)")
        }
    }
}
