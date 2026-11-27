# Downloads the sidecar binaries Tauri bundles (yt-dlp + deno) into src-tauri/binaries.
# Run once before `npm run tauri dev` / `npm run tauri build`.
$ErrorActionPreference = "Stop"
$dir = Join-Path $PSScriptRoot "..\src-tauri\binaries"
New-Item -ItemType Directory -Force $dir | Out-Null
$triple = "x86_64-pc-windows-msvc"

$ytdlp = Join-Path $dir "yt-dlp-$triple.exe"
if (-not (Test-Path $ytdlp)) {
  Write-Host "Downloading yt-dlp..."
  Invoke-WebRequest "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe" -OutFile $ytdlp
}

$deno = Join-Path $dir "deno-$triple.exe"
if (-not (Test-Path $deno)) {
  Write-Host "Downloading deno..."
  $zip = Join-Path $env:TEMP "deno-$triple.zip"
  Invoke-WebRequest "https://github.com/denoland/deno/releases/latest/download/deno-$triple.zip" -OutFile $zip
  $tmp = Join-Path $env:TEMP "deno-extract"
  Expand-Archive $zip -DestinationPath $tmp -Force
  Move-Item (Join-Path $tmp "deno.exe") $deno -Force
  Remove-Item $zip, $tmp -Recurse -Force
}

Write-Host "Sidecars ready in $dir"
