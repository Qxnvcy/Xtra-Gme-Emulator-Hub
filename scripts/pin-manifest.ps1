# Maintainer tool: download a release file once and print the SHA-256 and size
# to paste into a manifest's "source" block.
#
#   .\scripts\pin-manifest.ps1 -Url https://github.com/mgba-emu/mgba/releases/download/0.10.5/mGBA-0.10.5-win64.7z
#
# Only https:// addresses are accepted. The file is deleted afterwards.
# Always take the URL from the emulator's official release page, and check
# that you are pinning the hash of the file you meant to.

param(
    [Parameter(Mandatory = $true)][string]$Url
)

$ErrorActionPreference = 'Stop'

if ($Url -notmatch '^https://') { throw "Only https:// URLs are allowed." }

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("xtra-gme-pin-" + [guid]::NewGuid().ToString('N') + ".bin")
try {
    Write-Host "Downloading $Url ..."
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -Uri $Url -OutFile $tmp -UseBasicParsing -MaximumRedirection 5
    $item = Get-Item $tmp
    $hash = (Get-FileHash -Algorithm SHA256 -Path $tmp).Hash.ToLowerInvariant()
    Write-Host ""
    Write-Host ("Size:    {0:N0} bytes ({1:N1} MB)" -f $item.Length, ($item.Length / 1MB))
    Write-Host "SHA-256: $hash"
    Write-Host ""
    Write-Host "Manifest source block:"
    Write-Host ('  "source": {{ "url": "{0}", "archive": "7z", "sha256": "{1}" }}' -f $Url, $hash)
    Write-Host '  (set "archive" to "zip" or "7z" to match the file)'
}
finally {
    if (Test-Path $tmp) { Remove-Item $tmp -Force }
}
