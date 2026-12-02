# Install tvdash for the current user on Windows (no admin needed).
#
#   .\packaging\windows\install.ps1              install / update
#   .\packaging\windows\install.ps1 -Autostart   also start tvdash at sign-in
#   .\packaging\windows\install.ps1 -Uninstall   remove it (config, sign-ins and browser profile are kept)
#
# Run it from the project folder after `cargo build --release` (with the mpv runtime in
# .vendor\, see dev-setup.ps1), or from an unpacked Windows zip, which ships everything
# next to this script. If PowerShell refuses to run scripts:
#   powershell -ExecutionPolicy Bypass -File .\packaging\windows\install.ps1

param(
    [switch]$Autostart,
    [switch]$Uninstall,
    [switch]$Relaunch
)

$ErrorActionPreference = 'Stop'

$dest = Join-Path $env:LOCALAPPDATA 'Programs\tvdash'
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'tvdash.lnk'
$startup = Join-Path ([Environment]::GetFolderPath('Startup')) 'tvdash.lnk'

function Stop-IfRunning {
    $running = Get-Process -Name tvdash -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($dest, [StringComparison]::OrdinalIgnoreCase) }
    if ($running) {
        throw "tvdash is running from $dest. Quit it (Settings > Quit tvdash) and run this again."
    }
}

if ($Uninstall) {
    Stop-IfRunning
    foreach ($p in $startMenu, $startup) { if (Test-Path $p) { Remove-Item $p -Force } }
    if (Test-Path $dest) { Remove-Item $dest -Recurse -Force }
    Write-Host "tvdash removed. Kept: $env:APPDATA\tvdash (config), $env:LOCALAPPDATA\tvdash (browser profile, log),"
    Write-Host "and its sign-ins in Windows Credential Manager (entries named tvdash)."
    exit 0
}

# Where the files come from: a zip ships them next to this script; in the
# project folder they're the release build and .vendor\.
$here = $PSScriptRoot
$repo = Resolve-Path (Join-Path $here '..\..') -ErrorAction SilentlyContinue
if (Test-Path (Join-Path $here 'tvdash.exe')) {
    $files = @{
        exe      = Join-Path $here 'tvdash.exe'
        libmpv   = Join-Path $here 'libmpv-2.dll'
        mpv      = Join-Path $here 'mpv.exe'
        backPill = Join-Path $here 'back-pill'
        icon     = Join-Path $here 'tvdash.ico'
    }
} else {
    $files = @{
        exe      = Join-Path $repo 'target\release\tvdash.exe'
        libmpv   = Join-Path $repo '.vendor\mpv-dev\libmpv-2.dll'
        mpv      = Join-Path $repo '.vendor\mpv\mpv.exe'
        backPill = Join-Path $repo 'extras\back-pill'
        icon     = Join-Path $here 'tvdash.ico'
    }
}
if (-not (Test-Path $files.exe)) {
    throw "No release build at $($files.exe). Build it first:  cargo build --release -j 2"
}

Stop-IfRunning
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item $files.exe, $files.icon -Destination $dest -Force

# mpv runtime: libmpv-2.dll plays video inside tvdash; mpv.exe is the two-screen player.
$missing = @()
foreach ($k in 'libmpv', 'mpv') {
    if (Test-Path $files[$k]) { Copy-Item $files[$k] -Destination $dest -Force } else { $missing += $files[$k] }
}

# The Back-to-tvdash pill (browser extension), loaded unpacked from here.
$pillDest = Join-Path $dest 'back-pill'
New-Item -ItemType Directory -Force $pillDest | Out-Null
Copy-Item (Join-Path $files.backPill '*') -Destination $pillDest -Recurse -Force

function New-Shortcut([string]$path) {
    $shell = New-Object -ComObject WScript.Shell
    $lnk = $shell.CreateShortcut($path)
    $lnk.TargetPath = Join-Path $dest 'tvdash.exe'
    $lnk.WorkingDirectory = $dest
    $lnk.IconLocation = (Join-Path $dest 'tvdash.exe') + ',0'
    $lnk.Description = 'TV dashboard: Plex, Jellyfin and streaming on the TV'
    $lnk.Save()
}
New-Shortcut $startMenu
Write-Host "Installed $dest and the 'tvdash' Start menu entry."

if ($Autostart) {
    New-Shortcut $startup
    Write-Host 'tvdash will start when you sign in.'
} elseif (Test-Path $startup) {
    # Keep an existing autostart pointing at the new copy.
    New-Shortcut $startup
}

# What tvdash needs at runtime; warn rather than fail.
Write-Host 'Checking runtime dependencies:'
$ok = $true
foreach ($m in $missing) {
    Write-Host "  ! missing $m"
    Write-Host '    Plex/Jellyfin playback needs it. See packaging\windows\dev-setup.ps1 for where to get it.'
    $ok = $false
}
$browsers = @(
    "$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe",
    "${env:ProgramFiles(x86)}\BraveSoftware\Brave-Browser\Application\brave.exe",
    "$env:LOCALAPPDATA\BraveSoftware\Brave-Browser\Application\brave.exe",
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"
)
$browser = $browsers | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($browser) {
    Write-Host "  streaming browser: $browser"
    if ($browser -notmatch 'brave') {
        Write-Host '    (the Back-to-tvdash pill may not load outside Brave; Brave is recommended)'
    }
} else {
    Write-Host '  ! no Brave, Edge or Chrome found: streaming tiles will not open.'
    $ok = $false
}
if ($ok) { Write-Host '  all good' }
Write-Host ''
Write-Host 'Start it from the Start menu, or:'
Write-Host "  & '$dest\tvdash.exe'             (add --windowed to try it without full screen)"

if ($Relaunch) {
    Start-Process -FilePath (Join-Path $dest 'tvdash.exe') -WorkingDirectory $dest
}
