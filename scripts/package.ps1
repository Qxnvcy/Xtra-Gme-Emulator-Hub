# Builds the app and produces the portable zip.
#
#   release\Xtra-Gme-Emulator-Hub-<version>-win64.zip   what you upload to GitHub
#   release\Xtra-Gme-Emulator-Hub\                      a local run copy (kept between builds;
#                                                       your emulators/games in it are never touched)
#
# Usage (from the repo root):  .\scripts\package.ps1

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)

# The one place the shipped name lives: the exe, the folder inside the zip,
# the zip itself, and the local run copy all use it.
$appName = 'Xtra-Gme-Emulator-Hub'
$exeName = "$appName.exe"

$version = (Get-Content package.json -Raw | ConvertFrom-Json).version

npm run tauri build -- --no-bundle
if ($LASTEXITCODE -ne 0) { throw "tauri build failed (exit $LASTEXITCODE)" }

# Cargo names the built exe after the crate (see src-tauri/Cargo.toml).
$builtExe = Join-Path (Get-Location) 'src-tauri\target\release\xtra-gme-emulator-hub.exe'
if (-not (Test-Path $builtExe)) { throw "built exe not found: $builtExe" }

$release = Join-Path (Get-Location) 'release'
$stage   = Join-Path $release "stage\$appName"
$zip     = Join-Path $release "$appName-$version-win64.zip"

# 1. Clean staging copy for the zip (no user data in here, ever).
if (Test-Path (Join-Path $release 'stage')) { Remove-Item (Join-Path $release 'stage') -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'Emulators') | Out-Null
New-Item -ItemType Directory -Force (Join-Path $stage 'Games') | Out-Null
Copy-Item $builtExe (Join-Path $stage $exeName)
# The bundled fonts' license requires shipping their notice with each copy.
Copy-Item 'LICENSE' (Join-Path $stage 'LICENSE.txt')
Copy-Item 'THIRD_PARTY_LICENSES.md' (Join-Path $stage 'THIRD_PARTY_LICENSES.md')

Set-Content -Path (Join-Path $stage 'Emulators\README.txt') -Encoding utf8 -Value @'
Each emulator gets its own folder in here (for example Emulators\mgba\).
Copy an emulator's files into its folder so the emulator's .exe sits directly inside it.
The Emulators tab in the app shows the exact folder name and file it expects.
'@
Set-Content -Path (Join-Path $stage 'Games\README.txt') -Encoding utf8 -Value @'
Put your own game files in this folder (or in any subfolder).
The app scans it every time it starts. It does not include or download games.
'@

# 2. Zip it (top-level folder inside the zip is the app name).
#    Entries are written with forward slashes (the zip standard) so the archive
#    extracts correctly everywhere; Windows PowerShell's own zip helpers don't.
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
if (Test-Path $zip) { Remove-Item $zip -Force }
$stageParent = Split-Path $stage -Parent
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    Get-ChildItem $stage -Recurse -File | ForEach-Object {
        $entry = $_.FullName.Substring($stageParent.Length + 1).Replace('\', '/')
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $archive, $_.FullName, $entry, [System.IO.Compression.CompressionLevel]::Optimal)
    }
}
finally { $archive.Dispose() }

# 3. Refresh the local run copy: new exe only, existing Emulators/Games/Data stay.
$local = Join-Path $release $appName
New-Item -ItemType Directory -Force (Join-Path $local 'Emulators') | Out-Null
New-Item -ItemType Directory -Force (Join-Path $local 'Games') | Out-Null
$updatedRunCopy = $true
try {
    Copy-Item $builtExe (Join-Path $local $exeName) -Force -ErrorAction Stop
}
catch {
    $updatedRunCopy = $false
}

Write-Host ""
Write-Host "Zip:        $zip"
if ($updatedRunCopy) {
    Write-Host "Run copy:   $(Join-Path $local $exeName)"
}
else {
    Write-Host "Run copy:   NOT updated - the app is still running. Close it, then run this script again" -ForegroundColor Yellow
    Write-Host "            (or copy $builtExe over the run copy by hand)." -ForegroundColor Yellow
}
