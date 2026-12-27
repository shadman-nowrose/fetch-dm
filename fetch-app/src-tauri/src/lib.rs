use std::collections::HashMap;
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex};
use std::time::Duration;
use tauri::{Emitter, Manager, State};
use tokio::sync::Notify;

#[derive(Default)]
struct Jobs {
    stops: Mutex<HashMap<u32, Arc<Notify>>>,
    parts: Mutex<HashMap<u32, String>>,
}

#[tauri::command]
async fn download_file(app: tauri::AppHandle, jobs: State<'_, Jobs>, id: u32, url: String) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let progress = Arc::new(fetch_dm::Progress::default());
    let done = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(Notify::new());
    jobs.stops.lock().unwrap().insert(id, stop.clone());

    let (p, d, window) = (progress.clone(), done.clone(), app.clone());
    std::thread::spawn(move || {
        while !d.load(Relaxed) {
            let _ = window.emit("progress", (id, p.done.load(Relaxed), p.total.load(Relaxed)));
            std::thread::sleep(Duration::from_millis(200));
        }
    });

    // Whichever finishes first wins: the download, or a stop request
    let result = tokio::select! {
        r = fetch_dm::download_with_progress(&url, &dir, progress.clone()) => r.map_err(|e| format!("{e:#}")),
        _ = stop.notified() => Err("stopped".to_string()),
    };
    done.store(true, Relaxed);
    jobs.stops.lock().unwrap().remove(&id);
    let part = progress.part.lock().unwrap().clone();
    jobs.parts.lock().unwrap().insert(id, part);
    result
}

#[tauri::command]
fn stop_download(jobs: State<'_, Jobs>, id: u32) {
    if let Some(stop) = jobs.stops.lock().unwrap().get(&id) {
        stop.notify_one();
    }
}

#[tauri::command]
async fn discard_download(jobs: State<'_, Jobs>, id: u32) -> Result<(), String> {
    let part = jobs.parts.lock().unwrap().remove(&id);
    if let Some(part) = part.filter(|p| !p.is_empty()) {
        fetch_dm::discard(&part).await;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(Jobs::default())
        .invoke_handler(tauri::generate_handler![download_file, stop_download, discard_download])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}