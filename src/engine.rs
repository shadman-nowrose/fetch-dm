use anyhow::{bail, Result};
use std::io::SeekFrom;
use std::sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LIMIT: AtomicU64 = AtomicU64::new(0); // bytes per second, 0 = unlimited
static NEXT: Mutex<Option<Instant>> = Mutex::new(None);

pub fn set_speed_limit(bytes_per_second: u64) {
    LIMIT.store(bytes_per_second, Relaxed);
}

// Each chunk books a time slot, then waits for it to pass
pub async fn throttle(bytes: usize) {
    let limit = LIMIT.load(Relaxed);
    if limit == 0 {
        return;
    }
    let wait = {
        let mut next = NEXT.lock().unwrap();
        let now = Instant::now();
        let start = next.map_or(now, |t| t.max(now));
        let end = start + Duration::from_secs_f64(bytes as f64 / limit as f64);
        *next = Some(end);
        end - now
    };
    tokio::time::sleep(wait).await;
}

pub fn split_ranges(size: u64, parts: u64) -> Vec<(u64, u64)> {
    let parts = parts.min(size).max(1);
    let chunk = size / parts;
    (0..parts)
        .map(|i| {
            let start = i * chunk;
            let end = if i == parts - 1 { size.saturating_sub(1) } else { start + chunk - 1 };
            (start, end)
        })
        .collect()
}

pub async fn download_piece(url: String, path: String, start: u64, end: u64, done: Arc<AtomicU64>) -> Result<()> {
    let note = format!("{path}.{start}");
    let mut received: u64 = tokio::fs::read_to_string(&note)
        .await
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let length = end - start + 1;
    done.fetch_add(received.min(length), Relaxed); // count resumed bytes
    if received >= length {
        return Ok(());
    }
    let from = start + received;

    let mut response = reqwest::Client::new()
        .get(&url)
        .header("Range", format!("bytes={from}-{end}"))
        .send()
        .await?
        .error_for_status()?;
    if response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        bail!("Server ignored the range request");
    }

    let mut file = tokio::fs::OpenOptions::new().write(true).open(&path).await?;
    file.seek(SeekFrom::Start(from)).await?;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        file.flush().await?;
        received += chunk.len() as u64;
        done.fetch_add(chunk.len() as u64, Relaxed);
        tokio::fs::write(&note, received.to_string()).await?;
        throttle(chunk.len()).await;
    }

    if received != length {
        bail!("Piece is incomplete");
    }
    Ok(())
}