# Copy the Windows mpv runtime next to target\debug and target\release tvdash.exe,
# so `cargo run` finds libmpv-2.dll (in-window video) and mpv.exe (two-screen mode).
#
#   .\packaging\windows\dev-setup.ps1            # uses .vendor\mpv and .vendor\mpv-dev
#
# Get the runtime from https://github.com/shinchiro/mpv-winbuild-cmake/releases:
#   mpv-x86_64-<date>-git-<hash>.7z      -> extract to .vendor\mpv      (mpv.exe)
#   mpv-dev-x86_64-<date>-git-<hash>.7z  -> extract to .vendor\mpv-dev  (libmpv-2.dll)
# (tar.exe on Windows 11 extracts .7z: tar -xf <file>.7z -C .vendor\mpv)

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$dll = Join-Path $root '.vendor\mpv-dev\libmpv-2.dll'
$mpv = Join-Path $root '.vendor\mpv\mpv.exe'

foreach ($f in $dll, $mpv) {
    if (-not (Test-Path $f)) { throw "missing $f (see the comment at the top of this script)" }
}

foreach ($profile in 'debug', 'release') {
    $dir = Join-Path $root "target\$profile"
    New-Item -ItemType Directory -Force $dir | Out-Null
    Copy-Item $dll, $mpv -Destination $dir -Force
    Write-Host "copied libmpv-2.dll and mpv.exe to $dir"
}
