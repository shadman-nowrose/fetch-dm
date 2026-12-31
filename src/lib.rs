use anyhow::{bail, Result};
use std::path::Path;
use std::sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc, Mutex};
use tokio::io::AsyncWriteExt;

mod engine;
pub use engine::set_speed_limit;
use engine::{client, download_piece, split_ranges};

// Only one download at a time may pick a file name
static CLAIM: Mutex<()> = Mutex::new(());

#[derive(Default)]
pub struct Progress {
    pub done: Arc<AtomicU64>,
    pub total: AtomicU64,
    pub part: Mutex<String>,
}

pub async fn download(url: &str, dir: &Path) -> Result<String> {
    download_with_progress(url, dir, 8, None, Arc::default()).await
}

pub async fn download_with_progress(url: &str, dir: &Path, parts: u64, custom: Option<&str>, progress: Arc<Progress>) -> Result<String> {
    let url = url.to_string();
    let mut response = client()?.get(&url).send().await?;
    check(&response)?;

    let probe = client()?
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
    let version = probe
        .headers()
        .get("etag")
        .or_else(|| probe.headers().get("last-modified"))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    let name = pick_name(&response, custom);

    // Claim a free name and leave a note saying which link owns it
    let wanted = format!("{url}\n{version}|{parts}");
    let (target, part, tag, previous) = {
        let _lock = CLAIM.lock().unwrap();
        let mut number = 0;
        loop {
            let target = dir.join(numbered(&name, number));
            let part = format!("{}.part", target.display());
            let tag = format!("{part}.tag");
            let previous = std::fs::read_to_string(&tag).unwrap_or_default();
            let ours = previous.lines().next() == Some(url.as_str());
            if !target.exists() && (ours || !Path::new(&part).exists()) {
                std::fs::create_dir_all(dir)?;
                std::fs::write(&tag, &wanted)?;
                if !Path::new(&part).exists() {
                    std::fs::File::create(&part)?;
                }
                break (target, part, tag, previous);
            }
            number += 1;
        }
    };
    *progress.part.lock().unwrap() = part.clone();

    if let Some(size) = size {
        progress.total.store(size, Relaxed);
        let resuming = !version.is_empty()
            && previous == wanted
            && tokio::fs::metadata(&part).await.map(|m| m.len() == size).unwrap_or(false);

        if !resuming {
            remove_notes(&part, size).await;
            tokio::fs::File::create(&part).await?.set_len(size).await?;
        }

        let mut tasks = tokio::task::JoinSet::new();
        for (start, end) in split_ranges(size, parts) {
            tasks.spawn(download_piece(url.clone(), part.clone(), start, end, progress.done.clone()));
        }
        while let Some(result) = tasks.join_next().await {
            result??;
        }
        remove_notes(&part, size).await;
    } else {
        // Fallback: one connection
        progress.total.store(response.content_length().unwrap_or(0), Relaxed);
        let mut file = tokio::fs::File::create(&part).await?;
        while let Some(chunk) = response.chunk().await? {
            file.write_all(&chunk).await?;
            progress.done.fetch_add(chunk.len() as u64, Relaxed);
            engine::throttle(chunk.len()).await;
        }
        file.flush().await?;
    }

    tokio::fs::rename(&part, &target).await?;
    mark_from_internet(&target);
    let _ = tokio::fs::remove_file(&tag).await;
    Ok(target.display().to_string())
}

// Turns server answers into messages people understand
fn check(response: &reqwest::Response) -> Result<()> {
    match response.status().as_u16() {
        401 | 403 => bail!("The site refused this link. It may have expired or need you to log in."),
        404 | 410 => bail!("File not found. The link may be old or mistyped."),
        429 => bail!("The site says there were too many requests. Try again later."),
        code if code >= 400 => bail!("The server returned an error ({code})."),
        _ => {}
    }
    let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("");
    let path = response.url().path().to_lowercase();
    if header("content-type").starts_with("text/html")
        && !header("content-disposition").starts_with("attachment")
        && !path.ends_with(".html")
        && !path.ends_with(".htm")
    {
        bail!("This link opens a web page, not a file. Copy the direct download link.");
    }
    Ok(())
}

// Windows' "Mark of the Web": zone 3 means the file came from the internet
fn mark_from_internet(file: &Path) {
    if cfg!(windows) {
        let stream = format!("{}:Zone.Identifier", file.display());
        let _ = std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
}

// The user's name wins; otherwise the server's, otherwise the link's
fn pick_name(response: &reqwest::Response, custom: Option<&str>) -> String {
    let server = response
        .headers()
        .get("content-disposition")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').find_map(|p| p.trim().strip_prefix("filename=")))
        .map(|v| clean_name(v.trim_matches('"')))
        .filter(|n| !n.is_empty());
    let from_link = response
        .url()
        .path_segments()
        .and_then(|mut p| p.next_back())
        .map(clean_name)
        .filter(|n| !n.is_empty());
    let suggested = server.or(from_link).unwrap_or_else(|| "download.bin".to_string());

    match custom.map(clean_name).filter(|c| !c.is_empty()) {
        Some(chosen) => match (Path::new(&chosen).extension(), Path::new(&suggested).extension()) {
            (None, Some(ext)) => format!("{chosen}.{}", ext.to_string_lossy()),
            _ => chosen,
        },
        None => suggested,
    }
}

// file.zip, file (1).zip, file (2).zip ...
fn numbered(name: &str, number: u32) -> String {
    if number == 0 {
        return name.to_string();
    }
    let path = Path::new(name);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    match path.extension() {
        Some(ext) => format!("{stem} ({number}).{}", ext.to_string_lossy()),
        None => format!("{stem} ({number})"),
    }
}

// Removes what Windows rejects, so a name can't point to another folder
fn clean_name(name: &str) -> String {
    let cleaned = name
        .chars()
        .map(|c| if c.is_control() || r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .collect::<String>()
        .trim_matches(|c| c == '.' || c == ' ')
        .to_string();
    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if reserved { format!("_{cleaned}") } else { cleaned }
}

/// Deletes a partial download and its notes
pub async fn discard(part: &str) {
    if let Ok(meta) = tokio::fs::metadata(part).await {
        remove_notes(part, meta.len()).await;
    }
    let _ = tokio::fs::remove_file(format!("{part}.tag")).await;
    let _ = tokio::fs::remove_file(part).await;
}

async fn remove_notes(part: &str, size: u64) {
    for parts in [4, 8, 16] {
        for (start, _) in split_ranges(size, parts) {
            let _ = tokio::fs::remove_file(format!("{part}.{start}")).await;
        }
    }
}