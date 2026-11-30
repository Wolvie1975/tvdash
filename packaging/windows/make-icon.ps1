# Draw packaging/windows/tvdash.ico from the same shapes as packaging/tvdash.svg
# (viewBox 0 0 128 128). Re-run after changing the SVG:
#
#   powershell -ExecutionPolicy Bypass -File packaging\windows\make-icon.ps1

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function New-RoundRect([single]$x, [single]$y, [single]$w, [single]$h, [single]$r) {
    $p = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = 2 * $r
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    $p
}

function New-IconPng([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $g.PixelOffsetMode = 'HighQuality'
    $g.Clear([System.Drawing.Color]::Transparent)
    $s = $size / 128.0
    $g.ScaleTransform($s, $s)

    $blue = [System.Drawing.ColorTranslator]::FromHtml('#5B9DFF')
    # Screen: dark fill, blue 6-unit stroke.
    $screen = New-RoundRect 8 16 112 72 10
    $g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#14171C'))), $screen)
    $g.DrawPath((New-Object System.Drawing.Pen $blue, 6), $screen)
    # Stand and base.
    $g.FillPath((New-Object System.Drawing.SolidBrush $blue), (New-RoundRect 48 96 32 8 3))
    $g.FillPath((New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#2A2F37'))), (New-RoundRect 32 104 64 8 4))
    # Play triangle.
    $tri = [System.Drawing.PointF[]]@(
        (New-Object System.Drawing.PointF 54, 36),
        (New-Object System.Drawing.PointF 80, 52),
        (New-Object System.Drawing.PointF 54, 68))
    $g.FillPolygon((New-Object System.Drawing.SolidBrush ([System.Drawing.ColorTranslator]::FromHtml('#E8EAED'))), $tri)
    $g.Dispose()

    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    , $ms.ToArray()
}

# ICO container with PNG-compressed frames (supported since Windows Vista).
$sizes = 16, 24, 32, 48, 64, 256
$frames = foreach ($sz in $sizes) { , (New-IconPng $sz) }

$out = New-Object System.IO.MemoryStream
$w = New-Object System.IO.BinaryWriter $out
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $dim = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }   # 0 means 256
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$frames[$i].Length); $w.Write([uint32]$offset)
    $offset += $frames[$i].Length
}
foreach ($f in $frames) { $w.Write($f) }
$w.Flush()

$dest = Join-Path $PSScriptRoot 'tvdash.ico'
[System.IO.File]::WriteAllBytes($dest, $out.ToArray())
Write-Host "wrote $dest ($($out.Length) bytes, sizes $($sizes -join ', '))"
