use anyhow::{bail, Context, Result};
use std::io::Write;
use std::path::Path;
use tokio::io::AsyncWriteExt;

#[tokio::main]
async fn main() -> Result<()> {
    // 1. Read the URL from the command line
    let url = std::env::args().nth(1).context("Usage: fetch <url>")?;

        // 2. Ask the server for the file; 404 and similar become errors
    let mut response = reqwest::get(&url).await?.error_for_status()?;

    // NEW: ask for only the first byte to test range support
    let probe = reqwest::Client::new()
        .get(&url)
        .header("Range", "bytes=0-0")
        .send()
        .await?;
        // A size is only known here if the server honoured the range
    let size: Option<u64> = if probe.status() == reqwest::StatusCode::PARTIAL_CONTENT {
        probe
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next()) // text after the "/"
            .and_then(|v| v.parse().ok())
    } else {
        None
    };

    match size {
        Some(n) => println!("Pieces: {:?}", split_ranges(n, 8)),
        None => println!("Using a single connection"),
    }

    // 3. Pick a safe file name from the end of the URL
    let name: String = response
        .url()
        .path_segments()
        .and_then(|mut parts| parts.next_back())
        .filter(|s| !s.is_empty())
        .unwrap_or("download.bin")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "._-%".contains(c) { c } else { '_' })
        .collect();

    if Path::new(&name).exists() {
        bail!("{name} already exists");
    }

    // 4. Write to a .part file until the download finishes
    let part = format!("{name}.part");
    let mut file = tokio::fs::File::create(&part).await?;
    let total = response.content_length(); // may be unknown
    let mut done: u64 = 0;

    // 5. The download loop
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        done += chunk.len() as u64;
        match total {
            Some(t) if t > 0 => print!("\r{done} / {t} bytes ({}%)", done * 100 / t),
            _ => print!("\r{done} bytes"),
        }
        std::io::stdout().flush()?;
    }

    // 6. Make sure everything is written, then rename
    file.flush().await?;
    drop(file);
    tokio::fs::rename(&part, &name).await?;
    println!("\nSaved {name}");
    Ok(())
 
}

fn split_ranges(size: u64, parts: u64) -> Vec<(u64, u64)> {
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