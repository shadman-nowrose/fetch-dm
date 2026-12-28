$ErrorActionPreference = "Stop"
$app = "$PSScriptRoot\fetch-app"
$version = (Get-Content "$app\src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version

$env:TAURI_SIGNING_PRIVATE_KEY = "$HOME\.tauri\fetch.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Read-Host "Key password"

Set-Location $app
npm run tauri build
if ($LASTEXITCODE -ne 0) { throw "Build failed" }

$folder = "$app\src-tauri\target\release\bundle\nsis"
$file = "Fetch_${version}_x64-setup.exe"
$json = @{
  version = $version
  platforms = @{
    "windows-x86_64" = @{
      signature = (Get-Content "$folder\$file.sig" -Raw).Trim()
      url = "https://github.com/shadman-nowrose/fetch-dm/releases/download/v$version/$file"
    }
  }
} | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText("$folder\latest.json", $json)
explorer $folder