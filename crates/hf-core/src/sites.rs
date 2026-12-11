//! Sites: parked folders (every sub-folder becomes `<name>.<tld>`) and
//! explicitly linked folders.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde::Serialize;

use crate::config::{Config, LinkedSite};
use crate::paths::Paths;
use crate::{node, php};

#[derive(Serialize, Clone, Debug)]
pub struct Site {
    pub name: String,
    pub domain: String,
    pub url: String,
    pub path: String,
    pub web_root: String,
    /// "parked" | "linked"
    pub source: String,
    pub framework: Option<String>,
    /// Effective PHP minor version.
    pub php: Option<String>,
    pub php_isolated: bool,
    pub node: Option<String>,
    pub secured: bool,
    pub proxy: Option<String>,
    pub has_env: bool,
}

pub fn sanitize(name: &str) -> String {
    let mut s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '-' })
        .collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    s.trim_matches('-').to_string()
}

pub fn detect_framework(path: &Path) -> Option<String> {
    let has = |f: &str| path.join(f).exists();
    let composer = std::fs::read_to_string(path.join("composer.json")).unwrap_or_default();
    let package = std::fs::read_to_string(path.join("package.json")).unwrap_or_default();
    let fw = if has("artisan") {
        "Laravel"
    } else if has("wp-config.php") || has("wp-load.php") {
        "WordPress"
    } else if has("bin/console") && composer.contains("symfony") {
        "Symfony"
    } else if has("spark") && composer.contains("codeigniter") {
        "CodeIgniter"
    } else if composer.contains("yiisoft") {
        "Yii"
    } else if package.contains("\"next\"") {
        "Next.js"
    } else if package.contains("\"nuxt\"") {
        "Nuxt"
    } else if package.contains("\"@sveltejs/kit\"") {
        "SvelteKit"
    } else if package.contains("\"vite\"") {
        "Vite"
    } else if has("composer.json") {
        "PHP"
    } else if has("package.json") {
        "Node.js"
    } else if has("index.php") {
        "PHP"
    } else if has("index.html") {
        "Static"
    } else {
        return None;
    };
    Some(fw.to_string())
}

pub fn detect_web_root(path: &Path) -> PathBuf {
    for sub in ["public", "web", "public_html", "www", "htdocs"] {
        let p = path.join(sub);
        if p.is_dir() {
            return p;
        }
    }
    path.to_path_buf()
}

fn build(paths: &Paths, cfg: &Config, name: String, path: PathBuf, source: &str, def_php: &Option<String>) -> Site {
    let s = cfg.site(&name);
    let domain = format!("{name}.{}", cfg.tld);
    let url = if s.secured {
        if cfg.https_port == 443 { format!("https://{domain}") } else { format!("https://{domain}:{}", cfg.https_port) }
    } else if cfg.http_port == 80 {
        format!("http://{domain}")
    } else {
        format!("http://{domain}:{}", cfg.http_port)
    };
    let web_root = match &s.web_root {
        Some(w) if !w.is_empty() => path.join(w),
        _ => detect_web_root(&path),
    };
    let installed_minors = php::installed_minors(paths);
    let php_isolated = s.php.is_some();
    let php = s
        .php
        .clone()
        .filter(|m| installed_minors.iter().any(|(im, _)| im == m))
        .or_else(|| def_php.clone());
    let node = s.node.clone().or_else(|| node::default_version(paths, cfg).map(|v| crate::util::major_of(&v)));
    Site {
        framework: detect_framework(&path),
        has_env: path.join(".env").exists(),
        web_root: web_root.to_string_lossy().to_string(),
        path: path.to_string_lossy().to_string(),
        source: source.into(),
        php,
        php_isolated,
        node,
        secured: s.secured,
        proxy: s.proxy.clone().filter(|p| !p.is_empty()),
        name,
        domain,
        url,
    }
}

pub fn list(paths: &Paths, cfg: &Config) -> Vec<Site> {
    let def_php = php::default_minor(paths, cfg);
    let mut out: Vec<Site> = vec![];
    for l in &cfg.linked {
        if Path::new(&l.path).is_dir() {
            out.push(build(paths, cfg, l.name.clone(), PathBuf::from(&l.path), "linked", &def_php));
        }
    }
    for parked in &cfg.parked {
        let Ok(rd) = std::fs::read_dir(parked) else { continue };
        let mut entries: Vec<_> = rd.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let raw = e.file_name().to_string_lossy().to_string();
            if raw.starts_with('.') || raw == "node_modules" {
                continue;
            }
            let name = sanitize(&raw);
            if name.is_empty() || out.iter().any(|s| s.name == name) {
                continue;
            }
            out.push(build(paths, cfg, name, e.path(), "parked", &def_php));
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

pub fn find(paths: &Paths, cfg: &Config, name: &str) -> Result<Site> {
    list(paths, cfg)
        .into_iter()
        .find(|s| s.name == name)
        .ok_or_else(|| anyhow::anyhow!("site '{name}' not found"))
}

pub fn park(cfg: &mut Config, dir: &str) -> Result<()> {
    if !Path::new(dir).is_dir() {
        bail!("{dir} is not a directory");
    }
    if !cfg.parked.iter().any(|p| p.eq_ignore_ascii_case(dir)) {
        cfg.parked.push(dir.to_string());
    }
    Ok(())
}

pub fn link(cfg: &mut Config, dir: &str, name: Option<&str>) -> Result<String> {
    let p = Path::new(dir);
    if !p.is_dir() {
        bail!("{dir} is not a directory");
    }
    let name = sanitize(name.filter(|n| !n.is_empty()).unwrap_or_else(|| {
        p.file_name().and_then(|n| n.to_str()).unwrap_or("site")
    }));
    if name.is_empty() {
        bail!("invalid site name");
    }
    cfg.linked.retain(|l| l.name != name);
    cfg.linked.push(LinkedSite { name: name.clone(), path: dir.to_string() });
    Ok(name)
}

/// Creates a new project folder inside the first parked directory.
pub fn create_project_dir(cfg: &Config, name: &str) -> Result<PathBuf> {
    let parent = cfg
        .parked
        .first()
        .ok_or_else(|| anyhow::anyhow!("park a folder first (e.g. C:\\Users\\you\\Sites)"))?;
    let dir = Path::new(parent).join(sanitize(name));
    if dir.exists() {
        bail!("{} already exists", dir.display());
    }
    Ok(dir)
}
