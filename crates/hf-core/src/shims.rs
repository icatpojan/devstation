//! Command shims (`php`, `composer`, `node`, …) placed in `~/.herdforme/bin`.
//! Each shim delegates to `hf exec <tool>` which picks the right version.

use anyhow::Result;
use serde::Serialize;

use crate::paths::Paths;
use crate::platform;

pub const TOOLS: &[&str] = &[
    "php", "composer", "node", "npm", "npx", "corepack", "mysql", "mysqldump", "mysqladmin", "mariadb", "mariadb-dump",
    "psql", "pg_dump", "pg_restore", "redis-cli",
];

#[derive(Serialize, Clone, Debug)]
pub struct ToolsStatus {
    pub bin_dir: String,
    pub on_path: bool,
    pub hf_installed: bool,
    pub composer_installed: bool,
    pub shims: Vec<String>,
}

/// Writes shim scripts and copies `hf` next to them (if found beside the app).
pub fn install(paths: &Paths) -> Result<()> {
    let bin = paths.bin();
    std::fs::create_dir_all(&bin)?;
    if let Ok(me) = std::env::current_exe() {
        if let Some(dir) = me.parent() {
            let src = dir.join(platform::exe("hf"));
            let dst = bin.join(platform::exe("hf"));
            if src.exists() && src != dst {
                let newer = match (std::fs::metadata(&src), std::fs::metadata(&dst)) {
                    (Ok(a), Ok(b)) => a.modified().ok() > b.modified().ok() || a.len() != b.len(),
                    (Ok(_), Err(_)) => true,
                    _ => false,
                };
                if newer {
                    let _ = std::fs::copy(&src, &dst);
                }
            }
        }
    }
    for t in TOOLS {
        if cfg!(windows) {
            let content = format!("@echo off\r\n\"%~dp0hf.exe\" exec {t} %*\r\n");
            let p = bin.join(format!("{t}.cmd"));
            if std::fs::read_to_string(&p).ok().as_deref() != Some(content.as_str()) {
                std::fs::write(p, content)?;
            }
        } else {
            let p = bin.join(t);
            std::fs::write(&p, format!("#!/bin/sh\nexec \"$(dirname \"$0\")/hf\" exec {t} \"$@\"\n"))?;
        }
    }
    Ok(())
}

pub fn status(paths: &Paths) -> ToolsStatus {
    let bin = paths.bin();
    ToolsStatus {
        bin_dir: bin.to_string_lossy().to_string(),
        on_path: user_path_contains(&bin.to_string_lossy()),
        hf_installed: bin.join(platform::exe("hf")).exists(),
        composer_installed: paths.composer_phar().exists(),
        shims: TOOLS.iter().map(|s| s.to_string()).collect(),
    }
}

fn user_path() -> String {
    if cfg!(windows) {
        let (_, out) = platform::powershell("[Environment]::GetEnvironmentVariable('Path','User')");
        out.trim().to_string()
    } else {
        std::env::var("PATH").unwrap_or_default()
    }
}

fn user_path_contains(dir: &str) -> bool {
    let sep = if cfg!(windows) { ';' } else { ':' };
    user_path()
        .split(sep)
        .any(|p| p.trim_end_matches(['\\', '/']).eq_ignore_ascii_case(dir.trim_end_matches(['\\', '/'])))
}

/// Prepends the shim directory to the user's PATH (Windows, no admin needed).
pub fn add_to_path(paths: &Paths) -> Result<()> {
    let bin = paths.bin().to_string_lossy().to_string();
    if user_path_contains(&bin) {
        return Ok(());
    }
    if !cfg!(windows) {
        anyhow::bail!("add {bin} to your shell PATH manually");
    }
    let script = format!(
        "$p = [Environment]::GetEnvironmentVariable('Path','User'); \
         if (-not $p) {{ $p = '' }}; \
         [Environment]::SetEnvironmentVariable('Path', '{}' + ';' + $p, 'User')",
        bin.replace('\'', "''")
    );
    let (ok, out) = platform::powershell(&script);
    if !ok {
        anyhow::bail!("failed to update PATH: {out}");
    }
    Ok(())
}
