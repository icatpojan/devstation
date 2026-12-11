use std::fs::File;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use futures_util::StreamExt;

pub type ProgressFn = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;

/// Streams `url` into `dest` (written via a `.part` file).
pub async fn download(client: &reqwest::Client, url: &str, dest: &Path, progress: ProgressFn) -> Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let resp = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("request failed: {url}"))?;
    if !resp.status().is_success() {
        bail!("download failed ({}) for {url}", resp.status());
    }
    let total = resp.content_length();
    let part = dest.with_extension("part");
    let mut file = File::create(&part)?;
    let mut stream = resp.bytes_stream();
    let mut done: u64 = 0;
    let mut last = Instant::now();
    progress(0, total);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("download interrupted")?;
        file.write_all(&chunk)?;
        done += chunk.len() as u64;
        if last.elapsed().as_millis() > 200 {
            progress(done, total);
            last = Instant::now();
        }
    }
    file.flush()?;
    drop(file);
    progress(done, total);
    std::fs::rename(&part, dest)?;
    Ok(())
}

/// Extracts a zip archive. When `strip_root` is true and every entry lives
/// under one common top-level folder, that folder is removed.
pub fn extract_zip(archive: &Path, dest: &Path, strip_root: bool) -> Result<()> {
    let file = File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file).context("invalid zip archive")?;

    let mut names: Vec<PathBuf> = Vec::with_capacity(zip.len());
    for i in 0..zip.len() {
        let f = zip.by_index(i)?;
        names.push(f.enclosed_name().unwrap_or_default());
    }
    let root = if strip_root { common_root(&names) } else { None };

    std::fs::create_dir_all(dest)?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let Some(name) = f.enclosed_name() else { continue };
        let rel = match &root {
            Some(r) => match name.strip_prefix(r) {
                Ok(p) => p.to_path_buf(),
                Err(_) => continue,
            },
            None => name,
        };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let out = dest.join(&rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out)?;
        } else {
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut w = File::create(&out).with_context(|| format!("cannot write {}", out.display()))?;
            std::io::copy(&mut f, &mut w)?;
        }
    }
    Ok(())
}

fn common_root(names: &[PathBuf]) -> Option<PathBuf> {
    let mut root: Option<PathBuf> = None;
    let mut has_nested = false;
    for n in names {
        let mut comps = n.components();
        let first = match comps.next() {
            Some(Component::Normal(c)) => PathBuf::from(c),
            _ => return None,
        };
        if comps.next().is_some() {
            has_nested = true;
        }
        match &root {
            None => root = Some(first),
            Some(r) if *r != first => return None,
            _ => {}
        }
    }
    if has_nested {
        root
    } else {
        None
    }
}

/// Finds a file by (case-insensitive) name anywhere below `root`.
pub fn find_file(root: &Path, name: &str) -> Option<PathBuf> {
    let lname = name.to_lowercase();
    walkdir::WalkDir::new(root)
        .max_depth(5)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .find(|e| e.file_name().to_string_lossy().to_lowercase() == lname)
        .map(|e| e.into_path())
}

/// Downloads `url` into the cache file `archive` and extracts it to `target`
/// atomically (a `.partial` directory is renamed on success).
pub async fn install_archive(
    client: &reqwest::Client,
    url: &str,
    archive: &Path,
    target: &Path,
    progress: ProgressFn,
) -> Result<()> {
    let archive = archive.to_path_buf();
    if !archive.exists() {
        download(client, url, &archive, progress).await?;
    }
    let partial = target.with_extension("partial");
    let _ = std::fs::remove_dir_all(&partial);
    let (a, p) = (archive.clone(), partial.clone());
    let res = tokio::task::spawn_blocking(move || extract_zip(&a, &p, true)).await?;
    if let Err(e) = res {
        let _ = std::fs::remove_file(&archive); // corrupted cache
        let _ = std::fs::remove_dir_all(&partial);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(target);
    std::fs::rename(&partial, target)?;
    Ok(())
}
