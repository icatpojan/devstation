use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    Running,
    Done,
    Failed,
}

#[derive(Serialize, Clone, Debug)]
pub struct Task {
    pub id: String,
    pub key: String,
    pub title: String,
    pub status: TaskStatus,
    /// 0.0..=1.0 when known.
    pub progress: Option<f32>,
    pub message: String,
    pub started_at: DateTime<Utc>,
}

#[derive(Default)]
pub struct Tasks {
    inner: Mutex<Vec<Task>>,
}

impl Tasks {
    pub fn create(self: &Arc<Self>, key: String, title: String) -> anyhow::Result<TaskHandle> {
        let mut guard = self.inner.lock().unwrap();
        if !key.is_empty() && guard.iter().any(|t| t.status == TaskStatus::Running && t.key == key) {
            anyhow::bail!("{title} is already in progress");
        }
        let id = uuid::Uuid::new_v4().to_string();
        guard.push(Task {
            id: id.clone(),
            key,
            title,
            status: TaskStatus::Running,
            progress: None,
            message: "Starting…".into(),
            started_at: Utc::now(),
        });
        Ok(TaskHandle { id, tasks: self.clone() })
    }

    pub fn list(&self) -> Vec<Task> {
        self.inner.lock().unwrap().clone()
    }

    pub fn clear_finished(&self) {
        self.inner.lock().unwrap().retain(|t| t.status == TaskStatus::Running);
    }

    fn update<F: FnOnce(&mut Task)>(&self, id: &str, f: F) {
        if let Some(t) = self.inner.lock().unwrap().iter_mut().find(|t| t.id == id) {
            f(t);
        }
    }
}

#[derive(Clone)]
pub struct TaskHandle {
    pub id: String,
    tasks: Arc<Tasks>,
}

impl TaskHandle {
    pub fn message(&self, msg: impl Into<String>) {
        let msg = msg.into();
        self.tasks.update(&self.id, |t| t.message = msg);
    }
    pub fn progress(&self, p: Option<f32>, msg: impl Into<String>) {
        let msg = msg.into();
        self.tasks.update(&self.id, |t| {
            t.progress = p;
            t.message = msg;
        });
    }
    pub fn done(&self, msg: impl Into<String>) {
        let msg = msg.into();
        self.tasks.update(&self.id, |t| {
            t.status = TaskStatus::Done;
            t.progress = Some(1.0);
            t.message = msg;
        });
    }
    pub fn fail(&self, msg: impl Into<String>) {
        let msg = msg.into();
        self.tasks.update(&self.id, |t| {
            t.status = TaskStatus::Failed;
            t.message = msg;
        });
    }

    /// Progress callback for downloads.
    pub fn download_reporter(&self, label: String) -> crate::download::ProgressFn {
        let h = self.clone();
        Arc::new(move |done: u64, total: Option<u64>| {
            let mb = done as f64 / 1_048_576.0;
            match total {
                Some(t) if t > 0 => h.progress(
                    Some(done as f32 / t as f32),
                    format!("Downloading {label}: {mb:.1} / {:.1} MB", t as f64 / 1_048_576.0),
                ),
                _ => h.progress(None, format!("Downloading {label}: {mb:.1} MB")),
            }
        })
    }
}
