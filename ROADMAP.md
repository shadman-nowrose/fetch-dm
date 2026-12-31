# Fetch Roadmap

A fast, quiet download manager for Windows, built in Rust.

## Done

### 0.1 to 0.3: Engine
- [x] Single-file download with progress and clear HTTP errors
- [x] Segmented downloading, with a fallback when ranges aren't supported
- [x] Pause, resume and crash recovery

### 0.4 to 0.6: App
- [x] Tauri desktop window sharing the CLI engine
- [x] History, download folder and connection settings
- [x] Windows installer and signed in-app updates

### 0.7 to 0.8: Integration
- [x] Right-click "Download with Fetch"
- [x] Automatic download catching
- [x] Speed limiter and auto-sorting

## 0.9 Beta
- [ ] Testers try it and report bugs
- [x] Security review

## Quick wins
- [ ] Clear messages for refused links, expired links and web pages
- [ ] Browser-like User-Agent
- [ ] App version in Settings
- [ ] Clear completed downloads
- [ ] Search box
- [ ] Open file button

## 1.0 Public release
- [ ] Fix tester bugs
- [ ] User documentation and demo GIF
- [ ] Benchmarks and architecture diagram

## Later
- [ ] Notification when a download finishes
- [ ] System tray
- [ ] Download queue
- [ ] Paste several links at once
- [ ] SHA256 checksum check
- [ ] Time remaining and speed graph
- [ ] Scheduled downloads
- [ ] Browser cookies for logged-in downloads
- [ ] Video box for unprotected streams
- [ ] Extension in the Chrome and Edge stores
- [ ] Code signing
