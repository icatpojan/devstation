//! Log sources and incremental tailing.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::Core;

#[derive(Serialize, Clone, Debug)]
pub struct LogSource {
    pub id: String,
    pub label: String,
    pub group: String,
    pub path: String,
    pub size: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct LogChunk {
    pub content: String,
    /// Offset to pass to the next `read_since` call.
    pub offset: u64,
    /// The file shrank (rotated/cleared) and was re-read from the start.
    pub reset: bool,
}

/// Last `max_bytes` of a file.
pub fn tail(path: &Path, max_bytes: u64) -> LogChunk {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let start = size.saturating_sub(max_bytes);
    read_range(path, start, size, true)
}

/// Content appended since `offset` (capped at 512 KB per call).
pub fn read_since(path: &Path, offset: u64) -> LogChunk {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if size < offset {
        let mut c = tail(path, 256 * 1024);
        c.reset = true;
        return c;
    }
    let end = size.min(offset + 512 * 1024);
    read_range(path, offset, end, false)
}

fn read_range(path: &Path, start: u64, end: u64, align_line: bool) -> LogChunk {
    let mut buf = Vec::new();
    if let Ok(mut f) = std::fs::File::open(path) {
        if f.seek(SeekFrom::Start(start)).is_ok() {
            let _ = f.take(end - start).read_to_end(&mut buf);
        }
    }
    let mut content = String::from_utf8_lossy(&buf).to_string();
    if align_line && start > 0 {
        if let Some(i) = content.find('\n') {
            content = content[i + 1..].to_string();
        }
    }
    LogChunk { content, offset: end, reset: align_line }
}

pub fn clear(path: &Path) -> std::io::Result<()> {
    std::fs::write(path, b"")
}

fn source(id: &str, label: &str, group: &str, path: PathBuf) -> LogSource {
    LogSource {
        size: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
        id: id.into(),
        label: label.into(),
        group: group.into(),
        path: path.to_string_lossy().to_string(),
    }
}

impl Core {
    pub fn log_sources(&self) -> Vec<LogSource> {
        let logs = self.paths.logs();
        let mut out = vec![
            source("nginx-error", "Nginx errors", "Web server", logs.join("nginx-error.log")),
            source("nginx-access", "Nginx access", "Web server", logs.join("nginx-access.log")),
            source("nginx", "Nginx process", "Web server", logs.join("nginx.log")),
        ];
        for (minor, _) in crate::php::installed_minors(&self.paths) {
            out.push(source(&format!("php{minor}-errors"), &format!("PHP {minor} errors"), "PHP", logs.join(format!("php{minor}-errors.log"))));
            out.push(source(&format!("php{minor}-fcgi"), &format!("PHP {minor} FastCGI"), "PHP", logs.join(format!("php{minor}-fcgi.log"))));
        }
        for s in self.catalog().services.iter().filter(|s| s.category != "webserver") {
            let p = crate::services::log_path(&self.paths, &s.id);
            if p.exists() {
                out.push(source(&s.id, &s.name, "Services", p));
            }
        }
        let cfg = self.config();
        for site in crate::sites::list(&self.paths, &cfg) {
            let dir = Path::new(&site.path).join("storage").join("logs");
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut files: Vec<PathBuf> = rd
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("log"))
                    .collect();
                files.sort();
                for f in files.into_iter().rev().take(5) {
                    let fname = f.file_name().unwrap_or_default().to_string_lossy().to_string();
                    out.push(source(&format!("site-{}-{fname}", site.name), &format!("{} · {fname}", site.domain), "Sites", f));
                }
            }
        }
        out
    }
}
