# Install the newest Flashboard desktop release on Windows (separate from jev-code).
#
#   irm https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.ps1 | iex
#   .\install-flashboard.ps1 [-Silent]
#
# Downloads the NSIS installer from the newest `flashboard-v*` GitHub release, verifies
# its SHA-256 checksum, and runs it (per-user install, no administrator prompt required).
param([switch]$Silent)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$repo = 'putraridho/jev-switch'
$releases = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=30" -Headers @{ 'User-Agent' = 'flashboard-installer' }
$rel = $releases | Where-Object { $_.tag_name -match '^flashboard-v[0-9]' } | Select-Object -First 1
if (-not $rel) { throw "could not find a Flashboard release on $repo" }

$tag = [string]$rel.tag_name
$version = $tag -replace '^flashboard-v', ''
$asset = "Flashboard_${version}_x64-setup.exe"
$base = "https://github.com/$repo/releases/download/$tag"

$work = Join-Path ([IO.Path]::GetTempPath()) ("flashboard-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    Write-Host "downloading Flashboard $version for windows-x86_64"
    $installer = Join-Path $work $asset
    $shaFile = Join-Path $work "$asset.sha256"
    Invoke-WebRequest -Uri "$base/$asset" -OutFile $installer
    Invoke-WebRequest -Uri "$base/$asset.sha256" -OutFile $shaFile

    $want = ((Get-Content $shaFile -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
    $got = (Get-FileHash -Path $installer -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($want -ne $got) {
        throw "checksum mismatch (expected $want, got $got); nothing was installed"
    }

    Write-Host "starting Flashboard $version installer"
    if ($Silent) {
        Start-Process -FilePath $installer -ArgumentList '/S' -Wait
    } else {
        Start-Process -FilePath $installer -Wait
    }
} finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
