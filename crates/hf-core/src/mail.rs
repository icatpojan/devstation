//! Built-in mail catcher: a tiny SMTP server that stores every message
//! locally instead of delivering it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use mail_parser::{MessageParser, MimeHeaders};
use serde::Serialize;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

#[derive(Serialize, Clone, Debug)]
pub struct MailSummary {
    pub id: String,
    pub from: String,
    pub to: Vec<String>,
    pub subject: String,
    pub date: DateTime<Utc>,
    pub size: usize,
    pub has_html: bool,
    pub attachments: usize,
    pub read: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Attachment {
    pub name: String,
    pub content_type: String,
    pub size: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct MailDetail {
    pub summary: MailSummary,
    pub text: Option<String>,
    pub html: Option<String>,
    pub headers: Vec<(String, String)>,
    pub attachments: Vec<Attachment>,
    pub raw: String,
}

pub struct MailStore {
    dir: PathBuf,
    items: RwLock<Vec<MailSummary>>,
    pub running: RwLock<Option<String>>,
    stop_tx: Mutex<Option<oneshot::Sender<()>>>,
}

fn summarize(id: &str, raw: &[u8], envelope_to: &[String], date: DateTime<Utc>) -> MailSummary {
    let parsed = MessageParser::default().parse(raw);
    let (from, to, subject, has_html, attachments) = match &parsed {
        Some(m) => {
            let from = m
                .from()
                .and_then(|a| a.first())
                .map(|a| match (&a.name, &a.address) {
                    (Some(n), Some(e)) => format!("{n} <{e}>"),
                    (None, Some(e)) => e.to_string(),
                    (Some(n), None) => n.to_string(),
                    _ => String::new(),
                })
                .unwrap_or_default();
            let mut to: Vec<String> = m
                .to()
                .map(|a| a.iter().filter_map(|x| x.address.as_ref().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            if to.is_empty() {
                to = envelope_to.to_vec();
            }
            (
                from,
                to,
                m.subject().unwrap_or("(no subject)").to_string(),
                m.html_body_count() > 0 && m.body_html(0).is_some(),
                m.attachment_count(),
            )
        }
        None => (String::new(), envelope_to.to_vec(), "(unparseable message)".into(), false, 0),
    };
    MailSummary { id: id.to_string(), from, to, subject, date, size: raw.len(), has_html, attachments, read: false }
}

impl MailStore {
    pub fn open(dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let mut items = vec![];
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.filter_map(|e| e.ok()) {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("eml") {
                    continue;
                }
                let id = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
                let raw = std::fs::read(&p).unwrap_or_default();
                let date: DateTime<Utc> = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .map(DateTime::<Utc>::from)
                    .unwrap_or_else(|_| Utc::now());
                let mut s = summarize(&id, &raw, &[], date);
                s.read = dir.join(format!("{id}.read")).exists();
                items.push(s);
            }
        }
        items.sort_by(|a: &MailSummary, b| b.date.cmp(&a.date));
        Ok(Self {
            dir,
            items: RwLock::new(items),
            running: RwLock::new(None),
            stop_tx: Mutex::new(None),
        })
    }

    pub fn list(&self) -> Vec<MailSummary> {
        self.items.read().unwrap().clone()
    }

    pub fn unread(&self) -> usize {
        self.items.read().unwrap().iter().filter(|m| !m.read).count()
    }

    fn store(&self, raw: Vec<u8>, to: Vec<String>) -> Result<()> {
        let id = format!("{}-{}", Utc::now().format("%Y%m%d%H%M%S"), &uuid::Uuid::new_v4().to_string()[..8]);
        std::fs::write(self.dir.join(format!("{id}.eml")), &raw)?;
        let s = summarize(&id, &raw, &to, Utc::now());
        self.items.write().unwrap().insert(0, s);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<MailDetail> {
        let path = self.dir.join(format!("{}.eml", sanitize_id(id)));
        let raw = std::fs::read(&path).context("message not found")?;
        let _ = std::fs::write(self.dir.join(format!("{}.read", sanitize_id(id))), b"");
        let mut summary = None;
        for m in self.items.write().unwrap().iter_mut() {
            if m.id == id {
                m.read = true;
                summary = Some(m.clone());
            }
        }
        let summary = summary.unwrap_or_else(|| summarize(id, &raw, &[], Utc::now()));
        let parsed = MessageParser::default().parse(&raw[..]);
        let (text, html, headers, attachments) = match &parsed {
            Some(m) => {
                let headers = m
                    .headers()
                    .iter()
                    .map(|h| {
                        let name = h.name().to_string();
                        let start = h.offset_start() as usize;
                        let end = (h.offset_end() as usize).min(raw.len());
                        let value = String::from_utf8_lossy(&raw[start.min(end)..end]).trim().to_string();
                        (name, value)
                    })
                    .collect();
                let attachments = m
                    .attachments()
                    .map(|a| Attachment {
                        name: a.attachment_name().unwrap_or("attachment").to_string(),
                        content_type: a
                            .content_type()
                            .map(|c| format!("{}/{}", c.ctype(), c.subtype().unwrap_or("")))
                            .unwrap_or_default(),
                        size: a.contents().len(),
                    })
                    .collect();
                (
                    m.body_text(0).map(|t| t.to_string()),
                    if m.html_body_count() > 0 { m.body_html(0).map(|t| t.to_string()) } else { None },
                    headers,
                    attachments,
                )
            }
            None => (None, None, vec![], vec![]),
        };
        Ok(MailDetail { summary, text, html, headers, attachments, raw: String::from_utf8_lossy(&raw).to_string() })
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let id = sanitize_id(id);
        let _ = std::fs::remove_file(self.dir.join(format!("{id}.eml")));
        let _ = std::fs::remove_file(self.dir.join(format!("{id}.read")));
        self.items.write().unwrap().retain(|m| m.id != id);
        Ok(())
    }

    pub fn clear(&self) -> Result<()> {
        if let Ok(rd) = std::fs::read_dir(&self.dir) {
            for e in rd.filter_map(|e| e.ok()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        self.items.write().unwrap().clear();
        Ok(())
    }
}

fn sanitize_id(id: &str) -> String {
    id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect()
}

/// Stops the running SMTP catcher if active.
pub fn stop_smtp(store: &MailStore) {
    if let Some(tx) = store.stop_tx.lock().unwrap().take() {
        let _ = tx.send(());
    }
    *store.running.write().unwrap() = None;
}

/// Runs the SMTP catcher on 127.0.0.1:`port` until `stop_smtp` is called.
pub async fn run_smtp(store: Arc<MailStore>, port: u16) -> Result<()> {
    stop_smtp(&store);
    let (tx, mut rx) = oneshot::channel::<()>();
    *store.stop_tx.lock().unwrap() = Some(tx);

    let listener = TcpListener::bind(("127.0.0.1", port))
        .await
        .with_context(|| format!("cannot listen on SMTP port {port}"))?;
    *store.running.write().unwrap() = Some(format!("127.0.0.1:{port}"));
    loop {
        tokio::select! {
            _ = &mut rx => {
                *store.running.write().unwrap() = None;
                return Ok(());
            }
            res = listener.accept() => {
                let (sock, _) = res?;
                let store = store.clone();
                tokio::spawn(async move {
                    let _ = session(store, sock).await;
                });
            }
        }
    }
}

async fn session(store: Arc<MailStore>, sock: tokio::net::TcpStream) -> Result<()> {
    let (r, mut w) = sock.into_split();
    let mut r = BufReader::new(r);
    w.write_all(b"220 devstation ESMTP mail catcher\r\n").await?;
    let mut rcpt: Vec<String> = vec![];
    let mut line = Vec::new();
    loop {
        line.clear();
        if r.read_until(b'\n', &mut line).await? == 0 {
            return Ok(());
        }
        let cmdline = String::from_utf8_lossy(&line).trim_end().to_string();
        let upper = cmdline.to_ascii_uppercase();
        let reply: &[u8] = if upper.starts_with("EHLO") {
            b"250-devstation\r\n250-SIZE 104857600\r\n250-8BITMIME\r\n250-AUTH PLAIN LOGIN\r\n250 SMTPUTF8\r\n"
        } else if upper.starts_with("HELO") {
            b"250 devstation\r\n"
        } else if upper.starts_with("AUTH PLAIN") {
            if upper.trim() == "AUTH PLAIN" {
                w.write_all(b"334 \r\n").await?;
                line.clear();
                r.read_until(b'\n', &mut line).await?;
            }
            b"235 2.7.0 Authentication successful\r\n"
        } else if upper.starts_with("AUTH LOGIN") {
            if upper.trim() == "AUTH LOGIN" {
                w.write_all(b"334 VXNlcm5hbWU6\r\n").await?;
                line.clear();
                r.read_until(b'\n', &mut line).await?;
            }
            w.write_all(b"334 UGFzc3dvcmQ6\r\n").await?;
            line.clear();
            r.read_until(b'\n', &mut line).await?;
            b"235 2.7.0 Authentication successful\r\n"
        } else if upper.starts_with("MAIL FROM") {
            rcpt.clear();
            b"250 OK\r\n"
        } else if upper.starts_with("RCPT TO") {
            let addr = cmdline[8..].trim().trim_start_matches(':').trim().trim_matches(['<', '>']).to_string();
            rcpt.push(addr);
            b"250 OK\r\n"
        } else if upper == "DATA" {
            w.write_all(b"354 End data with <CR><LF>.<CR><LF>\r\n").await?;
            let mut data: Vec<u8> = Vec::new();
            loop {
                line.clear();
                if r.read_until(b'\n', &mut line).await? == 0 {
                    return Ok(());
                }
                if line == b".\r\n" || line == b".\n" {
                    break;
                }
                if line.starts_with(b"..") {
                    data.extend_from_slice(&line[1..]);
                } else {
                    data.extend_from_slice(&line);
                }
            }
            store.store(data, std::mem::take(&mut rcpt))?;
            b"250 OK: message captured by DevStation\r\n"
        } else if upper == "RSET" {
            rcpt.clear();
            b"250 OK\r\n"
        } else if upper == "NOOP" {
            b"250 OK\r\n"
        } else if upper == "QUIT" {
            w.write_all(b"221 Bye\r\n").await?;
            return Ok(());
        } else if upper.starts_with("STARTTLS") {
            b"454 TLS not available\r\n"
        } else {
            b"502 Command not implemented\r\n"
        };
        w.write_all(reply).await?;
    }
}
