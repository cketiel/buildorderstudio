# Draws the application icon (assets/app.ico): a central axis with cards
# alternating on each side, in the interface's category colours. Each size is
# drawn on its own (not scaled) so it stays sharp.
#
# Usage: scripts\make-app-icon.ps1

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $root 'assets\app.ico'
$preview = Join-Path $root 'assets\app-icon-preview.png'

function Color([int]$rgb, [int]$a = 255) { [Drawing.Color]::FromArgb($a, ($rgb -shr 16) -band 255, ($rgb -shr 8) -band 255, $rgb -band 255) }

function RoundedPath([float]$x, [float]$y, [float]$w, [float]$h, [float]$r) {
    $p = [Drawing.Drawing2D.GraphicsPath]::new()
    $d = 2 * $r
    $p.AddArc($x, $y, $d, $d, 180, 90)
    $p.AddArc($x + $w - $d, $y, $d, $d, 270, 90)
    $p.AddArc($x + $w - $d, $y + $h - $d, $d, $d, 0, 90)
    $p.AddArc($x, $y + $h - $d, $d, $d, 90, 90)
    $p.CloseFigure()
    $p
}

function Draw-Icon([int]$size) {
    $bmp = [Drawing.Bitmap]::new($size, $size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([Drawing.Color]::Transparent)
    $u = $size / 16.0

    # Background: dark rounded square with a subtle border.
    $bg = RoundedPath (0.5 * $u) (0.5 * $u) (15 * $u) (15 * $u) (3.4 * $u)
    $g.FillPath([Drawing.SolidBrush]::new((Color 0x161b22)), $bg)
    if ($size -ge 32) { $g.DrawPath([Drawing.Pen]::new((Color 0x30363d), [Math]::Max(1, 0.35 * $u)), $bg) }

    # Central axis.
    $axis = [Drawing.Pen]::new((Color 0x6e7681), [Math]::Max(1, 0.7 * $u))
    $g.DrawLine($axis, 8 * $u, 2.6 * $u, 8 * $u, 13.4 * $u)

    # Alternating cards: building, unit, upgrade, tech.
    $cards = @(
        @{ left = $true;  y = 3.0;  c = 0x58a6ff },
        @{ left = $false; y = 5.6;  c = 0x3fb950 },
        @{ left = $true;  y = 8.2;  c = 0xd29922 },
        @{ left = $false; y = 10.8; c = 0xbc8cff }
    )
    $h = 2.0
    foreach ($k in $cards) {
        $x = if ($k.left) { 2.4 } else { 9.1 }
        $card = RoundedPath ($x * $u) ($k.y * $u) (4.5 * $u) ($h * $u) (0.7 * $u)
        $g.FillPath([Drawing.SolidBrush]::new((Color $k.c)), $card)
        # Dot on the axis at the card's height.
        $r = 0.75 * $u
        $cy = ($k.y + $h / 2) * $u
        $g.FillEllipse([Drawing.SolidBrush]::new((Color $k.c)), 8 * $u - $r, $cy - $r, 2 * $r, 2 * $r)
    }
    $g.Dispose()
    $bmp
}

# ICO made of PNG images (supported at every size since Windows Vista).
$sizes = 16, 20, 24, 32, 40, 48, 64, 256
$images = foreach ($s in $sizes) {
    $bmp = Draw-Icon $s
    $ms = [IO.MemoryStream]::new()
    $bmp.Save($ms, [Drawing.Imaging.ImageFormat]::Png)
    if ($s -eq 256) { $bmp.Save($preview, [Drawing.Imaging.ImageFormat]::Png) }
    $bmp.Dispose()
    , $ms.ToArray()
}
$ico = [IO.MemoryStream]::new()
$w = [IO.BinaryWriter]::new($ico)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
    $s = $sizes[$i]
    $dim = if ($s -ge 256) { 0 } else { $s }
    $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
    $w.Write([uint16]1); $w.Write([uint16]32)
    $w.Write([uint32]$images[$i].Length); $w.Write([uint32]$offset)
    $offset += $images[$i].Length
}
foreach ($img in $images) { $w.Write($img) }
$w.Flush()
[IO.File]::WriteAllBytes($out, $ico.ToArray())
Write-Host "Icon: $out ($((Get-Item $out).Length) bytes)"
