# Builds dist\notes-panel.zip, ready to install from File > Plugins... in SolidCraft.
# Needs: Rust with the wasm32-unknown-unknown target, and wasm-tools on PATH.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo build --release --target wasm32-unknown-unknown
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
$out = Join-Path $PSScriptRoot 'dist\notes-panel'
New-Item -ItemType Directory -Force (Join-Path $out 'icons') | Out-Null
wasm-tools component new target/wasm32-unknown-unknown/release/notes_panel.wasm -o (Join-Path $out 'plugin.wasm')
if ($LASTEXITCODE -ne 0) { throw 'wasm-tools failed' }
Copy-Item plugin.json $out -Force
Copy-Item icons\*.svg (Join-Path $out 'icons') -Force
# Zip with forward-slash paths (Compress-Archive in Windows PowerShell 5.1 writes backslashes).
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zip = Join-Path $PSScriptRoot 'dist\notes-panel.zip'
if (Test-Path $zip) { Remove-Item $zip }
$z = [IO.Compression.ZipFile]::Open($zip, 'Create')
try {
    foreach ($f in @('plugin.json', 'plugin.wasm') + (Get-ChildItem icons\*.svg | ForEach-Object { "icons/$($_.Name)" })) {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($z, (Join-Path $out $f), $f)
    }
} finally { $z.Dispose() }
Write-Host "Built $zip"
