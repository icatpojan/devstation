//! Database / cache / search services: install, initialize, start, stop.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;

use crate::catalog::{Catalog, CatalogService};
use crate::config::Config;
use crate::download::{self, find_file};
use crate::paths::Paths;
use crate::platform;
use crate::process::ProcSpec;
use crate::tasks::TaskHandle;
use crate::util::{self, fwd};
use crate::Core;

#[derive(Serialize, Clone, Debug)]
pub struct ServiceInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub available: Vec<String>,
    pub installed: Vec<String>,
    pub version: Option<String>,
    pub port: u16,
    pub autostart: bool,
    pub running: bool,
    pub pid: Option<u32>,
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_exit: Option<String>,
    pub config_path: Option<String>,
    pub log_path: String,
    pub data_path: Option<String>,
    pub connection: Option<String>,
}

pub fn installed_versions(paths: &Paths, svc: &CatalogService) -> Vec<String> {
    util::list_version_dirs(&paths.services_root().join(&svc.id))
        .into_iter()
        .filter(|v| find_file(&paths.service_dir(&svc.id, v), &svc.binary).is_some())
        .collect()
}

pub fn active_version(paths: &Paths, cfg: &Config, svc: &CatalogService) -> Option<String> {
    let inst = installed_versions(paths, svc);
    if let Some(v) = cfg.services.get(&svc.id).and_then(|s| s.version.clone()) {
        if inst.contains(&v) {
            return Some(v);
        }
    }
    inst.first().cloned()
}

pub fn port_of(cfg: &Config, svc: &CatalogService) -> u16 {
    cfg.services
        .get(&svc.id)
        .map(|s| s.port)
        .filter(|p| *p > 0)
        .unwrap_or(svc.default_port)
}

pub fn data_dir(paths: &Paths, id: &str, version: &str) -> PathBuf {
    paths.data_root().join(format!("{id}-{}", util::minor_of(version)))
}

pub fn config_path(paths: &Paths, id: &str, version: &str) -> Option<PathBuf> {
    let d = data_dir(paths, id, version);
    Some(match id {
        "mysql" | "mariadb" => d.join("my.ini"),
        "postgres" => d.join("data").join("postgresql.conf"),
        "redis" => d.join("redis.conf"),
        "mongodb" => d.join("mongod.cfg"),
        "meilisearch" => d.join("config.toml"),
        _ => return None,
    })
}

pub fn log_path(paths: &Paths, id: &str) -> PathBuf {
    paths.logs().join(format!("{id}.log"))
}

fn connection(id: &str, port: u16) -> Option<String> {
    Some(match id {
        "mysql" | "mariadb" => format!("mysql://root@127.0.0.1:{port} (no password)"),
        "postgres" => format!("postgresql://postgres@127.0.0.1:{port}/postgres"),
        "redis" => format!("redis://127.0.0.1:{port}"),
        "mongodb" => format!("mongodb://127.0.0.1:{port}"),
        "meilisearch" => format!("http://127.0.0.1:{port}"),
        _ => return None,
    })
}

/// Locates an executable of a service install (e.g. `mysqladmin.exe`).
pub fn service_bin(paths: &Paths, id: &str, version: &str, name: &str) -> Option<PathBuf> {
    find_file(&paths.service_dir(id, version), &platform::exe(name.trim_end_matches(".exe")))
}

fn write_if_missing(path: &Path, content: &str) -> Result<()> {
    if !path.exists() {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(path, content)?;
    }
    Ok(())
}

async fn run_init(program: &Path, args: &[String], cwd: Option<&Path>) -> Result<()> {
    let mut c = tokio::process::Command::new(program);
    c.args(args);
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    #[cfg(windows)]
    c.creation_flags(0x0800_0000);
    let out = c.output().await.with_context(|| format!("failed to run {}", program.display()))?;
    if !out.status.success() {
        bail!(
            "{} failed:\n{}{}",
            program.file_name().unwrap_or_default().to_string_lossy(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    Ok(())
}

impl Core {
    pub fn catalog(&self) -> Catalog {
        Catalog::load(&self.paths)
    }

    fn svc(&self, id: &str) -> Result<CatalogService> {
        self.catalog().service(id).cloned().ok_or_else(|| anyhow!("unknown service '{id}'"))
    }

    pub fn services_list(&self) -> Vec<ServiceInfo> {
        let cfg = self.config();
        self.catalog()
            .services
            .iter()
            .filter(|s| s.category != "webserver")
            .map(|s| self.service_info(&cfg, s))
            .collect()
    }

    pub fn service_info(&self, cfg: &Config, s: &CatalogService) -> ServiceInfo {
        let version = active_version(&self.paths, cfg, s);
        let port = port_of(cfg, s);
        let st = self.supervisor.status(&s.id);
        ServiceInfo {
            id: s.id.clone(),
            name: s.name.clone(),
            category: s.category.clone(),
            available: s.versions.iter().map(|v| v.version.clone()).collect(),
            installed: installed_versions(&self.paths, s),
            config_path: version
                .as_ref()
                .and_then(|v| config_path(&self.paths, &s.id, v))
                .map(|p| p.to_string_lossy().to_string()),
            data_path: version.as_ref().map(|v| data_dir(&self.paths, &s.id, v).to_string_lossy().to_string()),
            log_path: log_path(&self.paths, &s.id).to_string_lossy().to_string(),
            autostart: cfg.services.get(&s.id).map(|x| x.autostart).unwrap_or(false),
            running: st.as_ref().map(|x| x.running).unwrap_or(false),
            pid: st.as_ref().and_then(|x| x.pid),
            started_at: st.as_ref().and_then(|x| x.started_at),
            last_exit: st.and_then(|x| x.last_exit),
            connection: connection(&s.id, port),
            version,
            port,
        }
    }

    pub async fn service_install(self: &Arc<Self>, id: &str, version: &str, task: &TaskHandle) -> Result<()> {
        let svc = self.svc(id)?;
        let entry = svc
            .versions
            .iter()
            .find(|v| v.version == version)
            .ok_or_else(|| anyhow!("{} {version} is not in the catalog", svc.name))?;
        let target = self.paths.service_dir(id, version);
        let progress = task.download_reporter(format!("{} {version}", svc.name));
        if entry.url.to_lowercase().ends_with(".exe") {
            std::fs::create_dir_all(&target)?;
            download::download(&self.http, &entry.url, &target.join(&svc.binary), progress).await?;
        } else {
            let archive = self.paths.downloads().join(format!("{id}-{version}.zip"));
            download::install_archive(&self.http, &entry.url, &archive, &target, progress).await?;
        }
        if find_file(&target, &svc.binary).is_none() {
            bail!("{} not found after extracting {}", svc.binary, entry.url);
        }
        if svc.category != "webserver" {
            task.progress(None, format!("Initializing {} {version}…", svc.name));
            self.service_init(&svc, version).await?;
        }
        // First installed version becomes active.
        self.update_config(|c| {
            let s = c.services.entry(id.to_string()).or_default();
            if s.version.is_none() {
                s.version = Some(version.to_string());
            }
            if s.port == 0 {
                s.port = svc.default_port;
            }
        })?;
        Ok(())
    }

    pub fn service_uninstall(&self, id: &str, version: &str, delete_data: bool) -> Result<()> {
        let cfg = self.config();
        let svc = self.svc(id)?;
        if self.supervisor.is_running(id) && active_version(&self.paths, &cfg, &svc).as_deref() == Some(version) {
            bail!("stop {} before uninstalling", svc.name);
        }
        std::fs::remove_dir_all(self.paths.service_dir(id, version))?;
        if delete_data {
            let _ = std::fs::remove_dir_all(data_dir(&self.paths, id, version));
        }
        self.update_config(|c| {
            if let Some(s) = c.services.get_mut(id) {
                if s.version.as_deref() == Some(version) {
                    s.version = None;
                }
            }
        })?;
        Ok(())
    }

    /// Creates data directories and default config files (idempotent).
    pub async fn service_init(&self, svc: &CatalogService, version: &str) -> Result<()> {
        let id = svc.id.as_str();
        let install = self.paths.service_dir(id, version);
        let data = data_dir(&self.paths, id, version);
        std::fs::create_dir_all(&data)?;
        let bin = |n: &str| {
            service_bin(&self.paths, id, version, n).ok_or_else(|| anyhow!("{n} not found in {}", install.display()))
        };
        match id {
            "mysql" | "mariadb" => {
                let datadir = data.join("data");
                if !datadir.exists() {
                    if id == "mysql" {
                        let mysqld = bin("mysqld")?;
                        let basedir = mysqld.parent().and_then(|p| p.parent()).unwrap_or(&install).to_path_buf();
                        run_init(
                            &mysqld,
                            &[
                                "--initialize-insecure".into(),
                                format!("--basedir={}", fwd(&basedir)),
                                format!("--datadir={}", fwd(&datadir)),
                                "--console".into(),
                            ],
                            None,
                        )
                        .await?;
                    } else {
                        let tool = bin("mariadb-install-db").or_else(|_| bin("mysql_install_db"))?;
                        run_init(&tool, &[format!("--datadir={}", datadir.display())], None).await?;
                    }
                }
                write_if_missing(
                    &data.join("my.ini"),
                    &format!(
                        "# {name} configuration managed by DevStation.\r\n# port, basedir and datadir are passed on the command line.\r\n\
                         [mysqld]\r\nbind-address=127.0.0.1\r\ncharacter-set-server=utf8mb4\r\ncollation-server=utf8mb4_unicode_ci\r\n\
                         max_allowed_packet=256M\r\ninnodb_buffer_pool_size=256M\r\n\r\n[client]\r\ndefault-character-set=utf8mb4\r\n",
                        name = svc.name
                    ),
                )?;
            }
            "postgres" => {
                let datadir = data.join("data");
                if !datadir.join("PG_VERSION").exists() {
                    let initdb = bin("initdb")?;
                    run_init(
                        &initdb,
                        &[
                            "-D".into(),
                            datadir.to_string_lossy().to_string(),
                            "-U".into(),
                            "postgres".into(),
                            "-A".into(),
                            "trust".into(),
                            "-E".into(),
                            "UTF8".into(),
                            "--no-locale".into(),
                        ],
                        None,
                    )
                    .await?;
                }
            }
            "redis" => write_if_missing(
                &data.join("redis.conf"),
                "# Redis configuration managed by DevStation (port is passed on the command line).\nbind 127.0.0.1\ndir ./\nsave 900 1\nsave 300 10\nappendonly no\n",
            )?,
            "mongodb" => {
                std::fs::create_dir_all(data.join("db"))?;
                write_if_missing(
                    &data.join("mongod.cfg"),
                    "# MongoDB configuration (YAML). dbPath, port and bindIp are managed by DevStation.\nsystemLog:\n  verbosity: 0\n",
                )?;
            }
            "meilisearch" => write_if_missing(
                &data.join("config.toml"),
                "# Meilisearch configuration. db_path and http_addr are managed by DevStation.\n# master_key = \"change-me\"\n",
            )?,
            _ => {}
        }
        Ok(())
    }

    fn service_spec(&self, svc: &CatalogService, version: &str, port: u16) -> Result<ProcSpec> {
        let id = svc.id.as_str();
        let data = data_dir(&self.paths, id, version);
        let bin = |n: &str| {
            service_bin(&self.paths, id, version, n).ok_or_else(|| anyhow!("{n} not found for {} {version}", svc.name))
        };
        let main = find_file(&self.paths.service_dir(id, version), &svc.binary)
            .ok_or_else(|| anyhow!("{} not found", svc.binary))?;
        let p = port.to_string();
        let mut spec = ProcSpec {
            id: id.to_string(),
            program: main.clone(),
            args: vec![],
            cwd: Some(data.clone()),
            env: vec![],
            log_file: log_path(&self.paths, id),
            restart: false,
            stop_cmd: None,
        };
        match id {
            "mysql" | "mariadb" => {
                let basedir = main.parent().and_then(|p| p.parent()).map(fwd).unwrap_or_default();
                spec.args = vec![
                    format!("--defaults-file={}", fwd(&data.join("my.ini"))),
                    format!("--basedir={basedir}"),
                    format!("--datadir={}", fwd(&data.join("data"))),
                    format!("--port={p}"),
                    "--console".into(),
                ];
                let admin = if id == "mysql" { bin("mysqladmin") } else { bin("mariadb-admin").or_else(|_| bin("mysqladmin")) };
                if let Ok(admin) = admin {
                    spec.stop_cmd = Some((
                        admin,
                        vec!["-uroot".into(), "-h127.0.0.1".into(), format!("--port={p}"), "shutdown".into()],
                    ));
                }
            }
            "postgres" => {
                let datadir = data.join("data").to_string_lossy().to_string();
                spec.args = vec!["-D".into(), datadir.clone(), "-p".into(), p.clone(), "-h".into(), "127.0.0.1".into()];
                if let Ok(pg_ctl) = bin("pg_ctl") {
                    spec.stop_cmd = Some((pg_ctl, vec!["-D".into(), datadir, "stop".into(), "-m".into(), "fast".into()]));
                }
            }
            "redis" => {
                spec.args = vec!["redis.conf".into(), "--port".into(), p.clone()];
                if let Ok(cli) = bin("redis-cli") {
                    spec.stop_cmd = Some((cli, vec!["-p".into(), p, "shutdown".into()]));
                }
            }
            "mongodb" => {
                spec.args = vec![
                    "--config".into(),
                    "mongod.cfg".into(),
                    "--dbpath".into(),
                    data.join("db").to_string_lossy().to_string(),
                    "--port".into(),
                    p,
                    "--bind_ip".into(),
                    "127.0.0.1".into(),
                ];
            }
            "meilisearch" => {
                spec.args = vec![
                    "--config-file-path".into(),
                    "config.toml".into(),
                    "--db-path".into(),
                    "data.ms".into(),
                    "--http-addr".into(),
                    format!("127.0.0.1:{p}"),
                    "--no-analytics".into(),
                    "--env".into(),
                    "development".into(),
                ];
            }
            _ => bail!("service '{id}' cannot be started directly"),
        }
        Ok(spec)
    }

    pub async fn service_start(&self, id: &str) -> Result<()> {
        if self.supervisor.is_running(id) {
            return Ok(());
        }
        let cfg = self.config();
        let svc = self.svc(id)?;
        let version = active_version(&self.paths, &cfg, &svc)
            .ok_or_else(|| anyhow!("{} is not installed", svc.name))?;
        let port = port_of(&cfg, &svc);
        if !platform::port_free(port) {
            bail!("port {port} is already in use — stop the other program or change the {} port", svc.name);
        }
        self.service_init(&svc, &version).await?;
        let spec = self.service_spec(&svc, &version, port)?;
        self.supervisor.start(spec).await?;
        // Detect immediate crashes (bad config, port race, …).
        tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
        if !self.supervisor.is_running(id) {
            let tail = crate::logs::tail(&log_path(&self.paths, id), 1500).content;
            bail!("{} exited right after starting. Log:\n{tail}", svc.name);
        }
        Ok(())
    }

    pub async fn service_stop(&self, id: &str) -> Result<()> {
        self.supervisor.stop(id).await;
        Ok(())
    }

    pub async fn service_restart(&self, id: &str) -> Result<()> {
        self.service_stop(id).await?;
        self.service_start(id).await
    }

    pub fn service_settings(&self, id: &str, version: Option<String>, port: Option<u16>, autostart: Option<bool>) -> Result<()> {
        let svc = self.svc(id)?;
        if self.supervisor.is_running(id) && (version.is_some() || port.is_some()) {
            bail!("stop {} before changing its version or port", svc.name);
        }
        self.update_config(|c| {
            let s = c.services.entry(id.to_string()).or_default();
            if let Some(v) = version {
                s.version = Some(v);
            }
            if let Some(p) = port {
                s.port = p;
            }
            if let Some(a) = autostart {
                s.autostart = a;
            }
        })?;
        Ok(())
    }
}
