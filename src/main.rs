use anyhow::{Context, Result};
use std::path::Path;

#[tokio::main]
async fn main() -> Result<()> {
    let url = std::env::args().nth(1).context("Usage: fetch <url>")?;
    let saved = fetch_dm::download(&url, Path::new(".")).await?;
    println!("Saved {saved}");
    Ok(())
}