# Pack the release build into a folder you can copy to a USB drive or another PC:
#
#   .\packaging\windows\bundle.ps1          -> dist\tvdash-<version>-windows-x64\
#   .\packaging\windows\bundle.ps1 -Zip     -> also dist\tvdash-<version>-windows-x64.zip
#   .\packaging\windows\bundle.ps1 -Installer -> also dist\tvdash-<version>-windows-x64-setup.exe
#                                               (needs Inno Setup 6: winget install JRSoftware.InnoSetup)
#
# The folder runs as-is (double-click tvdash.exe) or installs for the current user
# with Install.cmd. No Rust or source is needed on the other PC.
# Needs `cargo build --release` and the mpv runtime in .vendor\ (see docs\windows.md).
# If PowerShell refuses to run scripts:
#   powershell -ExecutionPolicy Bypass -File .\packaging\windows\bundle.ps1

param([switch]$Zip, [switch]$Installer)

$ErrorActionPreference = 'Stop'

$here = $PSScriptRoot
$repo = (Resolve-Path (Join-Path $here '..\..')).Path

$src = [ordered]@{
    exe      = Join-Path $repo 'target\release\tvdash.exe'
    libmpv   = Join-Path $repo '.vendor\mpv-dev\libmpv-2.dll'
    mpv      = Join-Path $repo '.vendor\mpv\mpv.exe'
    backPill = Join-Path $repo 'extras\back-pill'
    icon     = Join-Path $here 'tvdash.ico'
    install  = Join-Path $here 'install.ps1'
}
foreach ($k in $src.Keys) {
    if (-not (Test-Path $src[$k])) {
        if ($k -eq 'exe') { throw "No release build at $($src.exe). Build it first:  cargo build --release -j 2" }
        throw "Missing $($src[$k]). See docs\windows.md (mpv runtime goes in .vendor\)."
    }
}

$version = (Select-String -Path (Join-Path $repo 'Cargo.toml') -Pattern '^version = "(.*)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value
$commit = (& git -C $repo rev-parse --short HEAD 2>$null)
if (-not $commit) { $commit = 'unknown' }

$name = "tvdash-$version-windows-x64"
$out = Join-Path $repo 'dist'
$dest = Join-Path $out $name

if (Test-Path $dest) { Remove-Item $dest -Recurse -Force }
New-Item -ItemType Directory -Force $dest | Out-Null

Copy-Item $src.exe, $src.libmpv, $src.mpv, $src.icon, $src.install -Destination $dest
New-Item -ItemType Directory -Force (Join-Path $dest 'back-pill') | Out-Null
Copy-Item (Join-Path $src.backPill '*') -Destination (Join-Path $dest 'back-pill') -Recurse

# Double-click wrappers so nobody has to deal with execution policy.
$ascii = New-Object System.Text.ASCIIEncoding
[IO.File]::WriteAllText((Join-Path $dest 'Install.cmd'),
    "@echo off`r`npowershell -NoProfile -ExecutionPolicy Bypass -File `"%~dp0install.ps1`" %*`r`npause`r`n", $ascii)
[IO.File]::WriteAllText((Join-Path $dest 'Uninstall.cmd'),
    "@echo off`r`npowershell -NoProfile -ExecutionPolicy Bypass -File `"%~dp0install.ps1`" -Uninstall`r`npause`r`n", $ascii)
Set-Content -Path (Join-Path $dest 'COMMIT') -Value $commit -Encoding ascii

$readme = @"
tvdash $version for Windows 10/11 (x64)   commit $commit

Run without installing
  Double-click tvdash.exe. Works straight from a USB drive.
  Keep all files in this folder together (tvdash.exe needs libmpv-2.dll,
  mpv.exe and back-pill\ next to it).

Install on this PC (current user, no admin)
  Double-click Install.cmd. It copies tvdash to
  %LOCALAPPDATA%\Programs\tvdash and adds a Start menu entry.
  For start-at-sign-in, run from a command prompt:  Install.cmd -Autostart
  To remove: Uninstall.cmd

Settings are stored on the PC, not on the drive
  Config:          %APPDATA%\tvdash\config\config.toml
  Log, browser:    %LOCALAPPDATA%\tvdash\
  Sign-ins:        Windows Credential Manager (entries named tvdash)
  To bring your settings along, copy config.toml to the same place on the new PC.

Streaming tiles need Brave (recommended), Edge or Chrome installed.
Windows may show a SmartScreen warning the first time (unsigned app):
  click "More info" > "Run anyway".
"@
Set-Content -Path (Join-Path $dest 'README.txt') -Value $readme -Encoding ascii

$size = (Get-ChildItem $dest -Recurse -File | Measure-Object Length -Sum).Sum / 1MB
Write-Host ("Wrote {0} ({1:N0} MB, commit {2})" -f $dest, $size, $commit)

if ($Zip) {
    $zipPath = "$dest.zip"
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
    Compress-Archive -Path $dest -DestinationPath $zipPath
    Write-Host "Wrote $zipPath"
}
if ($Installer) {
    $iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source
    if (-not $iscc) {
        $iscc = @(
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
            "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
        ) | Where-Object { Test-Path $_ } | Select-Object -First 1
    }
    if (-not $iscc) { throw 'Inno Setup 6 not found. Install it:  winget install JRSoftware.InnoSetup' }
    & $iscc /Q "/DAppVersion=$version" "/DBundleDir=$dest" "/DOutDir=$out" (Join-Path $here 'tvdash.iss')
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed (exit $LASTEXITCODE)" }
    Write-Host "Wrote $(Join-Path $out "$name-setup.exe")"
}

Write-Host "Copy the folder to the USB drive. On the other PC: run tvdash.exe, or Install.cmd to install."
