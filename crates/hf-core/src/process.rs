//! Process supervisor: starts, monitors, restarts and stops child processes,
//! redirecting their output into log files.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio::process::{Child, Command};
use tokio::sync::oneshot;

#[derive(Clone, Debug)]
pub struct ProcSpec {
    pub id: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub log_file: PathBuf,
    /// Restart automatically when the process exits unexpectedly.
    pub restart: bool,
    /// Optional graceful shutdown command run before killing.
    pub stop_cmd: Option<(PathBuf, Vec<String>)>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ProcStatus {
    pub id: String,
    pub running: bool,
    pub pid: Option<u32>,
    pub started_at: Option<DateTime<Utc>>,
    pub last_exit: Option<String>,
    pub restarts: u32,
}

struct Entry {
    status: Arc<Mutex<ProcStatus>>,
    stop_tx: Option<oneshot::Sender<()>>,
    join: Option<tokio::task::JoinHandle<()>>,
    spec: ProcSpec,
}

#[derive(Default)]
pub struct Supervisor {
    procs: Mutex<HashMap<String, Entry>>,
}

fn rotate_log(path: &PathBuf) {
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() > 5 * 1024 * 1024 {
            let _ = std::fs::rename(path, path.with_extension("log.old"));
        }
    }
}

fn spawn_child(spec: &ProcSpec) -> Result<Child> {
    if let Some(p) = spec.log_file.parent() {
        std::fs::create_dir_all(p)?;
    }
    rotate_log(&spec.log_file);
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&spec.log_file)?;
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log))
        .kill_on_drop(true);
    if let Some(cwd) = &spec.cwd {
        cmd.current_dir(cwd);
    }
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    cmd.spawn()
        .with_context(|| format!("failed to start {}", spec.program.display()))
}

fn log_line(spec: &ProcSpec, line: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&spec.log_file) {
        let _ = writeln!(f, "[devstation {}] {line}", Utc::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

impl Supervisor {
    pub fn is_running(&self, id: &str) -> bool {
        self.status(id).map(|s| s.running).unwrap_or(false)
    }

    pub fn status(&self, id: &str) -> Option<ProcStatus> {
        self.procs
            .lock()
            .unwrap()
            .get(id)
            .map(|e| e.status.lock().unwrap().clone())
    }

    pub fn all(&self) -> Vec<ProcStatus> {
        self.procs
            .lock()
            .unwrap()
            .values()
            .map(|e| e.status.lock().unwrap().clone())
            .collect()
    }

    pub fn ids_with_prefix(&self, prefix: &str) -> Vec<String> {
        self.procs
            .lock()
            .unwrap()
            .iter()
            .filter(|(k, e)| k.starts_with(prefix) && e.status.lock().unwrap().running)
            .map(|(k, _)| k.clone())
            .collect()
    }

    pub async fn start(&self, spec: ProcSpec) -> Result<()> {
        if self.is_running(&spec.id) {
            return Ok(());
        }
        log_line(&spec, &format!("starting {} {}", spec.program.display(), spec.args.join(" ")));
        let child = spawn_child(&spec)?;
        let status = Arc::new(Mutex::new(ProcStatus {
            id: spec.id.clone(),
            running: true,
            pid: child.id(),
            started_at: Some(Utc::now()),
            last_exit: None,
            restarts: 0,
        }));
        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        let join = tokio::spawn(supervise(spec.clone(), child, status.clone(), stop_rx));
        self.procs.lock().unwrap().insert(
            spec.id.clone(),
            Entry { status, stop_tx: Some(stop_tx), join: Some(join), spec },
        );
        Ok(())
    }

    pub async fn stop(&self, id: &str) {
        let (tx, join, spec) = {
            let mut procs = self.procs.lock().unwrap();
            match procs.get_mut(id) {
                Some(e) => (e.stop_tx.take(), e.join.take(), e.spec.clone()),
                None => return,
            }
        };
        if let Some((prog, args)) = &spec.stop_cmd {
            let mut c = Command::new(prog);
            c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            #[cfg(windows)]
            c.creation_flags(0x0800_0000);
            let _ = tokio::time::timeout(Duration::from_secs(10), async {
                if let Ok(mut ch) = c.spawn() {
                    let _ = ch.wait().await;
                }
            })
            .await;
        }
        if let Some(tx) = tx {
            let _ = tx.send(());
        }
        if let Some(j) = join {
            let _ = tokio::time::timeout(Duration::from_secs(15), j).await;
        }
    }

    pub async fn stop_all(&self) {
        let ids: Vec<String> = self.procs.lock().unwrap().keys().cloned().collect();
        let futs = ids.iter().map(|id| self.stop(id));
        futures_util::future::join_all(futs).await;
    }
}

async fn supervise(spec: ProcSpec, mut child: Child, status: Arc<Mutex<ProcStatus>>, mut stop_rx: oneshot::Receiver<()>) {
    loop {
        tokio::select! {
            res = child.wait() => {
                let msg = match res {
                    Ok(s) => format!("exited with {s}"),
                    Err(e) => format!("wait error: {e}"),
                };
                log_line(&spec, &msg);
                let restarts = {
                    let mut st = status.lock().unwrap();
                    st.last_exit = Some(msg);
                    st.running = false;
                    st.pid = None;
                    st.restarts
                };
                if !spec.restart || restarts >= 20 {
                    return;
                }
                // Wait a little, but stay responsive to stop requests.
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                    _ = &mut stop_rx => return,
                }
                match spawn_child(&spec) {
                    Ok(c) => {
                        child = c;
                        let mut st = status.lock().unwrap();
                        st.running = true;
                        st.pid = child.id();
                        st.restarts += 1;
                        st.started_at = Some(Utc::now());
                    }
                    Err(e) => {
                        status.lock().unwrap().last_exit = Some(format!("restart failed: {e:#}"));
                        return;
                    }
                }
            }
            _ = &mut stop_rx => {
                // Give a graceful stop command a moment to finish.
                if tokio::time::timeout(Duration::from_secs(5), child.wait()).await.is_err() {
                    if let Some(pid) = child.id() {
                        crate::platform::kill_tree(pid);
                    }
                    let _ = child.kill().await;
                }
                log_line(&spec, "stopped");
                let mut st = status.lock().unwrap();
                st.running = false;
                st.pid = None;
                st.last_exit = Some("stopped".into());
                return;
            }
        }
    }
}
