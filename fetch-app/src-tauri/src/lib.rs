use rusqlite::{params, Connection};
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex};
use std::{collections::HashMap, time::Duration};
use tauri::{Emitter, Manager, State};
use tokio::sync::Notify;

#[derive(Default)]
struct Jobs(Mutex<HashMap<u32, Arc<Notify>>>);
struct Db(Mutex<Connection>);

impl Db {
    fn run(&self, sql: &str, values: impl rusqlite::Params) {
        if let Err(e) = self.0.lock().unwrap().execute(sql, values) {
            eprintln!("database error: {e}");
        }
    }
}

fn sort_file(path: String) -> String {
    let from = std::path::Path::new(&path);
    let ext = from.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let folder = match ext.as_str() {
        "mp4" | "mkv" | "mov" | "avi" | "webm" => "Videos",
        "mp3" | "wav" | "flac" | "m4a" => "Music",
        "pdf" | "docx" | "xlsx" | "pptx" | "txt" => "Documents",
        "exe" | "msi" => "Programs",
        "zip" | "rar" | "7z" | "gz" | "iso" => "Archives",
        "jpg" | "jpeg" | "png" | "gif" | "webp" => "Images",
        _ => return path,
    };
    let (Some(parent), Some(name)) = (from.parent(), from.file_name()) else { return path };
    let to = parent.join(folder).join(name);
    // Never overwrite; if anything fails, leave the file where it is
    if !to.exists() && std::fs::create_dir_all(parent.join(folder)).is_ok() && std::fs::rename(from, &to).is_ok() {
        to.display().to_string()
    } else {
        path
    }
}

#[tauri::command]
async fn download_file(app: tauri::AppHandle, jobs: State<'_, Jobs>, db: State<'_, Db>, id: u32, url: String, folder: Option<String>, connections: u64, sort:bool, name: Option<String>, picked: Option<String>) -> Result<String, String> {
    // A paused download stays in its original folder
    let old: String = db.0.lock().unwrap()
        .query_row("SELECT part FROM downloads WHERE url = ?1", [&url], |r| r.get(0))
        .unwrap_or_default();
    let old = std::path::PathBuf::from(old);
    let home = match folder {
        Some(f) => std::path::PathBuf::from(f),
        None => app.path().download_dir().map_err(|e| e.to_string())?,
    };
    // A paused download keeps its folder and name
    let (dir, name) = match (old.exists(), old.parent(), old.file_stem()) {
        (true, Some(p), Some(s)) => (p.to_path_buf(), Some(s.to_string_lossy().into_owned())),
        _ => (picked.map(std::path::PathBuf::from).unwrap_or_else(|| home.clone()), name),
    };
    // Saved as "paused", so closing the app mid-download restores it that way
    db.run("INSERT INTO downloads (url) VALUES (?1) ON CONFLICT(url) DO UPDATE SET state = 'paused'", [&url]);

    let progress = Arc::new(fetch_dm::Progress::default());
    let done = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(Notify::new());
    jobs.0.lock().unwrap().insert(id, stop.clone());

    let (p, d, window, link) = (progress.clone(), done.clone(), app.clone(), url.clone());
    std::thread::spawn(move || {
        let mut part_saved = false;
        while !d.load(Relaxed) {
            let part = p.part.lock().unwrap().clone();
            if !part_saved && !part.is_empty() {
                window.state::<Db>().run("UPDATE downloads SET part = ?1 WHERE url = ?2", [&part, &link]);
                part_saved = true;
            }
            let _ = window.emit("progress", (id, p.done.load(Relaxed), p.total.load(Relaxed)));
            std::thread::sleep(Duration::from_millis(200));
        }
    });

    let result = tokio::select! {
        r = fetch_dm::download_with_progress(&url, &dir, connections.clamp(1, 16), name.as_deref(), progress.clone()) => r.map_err(|e| format!("{e:#}")),
        _ = stop.notified() => Err("stopped".to_string()),
    };
    done.store(true, Relaxed);
    jobs.0.lock().unwrap().remove(&id);

    let result = result.map(|path| if sort && dir == home { sort_file(path) } else { path });
    let (state, saved) = match &result {
        Ok(path) => ("done", path.clone()),
        Err(e) if e == "stopped" => ("paused", String::new()),
        Err(_) => ("error", String::new()),
    };
    let part = progress.part.lock().unwrap().clone();
    db.run(
        "UPDATE downloads SET state = ?1, saved = ?2, part = CASE WHEN ?3 = '' THEN part ELSE ?3 END WHERE url = ?4",
        params![state, saved, part, url],
    );
    result
}

#[tauri::command]
fn stop_download(jobs: State<'_, Jobs>, id: u32) {
    if let Some(stop) = jobs.0.lock().unwrap().get(&id) {
        stop.notify_one();
    }
}


#[tauri::command]
async fn discard_download(db: State<'_, Db>, url: String) -> Result<(), String> {
    let part: String = db.0.lock().unwrap()
        .query_row("SELECT part FROM downloads WHERE url = ?1 AND state != 'done'", [&url], |r| r.get(0))
        .unwrap_or_default();
    if !part.is_empty() {
        fetch_dm::discard(&part).await;
    }
    db.run("DELETE FROM downloads WHERE url = ?1", [&url]);
    Ok(())
}

#[tauri::command]
fn history(db: State<'_, Db>) -> Result<Vec<(String, String, String)>, String> {
    let conn = db.0.lock().unwrap();
    let mut stmt = conn
        .prepare("SELECT url, state, saved FROM downloads ORDER BY rowid")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?;
    let list: Result<Vec<(String, String, String)>, rusqlite::Error> = rows.collect();
    list.map_err(|e| e.to_string())
}

#[tauri::command]
fn set_speed_limit(bytes_per_second: u64) {
    fetch_dm::set_speed_limit(bytes_per_second);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[tauri::command]
fn file_size(path: String) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Jobs::default())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let conn = Connection::open(dir.join("fetch.db"))?;
            conn.execute(
                "CREATE TABLE IF NOT EXISTS downloads (
                    url TEXT PRIMARY KEY,
                    state TEXT NOT NULL DEFAULT 'paused',
                    saved TEXT NOT NULL DEFAULT '',
                    part TEXT NOT NULL DEFAULT '')",
                [],
            )?;
            app.manage(Db(Mutex::new(conn)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![download_file, stop_download, discard_download, history, set_speed_limit, file_size])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}