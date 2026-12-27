use anyhow::{bail, Result};
use std::io::SeekFrom;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};

pub fn split_ranges(size: u64, parts: u64) -> Vec<(u64, u64)> {
    let parts = parts.min(size).max(1); // never more pieces than bytes
    let chunk = size / parts;
    (0..parts)
        .map(|i| {
            let start = i * chunk;
            let end = if i == parts - 1 {
                size.saturating_sub(1) // last piece takes the rest
            } else {
                start + chunk - 1
            };
            (start, end)
        })
        .collect()
}


pub async fn download_piece(url: String, path: String, start: u64, end: u64) -> Result<()> {
    // Read this piece's note; no note means nothing downloaded yet
    let note = format!("{path}.{start}");
    let mut received: u64 = tokio::fs::read_to_string(&note)
        .await
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let length = end - start + 1;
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
        file.flush().await?; // write the data before noting it
        received += chunk.len() as u64;
        tokio::fs::write(&note, received.to_string()).await?;
    }

    if received != length {
        bail!("Piece is incomplete");
    }
    Ok(())
}