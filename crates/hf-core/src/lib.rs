//! DevStation core library.
//!
//! Everything that does real work lives here so it can be shared by the
//! desktop app (`src-tauri`) and the command line shim (`hf`).

pub mod catalog;
pub mod certs;
pub mod config;
pub mod download;
pub mod hosts;
pub mod logs;
pub mod mail;
pub mod node;
pub mod paths;
pub mod php;
pub mod platform;
pub mod process;
pub mod resolver;
pub mod services;
pub mod shims;
pub mod sites;
pub mod tasks;
pub mod util;
pub mod web;

use std::future::Future;
use std::sync::{Arc, Mutex};

use anyhow::Result;

pub use config::Config;
pub use paths::Paths;

/// Shared application state used by the desktop app.
pub struct Core {
    pub paths: Paths,
    config_lock: Mutex<()>,
    pub supervisor: Arc<process::Supervisor>,
    pub tasks: Arc<tasks::Tasks>,
    pub mail: Arc<mail::MailStore>,
    pub http: reqwest::Client,
}

impl Core {
    pub fn new() -> Result<Arc<Self>> {
        let paths = Paths::new();
        paths.ensure()?;
        let http = reqwest::Client::builder()
            .user_agent(concat!("DevStation/", env!("CARGO_PKG_VERSION")))
            .build()?;
        let mail = Arc::new(mail::MailStore::open(paths.mail_dir())?);
        Ok(Arc::new(Self {
            paths,
            config_lock: Mutex::new(()),
            supervisor: Arc::new(process::Supervisor::default()),
            tasks: Arc::new(tasks::Tasks::default()),
            mail,
            http,
        }))
    }

    /// Reads the current configuration from disk (the CLI may have changed it).
    pub fn config(&self) -> Config {
        Config::load(&self.paths)
    }

    /// Atomically mutates and persists the configuration.
    pub fn update_config<F: FnOnce(&mut Config)>(&self, f: F) -> Result<Config> {
        let _guard = self.config_lock.lock().unwrap();
        let mut cfg = Config::load(&self.paths);
        f(&mut cfg);
        cfg.save(&self.paths)?;
        Ok(cfg)
    }

    /// Runs a long operation in the background and tracks it as a task.
    /// Rejects duplicate concurrent tasks with the same `key`.
    pub fn spawn_task<F, Fut>(self: &Arc<Self>, key: impl Into<String>, title: impl Into<String>, f: F) -> Result<String>
    where
        F: FnOnce(Arc<Core>, tasks::TaskHandle) -> Fut + Send + 'static,
        Fut: Future<Output = Result<String>> + Send + 'static,
    {
        let handle = self.tasks.create(key.into(), title.into())?;
        let id = handle.id.clone();
        let core = self.clone();
        tokio::spawn(async move {
            match f(core, handle.clone()).await {
                Ok(msg) => handle.done(msg),
                Err(e) => handle.fail(format!("{e:#}")),
            }
        });
        Ok(id)
    }

    /// Starts or stops the built-in SMTP Mail Catcher according to config.
    pub fn mail_sync(&self) {
        let cfg = self.config();
        let target = cfg.mail.enabled.then(|| format!("127.0.0.1:{}", cfg.mail.port));
        let current = self.mail.running.read().unwrap().clone();
        if current == target {
            return;
        }
        mail::stop_smtp(&self.mail);
        if cfg.mail.enabled {
            let store = self.mail.clone();
            let port = cfg.mail.port;
            tokio::spawn(async move {
                if let Err(e) = mail::run_smtp(store, port).await {
                    eprintln!("mail catcher stopped: {e:#}");
                }
            });
        }
    }

    /// Startup routine: shims, mail catcher, autostart services.
    pub async fn startup(self: &Arc<Self>) {
        if let Err(e) = shims::install(&self.paths) {
            eprintln!("shim install failed: {e:#}");
        }
        self.mail_sync();
        let cfg = self.config();
        for (id, s) in cfg.services.iter() {
            if s.autostart {
                if let Err(e) = self.service_start(id).await {
                    eprintln!("autostart {id} failed: {e:#}");
                }
            }
        }
        if cfg.autostart_web {
            if let Err(e) = self.web_start().await {
                eprintln!("autostart web failed: {e:#}");
            }
        }
    }

    pub async fn shutdown(&self) {
        self.supervisor.stop_all().await;
    }
}
