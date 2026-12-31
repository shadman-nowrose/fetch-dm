use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;

// Answers one request, with or without range support
fn answer(mut stream: TcpStream, data: &[u8], ranges: bool) {
    let mut request = Vec::new();
    let mut byte = [0u8; 1];
    while !request.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).unwrap_or(0) == 0 {
            return;
        }
        request.push(byte[0]);
    }
    let request = String::from_utf8_lossy(&request).to_lowercase();
    let range = request
        .lines()
        .find_map(|l| l.strip_prefix("range: bytes="))
        .and_then(|r| r.trim().split_once('-'))
        .filter(|_| ranges);

    let (status, extra, body) = match range {
        Some((a, b)) => {
            let (a, b): (usize, usize) = (a.parse().unwrap(), b.parse().unwrap());
            let extra = format!("Content-Range: bytes {a}-{b}/{}\r\n", data.len());
            ("206 Partial Content", extra, &data[a..=b])
        }
        None => ("200 OK", String::new(), data),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\n{extra}ETag: \"v1\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    // The client may hang up early, so write errors are fine
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn serve(data: Vec<u8>, ranges: bool) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/data.bin", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let data = data.clone();
            std::thread::spawn(move || answer(stream, &data, ranges));
        }
    });
    url
}

fn sample() -> Vec<u8> {
    (0..100_003u32).map(|i| (i % 251) as u8).collect()
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("fetch-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test]
async fn segmented_download_matches() {
    let url = serve(sample(), true);
    let saved = fetch_dm::download(&url, &folder("ranges")).await.unwrap();
    assert_eq!(std::fs::read(saved).unwrap(), sample());
}

#[tokio::test]
async fn works_when_ranges_are_refused() {
    let url = serve(sample(), false);
    let saved = fetch_dm::download(&url, &folder("no-ranges")).await.unwrap();
    assert_eq!(std::fs::read(saved).unwrap(), sample());
}

#[tokio::test]
async fn duplicates_are_numbered() {
    let url = serve(sample(), true);
    let dir = folder("duplicates");
    fetch_dm::download(&url, &dir).await.unwrap();
    let second = fetch_dm::download(&url, &dir).await.unwrap();
    assert!(second.ends_with("data (1).bin"));
}

#[tokio::test]
async fn a_name_cannot_escape_the_folder() {
    let url = serve(sample(), true);
    let dir = folder("escape");
    let saved = fetch_dm::download_with_progress(&url, &dir, 8, Some("..\\evil"), Default::default())
        .await
        .unwrap();
    assert_eq!(PathBuf::from(saved).parent().unwrap(), dir.as_path());
}