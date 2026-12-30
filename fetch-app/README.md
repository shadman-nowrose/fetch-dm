# Fetch

A fast, quiet download manager for Windows, built with Rust and Tauri. No nag popups and no hijacking every click.

## Features

- Segmented downloading with 4, 8 or 16 connections
- Pause, resume and cancel, including after closing the app
- Starts over if the file changed on the server
- Download history saved in SQLite
- Light and dark themes that follow Windows, with a manual override
- Right-click **Download with Fetch** in Chrome, Edge and Brave
- Signed in-app updates
- A command-line version that shares the same engine

## Install

1. Download the latest `Fetch_x.y.z_x64-setup.exe` from the Releases page.
2. Run it. The installer isn't code-signed, so Windows may warn you. Choose **More info**, then **Run anyway**, if you trust this project.

Later updates: **Settings → Check for updates**.

### Browser extension

1. Download or clone this repository.
2. Open `chrome://extensions` (or `edge://extensions`, `brave://extensions`).
3. Turn on **Developer mode**, click **Load unpacked** and select the `extension` folder.

## Build from source

You need Rust, Node.js (LTS) and the Visual Studio C++ Build Tools.

```powershell
# Command line
cargo run -- <url>

# Desktop app
cd fetch-app
npm install
npm run tauri dev
```

## Project layout

| Path | Contents |
|---|---|
| `src/` | Download engine and command-line tool |
| `fetch-app/` | Tauri desktop app |
| `extension/` | Browser extension |
| `release.ps1` | Builds and signs a release |

## Security notes

- Updates are verified against a public key built into the app. The private key is kept out of this repository.
- Any website can trigger a `fetch-dm://` link, so these links only fill in the URL box. Nothing downloads until you click **Download**.
- The extension asks only for the context menu permission.

## Roadmap

See [ROADMAP.md](ROADMAP.md). Next: auto-sorting and a speed limiter.
