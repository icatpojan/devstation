use std::path::Path;
use std::sync::Arc;

use hf_core::logs::{LogChunk, LogSource};
use hf_core::mail::{MailDetail, MailSummary};
use hf_core::node::{NodeInstall, NodeRelease};
use hf_core::php::{PhpExtension, PhpInstall, PhpRelease};
use hf_core::services::ServiceInfo;
use hf_core::shims::ToolsStatus;
use hf_core::sites::Site;
use hf_core::tasks::Task;
use hf_core::web::WebStatus;
use hf_core::{certs, node, php, platform, services, shims, sites, Config, Core};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, State};

type CmdResult<T> = Result<T, String>;

fn err_str(e: impl std::fmt::Display) -> String {
    format!("{e:#}")
}

struct AppState {
    core: Arc<Core>,
}

#[derive(Serialize)]
struct DashboardOverview {
    config: Config,
    web: WebStatus,
    sites: Vec<Site>,
    php: Vec<PhpInstall>,
    node: Vec<NodeInstall>,
    services: Vec<ServiceInfo>,
    tools: ToolsStatus,
    mail_unread: usize,
    mail_running: Option<String>,
    tasks: Vec<Task>,
    data_dir: String,
}

#[tauri::command]
fn get_overview(state: State<'_, AppState>) -> DashboardOverview {
    let core = &state.core;
    let config = core.config();
    DashboardOverview {
        web: core.web_status(),
        sites: sites::list(&core.paths, &config),
        php: php::list(&core.paths, &config),
        node: node::list(&core.paths, &config),
        services: core.services_list(),
        tools: shims::status(&core.paths),
        mail_unread: core.mail.unread(),
        mail_running: core.mail.running.read().unwrap().clone(),
        tasks: core.tasks.list(),
        data_dir: core.paths.root.to_string_lossy().to_string(),
        config,
    }
}

#[tauri::command]
fn tasks_list(state: State<'_, AppState>) -> Vec<Task> {
    state.core.tasks.list()
}

#[tauri::command]
fn tasks_clear(state: State<'_, AppState>) {
    state.core.tasks.clear_finished();
}

// ── Settings & OS helpers ──────────────────────────────────────────────────

#[derive(Deserialize)]
struct SettingsPatch {
    tld: Option<String>,
    http_port: Option<u16>,
    https_port: Option<u16>,
    php_workers: Option<u8>,
    manage_hosts: Option<bool>,
    autostart_web: Option<bool>,
    editor: Option<String>,
    mail_enabled: Option<bool>,
    mail_port: Option<u16>,
}

#[tauri::command]
async fn update_settings(state: State<'_, AppState>, patch: SettingsPatch) -> CmdResult<Vec<String>> {
    state
        .core
        .update_config(|c| {
            if let Some(tld) = patch.tld {
                let clean = tld.trim().trim_start_matches('.').to_lowercase();
                if !clean.is_empty() {
                    c.tld = clean;
                }
            }
            if let Some(p) = patch.http_port {
                c.http_port = p;
            }
            if let Some(p) = patch.https_port {
                c.https_port = p;
            }
            if let Some(w) = patch.php_workers {
                c.php_workers = w.clamp(1, 16);
            }
            if let Some(m) = patch.manage_hosts {
                c.manage_hosts = m;
            }
            if let Some(a) = patch.autostart_web {
                c.autostart_web = a;
            }
            if let Some(e) = patch.editor {
                c.editor = e;
            }
            if let Some(me) = patch.mail_enabled {
                c.mail.enabled = me;
            }
            if let Some(mp) = patch.mail_port {
                c.mail.port = mp;
            }
        })
        .map_err(err_str)?;
    state.core.mail_sync();
    state.core.web_reload().await.map_err(err_str)
}

#[tauri::command]
fn open_path(target: String) -> CmdResult<()> {
    platform::open(&target).map_err(err_str)
}

#[tauri::command]
fn open_terminal(state: State<'_, AppState>, dir: String, cmdline: Option<String>) -> CmdResult<()> {
    let bin = state.core.paths.bin().to_string_lossy().to_string();
    platform::open_terminal(&dir, cmdline.as_deref(), &bin).map_err(err_str)
}

#[tauri::command]
fn open_in_editor(state: State<'_, AppState>, dir: String) -> CmdResult<()> {
    let editor = state.core.config().editor;
    if editor.trim().is_empty() {
        return platform::open(&dir).map_err(err_str);
    }
    platform::command(&editor)
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("failed to launch '{editor}': {e}"))
}

// ── Sites ──────────────────────────────────────────────────────────────────

#[tauri::command]
fn sites_list(state: State<'_, AppState>) -> Vec<Site> {
    let cfg = state.core.config();
    sites::list(&state.core.paths, &cfg)
}

#[tauri::command]
async fn site_park(state: State<'_, AppState>, dir: String) -> CmdResult<Vec<String>> {
    state
        .core
        .update_config(|c| {
            let _ = sites::park(c, &dir);
        })
        .map_err(err_str)?;
    state.core.mail_sync();
    state.core.web_reload().await.map_err(err_str)
}

#[tauri::command]
async fn site_unpark(state: State<'_, AppState>, dir: String) -> CmdResult<Vec<String>> {
    state
        .core
        .update_config(|c| {
            c.parked.retain(|p| !p.eq_ignore_ascii_case(&dir));
        })
        .map_err(err_str)?;
    state.core.mail_sync();
    state.core.web_reload().await.map_err(err_str)
}

#[tauri::command]
async fn site_link(state: State<'_, AppState>, dir: String, name: Option<String>) -> CmdResult<Vec<String>> {
    let mut err = None;
    state
        .core
        .update_config(|c| {
            if let Err(e) = sites::link(c, &dir, name.as_deref()) {
                err = Some(err_str(e));
            }
        })
        .map_err(err_str)?;
    if let Some(e) = err {
        return Err(e);
    }
    state.core.web_reload().await.map_err(err_str)
}

#[tauri::command]
async fn site_unlink(state: State<'_, AppState>, name: String) -> CmdResult<Vec<String>> {
    state
        .core
        .update_config(|c| {
            c.linked.retain(|l| l.name != name);
        })
        .map_err(err_str)?;
    state.core.mail_sync();
    state.core.web_reload().await.map_err(err_str)
}

#[derive(Deserialize)]
struct SitePatch {
    php: Option<Option<String>>,
    node: Option<Option<String>>,
    secured: Option<bool>,
    proxy: Option<Option<String>>,
    web_root: Option<Option<String>>,
}

#[tauri::command]
async fn site_update(state: State<'_, AppState>, name: String, patch: SitePatch) -> CmdResult<Vec<String>> {
    let cfg = state
        .core
        .update_config(|c| {
            let s = c.sites.entry(name.clone()).or_default();
            if let Some(p) = patch.php {
                s.php = p.filter(|v| !v.is_empty());
            }
            if let Some(n) = patch.node {
                s.node = n.filter(|v| !v.is_empty());
            }
            if let Some(sec) = patch.secured {
                s.secured = sec;
            }
            if let Some(pr) = patch.proxy {
                s.proxy = pr.filter(|v| !v.trim().is_empty());
            }
            if let Some(wr) = patch.web_root {
                s.web_root = wr.filter(|v| !v.trim().is_empty());
            }
        })
        .map_err(err_str)?;

    if patch.secured == Some(true) {
        let domain = format!("{name}.{}", cfg.tld);
        certs::ensure_site_cert(&state.core.paths, &domain).map_err(err_str)?;
    }
    state.core.web_reload().await.map_err(err_str)
}

#[tauri::command]
async fn site_create(state: State<'_, AppState>, name: String, template: String) -> CmdResult<String> {
    let cfg = state.core.config();
    let dir = sites::create_project_dir(&cfg, &name).map_err(err_str)?;
    let dir_str = dir.to_string_lossy().to_string();

    if template == "laravel" {
        let key = format!("create:site:{name}");
        let id = state
            .core
            .spawn_task(key, format!("Create Laravel project '{name}'"), move |core, task| async move {
                let cfg = core.config();
                let resolved = hf_core::resolver::resolve(&core.paths, &cfg, "composer", Path::new("."))?;
                task.progress(None, "Running composer create-project laravel/laravel…");
                let sep = if cfg!(windows) { ";" } else { ":" };
                let mut path_parts: Vec<String> = resolved.path_dirs.iter().map(|d| d.to_string_lossy().to_string()).collect();
                path_parts.push(std::env::var("PATH").unwrap_or_default());
                let mut cmd = tokio::process::Command::new(&resolved.program);
                cmd.args(&resolved.prefix_args)
                    .args(["create-project", "laravel/laravel", &dir_str, "--no-interaction"])
                    .env("PATH", path_parts.join(sep));
                #[cfg(windows)]
                cmd.creation_flags(0x0800_0000);
                let out = cmd.output().await?;
                if !out.status.success() {
                    anyhow::bail!(
                        "composer create-project failed:\n{}{}",
                        String::from_utf8_lossy(&out.stdout),
                        String::from_utf8_lossy(&out.stderr)
                    );
                }
                let _ = core.web_reload().await;
                Ok(format!("Created Laravel project at {dir_str}"))
            })
            .map_err(err_str)?;
        return Ok(id);
    }

    std::fs::create_dir_all(dir.join("public")).map_err(err_str)?;
    let index = match template.as_str() {
        "php" => "<?php\n\nphpinfo();\n",
        _ => "<!doctype html>\n<html>\n<head><meta charset=\"utf-8\"><title>New Site</title></head>\n<body><h1>It works!</h1></body>\n</html>\n",
    };
    let fname = if template == "php" { "index.php" } else { "index.html" };
    std::fs::write(dir.join("public").join(fname), index).map_err(err_str)?;
    let _ = state.core.web_reload().await;
    Ok(String::new())
}

#[tauri::command]
fn site_read_env(state: State<'_, AppState>, name: String) -> CmdResult<String> {
    let cfg = state.core.config();
    let site = sites::find(&state.core.paths, &cfg, &name).map_err(err_str)?;
    let env_path = Path::new(&site.path).join(".env");
    if !env_path.exists() {
        return Ok(String::new());
    }
    std::fs::read_to_string(env_path).map_err(err_str)
}

#[tauri::command]
fn site_write_env(state: State<'_, AppState>, name: String, content: String) -> CmdResult<()> {
    let cfg = state.core.config();
    let site = sites::find(&state.core.paths, &cfg, &name).map_err(err_str)?;
    let env_path = Path::new(&site.path).join(".env");
    std::fs::write(env_path, content).map_err(err_str)
}

// ── Web server & Certificates ──────────────────────────────────────────────

#[tauri::command]
fn web_status(state: State<'_, AppState>) -> WebStatus {
    state.core.web_status()
}

#[tauri::command]
async fn web_install_nginx(state: State<'_, AppState>, version: String) -> CmdResult<String> {
    let key = format!("install:nginx:{version}");
    state
        .core
        .spawn_task(key, format!("Install Nginx {version}"), move |core, task| async move {
            core.service_install("nginx", &version, &task).await?;
            core.update_config(|c| c.nginx_version = Some(version.clone()))?;
            Ok(format!("Nginx {version} installed"))
        })
        .map_err(err_str)
}

#[tauri::command]
async fn web_set_nginx_version(state: State<'_, AppState>, version: String) -> CmdResult<()> {
    if state.core.supervisor.is_running("nginx") {
        return Err("Stop Nginx before switching its version".into());
    }
    state
        .core
        .update_config(|c| {
            c.nginx_version = Some(version.clone());
            c.services.entry("nginx".into()).or_default().version = Some(version);
        })
        .map_err(err_str)?;
    Ok(())
}

#[tauri::command]
async fn web_start(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    state.core.web_start().await.map_err(err_str)
}

#[tauri::command]
async fn web_stop(state: State<'_, AppState>) -> CmdResult<()> {
    state.core.web_stop().await;
    Ok(())
}

#[tauri::command]
async fn web_reload(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    state.core.web_reload().await.map_err(err_str)
}

#[tauri::command]
fn ca_trust(state: State<'_, AppState>) -> CmdResult<()> {
    certs::trust(&state.core.paths).map_err(err_str)
}

#[tauri::command]
fn ca_untrust() -> CmdResult<()> {
    certs::untrust().map_err(err_str)
}

// ── PHP ────────────────────────────────────────────────────────────────────

#[tauri::command]
fn php_list(state: State<'_, AppState>) -> Vec<PhpInstall> {
    let cfg = state.core.config();
    php::list(&state.core.paths, &cfg)
}

#[tauri::command]
async fn php_available(state: State<'_, AppState>) -> CmdResult<Vec<PhpRelease>> {
    php::available(&state.core.http, &state.core.paths).await.map_err(err_str)
}

#[tauri::command]
async fn php_install(state: State<'_, AppState>, version: String, url: String) -> CmdResult<String> {
    let key = format!("install:php:{version}");
    state
        .core
        .spawn_task(key, format!("Install PHP {version}"), move |core, task| async move {
            php::install(&core.http, &core.paths, &version, &url, task.download_reporter(format!("PHP {version}"))).await?;
            let minor = hf_core::util::minor_of(&version);
            core.update_config(|c| {
                if c.default_php.is_none() {
                    c.default_php = Some(minor.clone());
                }
            })?;
            let _ = core.web_reload().await;
            Ok(format!("PHP {version} installed"))
        })
        .map_err(err_str)
}

#[tauri::command]
async fn php_uninstall(state: State<'_, AppState>, version: String) -> CmdResult<()> {
    let minor = hf_core::util::minor_of(&version);
    for id in state.core.supervisor.ids_with_prefix(&format!("php-{minor}-")) {
        state.core.supervisor.stop(&id).await;
    }
    php::uninstall(&state.core.paths, &version).map_err(err_str)?;
    let _ = state.core.web_reload().await;
    Ok(())
}

#[tauri::command]
async fn php_set_default(state: State<'_, AppState>, minor: String) -> CmdResult<()> {
    state
        .core
        .update_config(|c| c.default_php = Some(minor))
        .map_err(err_str)?;
    let _ = state.core.web_reload().await;
    Ok(())
}

#[tauri::command]
fn php_extensions(state: State<'_, AppState>, version: String) -> CmdResult<Vec<PhpExtension>> {
    php::extensions(&state.core.paths.php_dir(&version)).map_err(err_str)
}

#[tauri::command]
async fn php_set_extension(state: State<'_, AppState>, version: String, name: String, enabled: bool) -> CmdResult<()> {
    php::set_extension(&state.core.paths.php_dir(&version), &name, enabled).map_err(err_str)?;
    let minor = hf_core::util::minor_of(&version);
    state.core.php_restart_pool(&minor).await;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct PhpIniSettings {
    memory_limit: String,
    upload_max_filesize: String,
    post_max_size: String,
    max_execution_time: String,
    raw: String,
}

#[tauri::command]
fn php_ini_read(state: State<'_, AppState>, version: String) -> CmdResult<PhpIniSettings> {
    let dir = state.core.paths.php_dir(&version);
    let raw = std::fs::read_to_string(dir.join("php.ini")).map_err(err_str)?;
    Ok(PhpIniSettings {
        memory_limit: php::ini_get(&dir, "memory_limit").unwrap_or_else(|| "512M".into()),
        upload_max_filesize: php::ini_get(&dir, "upload_max_filesize").unwrap_or_else(|| "512M".into()),
        post_max_size: php::ini_get(&dir, "post_max_size").unwrap_or_else(|| "512M".into()),
        max_execution_time: php::ini_get(&dir, "max_execution_time").unwrap_or_else(|| "300".into()),
        raw,
    })
}

#[tauri::command]
async fn php_ini_save_quick(
    state: State<'_, AppState>,
    version: String,
    memory_limit: String,
    upload_max_filesize: String,
    post_max_size: String,
    max_execution_time: String,
) -> CmdResult<()> {
    let dir = state.core.paths.php_dir(&version);
    php::ini_set(&dir, "memory_limit", &memory_limit).map_err(err_str)?;
    php::ini_set(&dir, "upload_max_filesize", &upload_max_filesize).map_err(err_str)?;
    php::ini_set(&dir, "post_max_size", &post_max_size).map_err(err_str)?;
    php::ini_set(&dir, "max_execution_time", &max_execution_time).map_err(err_str)?;
    let minor = hf_core::util::minor_of(&version);
    state.core.php_restart_pool(&minor).await;
    Ok(())
}

#[tauri::command]
async fn php_ini_write_raw(state: State<'_, AppState>, version: String, raw: String) -> CmdResult<()> {
    let dir = state.core.paths.php_dir(&version);
    std::fs::write(dir.join("php.ini"), raw).map_err(err_str)?;
    let minor = hf_core::util::minor_of(&version);
    state.core.php_restart_pool(&minor).await;
    Ok(())
}

// ── Node.js ────────────────────────────────────────────────────────────────

#[tauri::command]
fn node_list(state: State<'_, AppState>) -> Vec<NodeInstall> {
    let cfg = state.core.config();
    node::list(&state.core.paths, &cfg)
}

#[tauri::command]
async fn node_available(state: State<'_, AppState>) -> CmdResult<Vec<NodeRelease>> {
    node::available(&state.core.http, &state.core.paths).await.map_err(err_str)
}

#[tauri::command]
async fn node_install(state: State<'_, AppState>, version: String) -> CmdResult<String> {
    let key = format!("install:node:{version}");
    state
        .core
        .spawn_task(key, format!("Install Node.js {version}"), move |core, task| async move {
            node::install(&core.http, &core.paths, &version, task.download_reporter(format!("Node.js {version}"))).await?;
            core.update_config(|c| {
                if c.default_node.is_none() {
                    c.default_node = Some(version.clone());
                }
            })?;
            Ok(format!("Node.js {version} installed"))
        })
        .map_err(err_str)
}

#[tauri::command]
fn node_uninstall(state: State<'_, AppState>, version: String) -> CmdResult<()> {
    node::uninstall(&state.core.paths, &version).map_err(err_str)
}

#[tauri::command]
fn node_set_default(state: State<'_, AppState>, version: String) -> CmdResult<()> {
    state
        .core
        .update_config(|c| c.default_node = Some(version))
        .map_err(err_str)?;
    Ok(())
}

// ── Services ───────────────────────────────────────────────────────────────

#[tauri::command]
fn services_list(state: State<'_, AppState>) -> Vec<ServiceInfo> {
    state.core.services_list()
}

#[tauri::command]
async fn service_install(state: State<'_, AppState>, id: String, version: String) -> CmdResult<String> {
    let key = format!("install:{id}:{version}");
    state
        .core
        .spawn_task(key, format!("Install {id} {version}"), move |core, task| async move {
            core.service_install(&id, &version, &task).await?;
            Ok(format!("{id} {version} installed"))
        })
        .map_err(err_str)
}

#[tauri::command]
fn service_uninstall(state: State<'_, AppState>, id: String, version: String, delete_data: bool) -> CmdResult<()> {
    state.core.service_uninstall(&id, &version, delete_data).map_err(err_str)
}

#[tauri::command]
async fn service_start(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.core.service_start(&id).await.map_err(err_str)
}

#[tauri::command]
async fn service_stop(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.core.service_stop(&id).await.map_err(err_str)
}

#[tauri::command]
async fn service_restart(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.core.service_restart(&id).await.map_err(err_str)
}

#[tauri::command]
fn service_settings(
    state: State<'_, AppState>,
    id: String,
    version: Option<String>,
    port: Option<u16>,
    autostart: Option<bool>,
) -> CmdResult<()> {
    state.core.service_settings(&id, version, port, autostart).map_err(err_str)
}

#[tauri::command]
fn service_read_config(state: State<'_, AppState>, id: String) -> CmdResult<String> {
    let cfg = state.core.config();
    let svc = state
        .core
        .catalog()
        .service(&id)
        .cloned()
        .ok_or_else(|| format!("unknown service '{id}'"))?;
    let v = services::active_version(&state.core.paths, &cfg, &svc)
        .ok_or_else(|| format!("{} is not installed", svc.name))?;
    let p = services::config_path(&state.core.paths, &id, &v)
        .ok_or_else(|| format!("{} has no editable config file", svc.name))?;
    if !p.exists() {
        return Ok(String::new());
    }
    std::fs::read_to_string(p).map_err(err_str)
}

#[tauri::command]
fn service_write_config(state: State<'_, AppState>, id: String, content: String) -> CmdResult<()> {
    let cfg = state.core.config();
    let svc = state
        .core
        .catalog()
        .service(&id)
        .cloned()
        .ok_or_else(|| format!("unknown service '{id}'"))?;
    let v = services::active_version(&state.core.paths, &cfg, &svc)
        .ok_or_else(|| format!("{} is not installed", svc.name))?;
    let p = services::config_path(&state.core.paths, &id, &v)
        .ok_or_else(|| format!("{} has no editable config file", svc.name))?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(err_str)?;
    }
    std::fs::write(p, content).map_err(err_str)
}

// ── Mail Catcher ───────────────────────────────────────────────────────────

#[tauri::command]
fn mail_list(state: State<'_, AppState>) -> Vec<MailSummary> {
    state.core.mail.list()
}

#[tauri::command]
fn mail_get(state: State<'_, AppState>, id: String) -> CmdResult<MailDetail> {
    state.core.mail.get(&id).map_err(err_str)
}

#[tauri::command]
fn mail_delete(state: State<'_, AppState>, id: String) -> CmdResult<()> {
    state.core.mail.delete(&id).map_err(err_str)
}

#[tauri::command]
fn mail_clear(state: State<'_, AppState>) -> CmdResult<()> {
    state.core.mail.clear().map_err(err_str)
}

#[tauri::command]
async fn mail_send_test(state: State<'_, AppState>) -> CmdResult<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let cfg = state.core.config();
    if !cfg.mail.enabled {
        return Err("Mail Catcher is disabled in Settings".into());
    }
    let port = cfg.mail.port;
    let stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .map_err(|e| format!("Could not connect to SMTP 127.0.0.1:{port}: {e}"))?;
    let (r, mut w) = stream.into_split();
    let mut r = BufReader::new(r);
    let mut buf = String::new();

    r.read_line(&mut buf).await.map_err(err_str)?;
    for cmd in [
        "HELO devstation.local\r\n",
        "MAIL FROM:<test@devstation.test>\r\n",
        "RCPT TO:<developer@example.test>\r\n",
        "DATA\r\n",
    ] {
        w.write_all(cmd.as_bytes()).await.map_err(err_str)?;
        buf.clear();
        r.read_line(&mut buf).await.map_err(err_str)?;
    }

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let body = format!(
        "From: DevStation <test@devstation.test>\r\n\
         To: Developer <developer@example.test>\r\n\
         Subject: DevStation Test Email (#{now})\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: multipart/alternative; boundary=\"hf-boundary\"\r\n\r\n\
         --hf-boundary\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\r\n\
         SMTP Mail Catcher is working on 127.0.0.1:{port}.\r\n\r\n\
         --hf-boundary\r\n\
         Content-Type: text/html; charset=utf-8\r\n\r\n\
         <div style=\"font-family:sans-serif;padding:24px;color:#1e293b\">\
         <h2 style=\"color:#f97316;margin-top:0\">DevStation Mail Catcher Works!</h2>\
         <p>This test message was sent through the local SMTP server at <code>127.0.0.1:{port}</code>.</p>\
         </div>\r\n\
         --hf-boundary--\r\n.\r\n"
    );
    w.write_all(body.as_bytes()).await.map_err(err_str)?;
    buf.clear();
    r.read_line(&mut buf).await.map_err(err_str)?;
    w.write_all(b"QUIT\r\n").await.map_err(err_str)?;
    Ok(())
}

// ── Logs ───────────────────────────────────────────────────────────────────

#[tauri::command]
fn log_sources(state: State<'_, AppState>) -> Vec<LogSource> {
    state.core.log_sources()
}

#[tauri::command]
fn log_tail(path: String, max_bytes: Option<u64>) -> LogChunk {
    hf_core::logs::tail(Path::new(&path), max_bytes.unwrap_or(131_072))
}

#[tauri::command]
fn log_read_since(path: String, offset: u64) -> LogChunk {
    hf_core::logs::read_since(Path::new(&path), offset)
}

#[tauri::command]
fn log_clear(path: String) -> CmdResult<()> {
    hf_core::logs::clear(Path::new(&path)).map_err(err_str)
}

// ── Tools & Shims ──────────────────────────────────────────────────────────

#[tauri::command]
fn tools_status(state: State<'_, AppState>) -> ToolsStatus {
    shims::status(&state.core.paths)
}

#[tauri::command]
fn tools_add_to_path(state: State<'_, AppState>) -> CmdResult<()> {
    shims::add_to_path(&state.core.paths).map_err(err_str)
}

#[tauri::command]
fn tools_install_shims(state: State<'_, AppState>) -> CmdResult<()> {
    shims::install(&state.core.paths).map_err(err_str)
}

#[tauri::command]
async fn tools_install_composer(state: State<'_, AppState>) -> CmdResult<String> {
    state
        .core
        .spawn_task("install:composer", "Install Composer", move |core, task| async move {
            php::install_composer(&core.http, &core.paths, task.download_reporter("Composer".into())).await?;
            Ok("Composer installed".into())
        })
        .map_err(err_str)
}

// ── App Entry ──────────────────────────────────────────────────────────────

pub fn run() {
    let rt = tokio::runtime::Runtime::new().expect("failed to initialize tokio runtime");
    let _rt_guard = rt.enter();

    let core = Core::new().expect("failed to initialize DevStation core");
    let startup_core = core.clone();
    let shutdown_core = core.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { core })
        .invoke_handler(tauri::generate_handler![
            get_overview,
            tasks_list,
            tasks_clear,
            update_settings,
            open_path,
            open_terminal,
            open_in_editor,
            sites_list,
            site_park,
            site_unpark,
            site_link,
            site_unlink,
            site_update,
            site_create,
            site_read_env,
            site_write_env,
            web_status,
            web_install_nginx,
            web_set_nginx_version,
            web_start,
            web_stop,
            web_reload,
            ca_trust,
            ca_untrust,
            php_list,
            php_available,
            php_install,
            php_uninstall,
            php_set_default,
            php_extensions,
            php_set_extension,
            php_ini_read,
            php_ini_save_quick,
            php_ini_write_raw,
            node_list,
            node_available,
            node_install,
            node_uninstall,
            node_set_default,
            services_list,
            service_install,
            service_uninstall,
            service_start,
            service_stop,
            service_restart,
            service_settings,
            service_read_config,
            service_write_config,
            mail_list,
            mail_get,
            mail_delete,
            mail_clear,
            mail_send_test,
            log_sources,
            log_tail,
            log_read_since,
            log_clear,
            tools_status,
            tools_add_to_path,
            tools_install_shims,
            tools_install_composer,
        ])
        .setup(move |app| {
            // Spawn startup tasks (shims, mail catcher, autostart services).
            tauri::async_runtime::spawn(async move {
                startup_core.startup().await;
            });

            // System tray icon + menu.
            let show = MenuItem::with_id(app, "show", "Open Dashboard", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit DevStation", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &quit])?;

            if let Some(icon) = app.default_window_icon().cloned() {
                let _ = TrayIconBuilder::new()
                    .icon(icon)
                    .menu(&menu)
                    .tooltip("DevStation")
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => {
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let app = tray.app_handle();
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.show();
                                let _ = w.set_focus();
                            }
                        }
                    })
                    .build(app);
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building DevStation");

    app.run(move |_app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            tauri::async_runtime::block_on(shutdown_core.shutdown());
        }
    });
}
