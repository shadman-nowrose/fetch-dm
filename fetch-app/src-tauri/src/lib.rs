use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc};
use std::time::Duration;
use tauri::{Emitter, Manager};

#[tauri::command]
async fn download_file(app: tauri::AppHandle, id: u32, url: String) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let progress = Arc::new(fetch_dm::Progress::default());
    let stop = Arc::new(AtomicBool::new(false));

    let (p, s, window) = (progress.clone(), stop.clone(), app.clone());
    std::thread::spawn(move || {
        while !s.load(Relaxed) {
            let _ = window.emit("progress", (id, p.done.load(Relaxed), p.total.load(Relaxed)));
            std::thread::sleep(Duration::from_millis(200));
        }
    });

    let result = fetch_dm::download_with_progress(&url, &dir, progress).await;
    stop.store(true, Relaxed);
    result.map_err(|e| format!("{e:#}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![download_file])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}