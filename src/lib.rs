use anyhow::{bail, Result};
use std::path::Path;
use tokio::io::AsyncWriteExt;
use std::sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc};

#[derive(Default)]
pub struct Progress {
    pub part: std::sync::Mutex<String>,
    pub done: Arc<AtomicU64>,
    pub total: AtomicU64,
}

mod engine;
use engine::{download_piece, split_ranges};

/// Downloads `url` into `dir` and returns where the file was saved
pub async fn download(url: &str, dir: &Path) -> Result<String> {
    download_with_progress(url, dir, Arc::default()).await
}

pub async fn download_with_progress(url: &str, dir: &Path, progress: Arc<Progress>) -> Result<String> {
    let url = url.to_string();
    let mut response = reqwest::get(&url).await?.error_for_status()?;

    let probe = reqwest::Client::new()
        .get(&url)
        .header("Range", "bytes=0-0")
        .send()
        .await?;
    let size: Option<u64> = if probe.status() == reqwest::StatusCode::PARTIAL_CONTENT {
        probe
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|v| v.parse().ok())
    } else {
        None
    };

    let name: String = response
        .url()
        .path_segments()
        .and_then(|mut parts| parts.next_back())
        .filter(|s| !s.is_empty())
        .unwrap_or("download.bin")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "._-%".contains(c) { c } else { '_' })
        .collect();

    let target = dir.join(&name);
    if target.exists() {
        bail!("{name} already exists");
    }
    let part = format!("{}.part", target.display());
    *progress.part.lock().unwrap() = part.clone();
    let saved = target.display().to_string();

    if let Some(size) = size {
        progress.total.store(size, Relaxed);
        let version = probe
            .headers()
            .get("etag")
            .or_else(|| probe.headers().get("last-modified"))
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let tag = format!("{part}.tag");
        let same_version = !version.is_empty()
            && tokio::fs::read_to_string(&tag).await.map(|t| t == version).unwrap_or(false);
        let resuming = same_version
            && tokio::fs::metadata(&part).await.map(|m| m.len() == size).unwrap_or(false);

        if resuming {
            println!("Resuming");
        } else {
            for (start, _) in split_ranges(size, 8) {
                let _ = tokio::fs::remove_file(format!("{part}.{start}")).await;
            }
            tokio::fs::File::create(&part).await?.set_len(size).await?;
            tokio::fs::write(&tag, &version).await?;
        }

        let mut tasks = tokio::task::JoinSet::new();
        for (start, end) in split_ranges(size, 8) {
            tasks.spawn(download_piece(url.clone(), part.clone(), start, end, progress.done.clone()));
        }
        let mut finished = 0;
        while let Some(result) = tasks.join_next().await {
            result??;
            finished += 1;
            println!("Finished {finished} pieces");
        }

        for (start, _) in split_ranges(size, 8) {
            let _ = tokio::fs::remove_file(format!("{part}.{start}")).await;
        }
        let _ = tokio::fs::remove_file(&tag).await;
        tokio::fs::rename(&part, &target).await?;
        return Ok(saved);
    }

    // Fallback: one connection
    let mut file = tokio::fs::File::create(&part).await?;
    progress.total.store(response.content_length().unwrap_or(0), Relaxed);
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        progress.done.fetch_add(chunk.len() as u64, Relaxed);
    }
    file.flush().await?;
    drop(file);
    tokio::fs::rename(&part, &target).await?;
    println!();
    Ok(saved)
}


/// Deletes a partial download and its notes
pub async fn discard(part: &str) {
    if let Ok(meta) = tokio::fs::metadata(part).await {
        for (start, _) in split_ranges(meta.len(), 8) {
            let _ = tokio::fs::remove_file(format!("{part}.{start}")).await;
        }
    }
    let _ = tokio::fs::remove_file(format!("{part}.tag")).await;
    let _ = tokio::fs::remove_file(part).await;
}