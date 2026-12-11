use std::path::PathBuf;

use anyhow::Result;

/// Directory layout of the DevStation home (default `~/.devstation`, with
/// automatic fallback to `~/.herdforme` if it already exists).
#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
}

impl Default for Paths {
    fn default() -> Self {
        Self::new()
    }
}

impl Paths {
    pub fn new() -> Self {
        let root = std::env::var_os("DEVSTATION_HOME")
            .or_else(|| std::env::var_os("HERDFORME_HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
                let dev = home.join(".devstation");
                let legacy = home.join(".herdforme");
                if !dev.exists() && legacy.exists() {
                    legacy
                } else {
                    dev
                }
            });
        Self { root }
    }

    pub fn bin(&self) -> PathBuf {
        self.root.join("bin")
    }
    pub fn php_root(&self) -> PathBuf {
        self.root.join("php")
    }
    pub fn php_dir(&self, version: &str) -> PathBuf {
        self.php_root().join(version)
    }
    pub fn node_root(&self) -> PathBuf {
        self.root.join("node")
    }
    pub fn node_dir(&self, version: &str) -> PathBuf {
        self.node_root().join(version)
    }
    pub fn services_root(&self) -> PathBuf {
        self.root.join("services")
    }
    pub fn service_dir(&self, id: &str, version: &str) -> PathBuf {
        self.services_root().join(id).join(version)
    }
    pub fn data_root(&self) -> PathBuf {
        self.root.join("data")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn certs(&self) -> PathBuf {
        self.root.join("certs")
    }
    pub fn nginx_prefix(&self) -> PathBuf {
        self.root.join("nginx")
    }
    pub fn run(&self) -> PathBuf {
        self.root.join("run")
    }
    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }
    pub fn mail_dir(&self) -> PathBuf {
        self.root.join("mail")
    }
    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }
    pub fn catalog_file(&self) -> PathBuf {
        self.root.join("catalog.json")
    }
    pub fn composer_phar(&self) -> PathBuf {
        self.bin().join("composer.phar")
    }

    pub fn ensure(&self) -> Result<()> {
        for d in [
            self.root.clone(),
            self.bin(),
            self.php_root(),
            self.node_root(),
            self.services_root(),
            self.data_root(),
            self.logs(),
            self.certs(),
            self.nginx_prefix(),
            self.nginx_prefix().join("logs"),
            self.nginx_prefix().join("temp"),
            self.run(),
            self.downloads(),
            self.mail_dir(),
        ] {
            std::fs::create_dir_all(&d)?;
        }
        Ok(())
    }
}
