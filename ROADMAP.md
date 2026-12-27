# Fetch Roadmap

A fast, quiet download manager for Windows, built in Rust.

## Milestones

### 0.1 Single-file download
- [x] `fetch <url>` streams a file to disk and shows progress
- [x] Bad URLs and HTTP errors show clear messages

### 0.2 Segmented downloading
- [x] Split files using HTTP Range requests
- [x] Fall back to one connection when ranges aren't supported

### 0.3 Pause, resume and recovery
- [x] Pause and resume a download
- [x] Recover after a crash with a matching checksum

### 0.4 Desktop window
- [x] Tauri app with a URL box, download list and progress
- [x] CLI and app share the same engine

### 0.5 Queue, history and settings
- [x] Downloads survive restarts (SQLite)
- [x] Choose the download folder and connection count

### 0.6 Installer and updates
- [ ] Windows installer published on GitHub Releases
- [ ] Signed in-app updates (keep the private key out of the repo)

### 0.7 Browser extension
- [ ] Right-click "Download with Fetch"
- [ ] Optional automatic catching

### 0.8 Speed limits and sorting
- [ ] Speed limiter
- [ ] Auto-sort files into folders

### 0.9 Beta
- [ ] Testers try it and report bugs
- [ ] Security review

### 1.0 Public release
- [ ] User documentation and demo GIF
- [ ] Benchmarks and architecture diagram
