use anyhow::{bail, Result};
use std::io::SeekFrom;
use std::sync::{atomic::{AtomicU64, Ordering::Relaxed}, Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};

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
    done.fetch_add(received.min(length), Relaxed); // count resumed bytes once

    let mut failures = 0;
    while received < length {
        let before = received;
        if let Err(error) = fetch_range(&url, &path, &note, start, end, &mut received, &done).await {
            // Progress since the last try resets the count
            failures = if received > before { 1 } else { failures + 1 };
            if failures > 5 {
                return Err(error);
            }
            eprintln!("Retry {failures} for piece at {start}: {error:#}");
            tokio::time::sleep(Duration::from_secs(failures * 2)).await;
        }
    }
    Ok(())
}

// One attempt at downloading what is left of a piece
async fn fetch_range(
    url: &str,
    path: &str,
    note: &str,
    start: u64,
    end: u64,
    received: &mut u64,
    done: &AtomicU64,
) -> Result<()> {
    let from = start + *received;
    // Give up on a connection that goes silent, so it can be retried
    let client = client()?;
    let mut response = client
        .get(url)
        .header("Range", format!("bytes={from}-{end}"))
        .send()
        .await?
        .error_for_status()?;
    if response.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        bail!("Server ignored the range request");
    }

    let mut file = tokio::fs::OpenOptions::new().write(true).open(path).await?;
    file.seek(SeekFrom::Start(from)).await?;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        file.flush().await?;
        *received += chunk.len() as u64;
        done.fetch_add(chunk.len() as u64, Relaxed);
        tokio::fs::write(note, received.to_string()).await?;
        throttle(chunk.len()).await;
    }

    if *received != end - start + 1 {
        bail!("Connection ended early");
    }
    Ok(())
}


// Every request goes through this, so servers see the same browser-like client
pub fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Fetch")
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
}