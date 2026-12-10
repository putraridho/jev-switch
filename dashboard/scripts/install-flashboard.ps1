# Install the newest Flashboard desktop release on Windows (separate from jev-code).
#
#   irm https://raw.githubusercontent.com/putraridho/jev-switch/main/dashboard/scripts/install-flashboard.ps1 | iex
#   .\install-flashboard.ps1 [-Silent] [-Msi]
#   .\install-flashboard.ps1 -Uninstall
#
# Downloads the installer for this Windows (64-bit or 32-bit) from the newest `flashboard-v*`
# GitHub release, verifies its SHA-256 checksum, and runs it: by default the NSIS .exe
# (per-user install, no administrator prompt), with -Msi the .msi (per-machine, asks for
# administrator approval). Both fetch Microsoft's WebView2 runtime if it is missing.
#
# -Uninstall runs the uninstaller Windows registered for Flashboard (the MSI or NSIS one,
# whichever installed it) and removes a leftover per-user install. Your settings stay.
param([switch]$Silent, [switch]$Msi, [switch]$Uninstall)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$repo = 'putraridho/jev-switch'

# The Flashboard entries Windows lists for this machine and user.
function Get-FlashboardEntries {
    $keys = @(
        'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
        'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*'
    )
    Get-ItemProperty $keys -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -eq 'Flashboard' }
}

if ($Uninstall) {
    $entries = @(Get-FlashboardEntries)
    if ($entries.Count -eq 0) {
        Write-Host 'Flashboard is not registered as installed; removing a leftover per-user copy if one exists'
    }
    $status = 0
    foreach ($entry in $entries) {
        try {
            if ($entry.WindowsInstaller -eq 1) {
                $msiArgs = @('/x', $entry.PSChildName, '/quiet', '/norestart')
                $p = Start-Process msiexec.exe -ArgumentList $msiArgs -Wait -PassThru
                if ($p.ExitCode -ne 0 -and $p.ExitCode -ne 3010) { throw "msiexec exited with $($p.ExitCode)" }
            } elseif ($entry.QuietUninstallString) {
                # NSIS writes a quoted path and its own arguments; cmd /c runs it as registered.
                $p = Start-Process cmd.exe -ArgumentList '/c', $entry.QuietUninstallString -Wait -PassThru
                if ($p.ExitCode -ne 0) { throw "the uninstaller exited with $($p.ExitCode)" }
            } elseif ($entry.UninstallString) {
                $p = Start-Process cmd.exe -ArgumentList '/c', "$($entry.UninstallString) /S" -Wait -PassThru
                if ($p.ExitCode -ne 0) { throw "the uninstaller exited with $($p.ExitCode)" }
            }
            Write-Host 'uninstalled Flashboard'
        } catch {
            Write-Warning "could not uninstall Flashboard: $_"
            $status = 1
        }
    }
    # A per-user NSIS install and its shortcuts live under LOCALAPPDATA.
    $leftover = Join-Path $env:LOCALAPPDATA 'Flashboard'
    if (Test-Path $leftover) {
        Remove-Item $leftover -Recurse -Force -ErrorAction SilentlyContinue
        Write-Host "removed the leftover per-user install in $leftover"
    }
    exit $status
}

$releases = Invoke-RestMethod "https://api.github.com/repos/$repo/releases?per_page=30" -Headers @{ 'User-Agent' = 'flashboard-installer' }
$rel = $releases | Where-Object { $_.tag_name -match '^flashboard-v[0-9]' } | Select-Object -First 1
if (-not $rel) { throw "could not find a Flashboard release on $repo" }

$tag = [string]$rel.tag_name
$version = $tag -replace '^flashboard-v', ''
# 32-bit PowerShell on 64-bit Windows reports x86 and names the real architecture separately.
$cpu = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
$arch = switch ($cpu) {
    'AMD64' { 'x64' }
    'ARM64' { 'x64' }  # Windows 11 on ARM runs x64 programs.
    'x86' { throw 'Flashboard 1.0 is 64-bit only: there is no 32-bit Windows build' }
    default { throw "no prebuilt Flashboard for Windows $cpu" }
}
$asset = if ($Msi) { "Flashboard_${version}_${arch}_en-US.msi" } else { "Flashboard_${version}_${arch}-setup.exe" }
$base = "https://github.com/$repo/releases/download/$tag"

$work = Join-Path ([IO.Path]::GetTempPath()) ("flashboard-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    Write-Host "downloading Flashboard $version for windows-$arch ($asset)"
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
    if ($Msi) {
        $msiArgs = @('/i', "`"$installer`"", $(if ($Silent) { '/quiet' } else { '/passive' }), '/norestart')
        $p = Start-Process msiexec.exe -ArgumentList $msiArgs -Wait -PassThru
        if ($p.ExitCode -ne 0 -and $p.ExitCode -ne 3010) { throw "the MSI failed (msiexec exit code $($p.ExitCode))" }
    } elseif ($Silent) {
        Start-Process -FilePath $installer -ArgumentList '/S' -Wait
    } else {
        Start-Process -FilePath $installer -Wait
    }
} finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
