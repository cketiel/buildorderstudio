# Builds the icon atlas embedded in the executable.
#
# Takes the 128x128 command icons (cmdicons.<n>-*.png), scales them to $Size px
# and lays them out on a grid. Units and buildings use their ID as the icon
# number; techs and upgrades use the tables below. The item list is read from
# crates/replay/src/data.rs so it is not duplicated.
#
# Outputs: assets/icons/atlas.bin, assets/icons/atlas-preview.png and the
# generated app/src/ui/icon_map.rs.
#
# Usage: scripts\make-icons.ps1 -Source <folder with cmdicons.*.png>

param(
    [Parameter(Mandatory)][string]$Source,
    [int]$Size = 64,
    [int]$Columns = 16
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path $PSScriptRoot -Parent
$data = Get-Content (Join-Path $root 'crates\replay\src\data.rs') -Raw

$techIcons = @{ 0=237; 1=240; 2=241; 3=243; 4=95; 5=30; 6=97; 7=242; 8=251; 9=252; 10=252; 11=259; 12=109; 13=40; 14=111; 15=265; 16=302; 17=267; 18=115; 19=275; 20=277; 21=280; 22=278; 23=104; 24=366; 25=368; 27=274; 28=118; 29=119; 30=373; 31=381; 32=377; 34=122 }
$upgradeIcons = @{ 0=292; 1=293; 2=291; 3=297; 4=298; 5=303; 6=304; 7=288; 8=289; 9=290; 10=299; 11=300; 12=301; 13=305; 14=306; 15=310; 16=238; 17=287; 19=248; 20=249; 21=256; 22=284; 23=285; 24=261; 25=262; 26=296; 27=263; 28=264; 29=266; 30=341; 31=294; 32=295; 33=281; 34=307; 35=314; 36=315; 37=316; 38=317; 39=276; 40=318; 41=319; 42=320; 43=321; 44=322; 47=383; 49=385; 51=384; 52=379; 53=378; 54=380 }

$techStart = $data.IndexOf('pub const TECHS')
$upgradeStart = $data.IndexOf('pub const UPGRADES')
$units = [regex]::Matches($data.Substring(0, $techStart), '\b[ub]\((\d+),') | ForEach-Object { [int]$_.Groups[1].Value }
$techs = [regex]::Matches($data.Substring($techStart, $upgradeStart - $techStart), '\b(?:r|lv)\((0x[0-9a-f]+),') | ForEach-Object { [Convert]::ToInt32($_.Groups[1].Value, 16) }
$upgrades = [regex]::Matches($data.Substring($upgradeStart), '\b(?:r|lv)\((0x[0-9a-f]+),') | ForEach-Object { [Convert]::ToInt32($_.Groups[1].Value, 16) }

# Icon files by icon number. assets\icons\extra holds icons the game set lacks
# (the Lurker), made to match the others; they win over the source folder.
$files = @{}
foreach ($f in @(Get-ChildItem $Source -Filter 'cmdicons.*.png') + @(Get-ChildItem (Join-Path $root 'assets\icons\extra') -Filter 'cmdicons.*.png')) {
    if ($f.Name -match '^cmdicons\.(\d+)-') { $files[[int]$Matches[1]] = $f.FullName }
}

$entries = [Collections.Generic.List[object]]::new()
$missing = @()
# Missing icons are replaced by the equivalent hero's icon.
# The Lurker's icon is in assets\icons\extra (see docs/ICONS.md).
$unitAlias = @{ 32 = 10; 83 = 81 }   # Firebat -> Gui Montag, Reaver -> Warbringer
$techIcons[5] = 5                     # Siege Mode -> Siege Tank
foreach ($id in $units) { $icon = if ($unitAlias.ContainsKey($id)) { $unitAlias[$id] } else { $id }; $entries.Add(@('UNIT', $id, $icon)) }
foreach ($id in $techs) { $entries.Add(@('TECH', $id, $techIcons[$id])) }
foreach ($id in $upgrades) { $entries.Add(@('UPGRADE', $id, $upgradeIcons[$id])) }

$placed = $entries | Where-Object { $null -ne $_[2] -and $files.ContainsKey([int]$_[2]) }
$missing = $entries | Where-Object { $null -eq $_[2] -or -not $files.ContainsKey([int]$_[2]) }

$rows = [Math]::Ceiling($placed.Count / $Columns)
$atlas = [Drawing.Bitmap]::new($Columns * $Size, $rows * $Size, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [Drawing.Graphics]::FromImage($atlas)
$g.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$g.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::HighQuality
$g.Clear([Drawing.Color]::Transparent)

$map = @{ UNIT = @(); TECH = @(); UPGRADE = @() }
$slot = 0
# An icon shared by several items takes a single slot.
$slotOfIcon = @{}
foreach ($e in $placed) {
    $icon = [int]$e[2]
    if ($slotOfIcon.ContainsKey($icon)) { $map[$e[0]] += "($($e[1]), $($slotOfIcon[$icon]))"; continue }
    $img = [Drawing.Bitmap]::FromFile($files[$icon])
    $x = ($slot % $Columns) * $Size
    $y = [Math]::Floor($slot / $Columns) * $Size
    $dest = [Drawing.Rectangle]::new($x, $y, $Size, $Size)
    # Tech and upgrade icons have a 16 px brick frame and a 6 px gap (out of
    # 128): crop them so they match the unit icons.
    if ($img.GetPixel(3, 3).A -gt 200) {
        $k = $img.Width / 128.0
        $src = [Drawing.Rectangle]::new([int](24 * $k), [int](24 * $k), [int](80 * $k), [int](80 * $k))
        $g.DrawImage($img, $dest, $src, [Drawing.GraphicsUnit]::Pixel)
    } else {
        $g.DrawImage($img, $dest)
    }
    $img.Dispose()
    $slotOfIcon[$icon] = $slot
    $map[$e[0]] += "($($e[1]), $slot)"
    $slot++
}
$g.Dispose()

$assets = Join-Path $root 'assets\icons'
New-Item -ItemType Directory -Force $assets | Out-Null
# Preview PNG to check the atlas by eye (not embedded).
$atlas.Save((Join-Path $assets 'atlas-preview.png'), [Drawing.Imaging.ImageFormat]::Png)

# Embedded format: the icons are greyscale, so two one-byte planes (grey and
# alpha) are stored, deflate-compressed. Header: "BOIA", width u16, height u16.
$w = $atlas.Width; $h = $atlas.Height
$lock = $atlas.LockBits([Drawing.Rectangle]::new(0, 0, $w, $h), [Drawing.Imaging.ImageLockMode]::ReadOnly, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
$bgra = [byte[]]::new($w * $h * 4)
[Runtime.InteropServices.Marshal]::Copy($lock.Scan0, $bgra, 0, $bgra.Length)
$atlas.UnlockBits($lock)
$atlas.Dispose()
$planes = [byte[]]::new($w * $h * 2)
for ($i = 0; $i -lt $w * $h; $i++) {
    $a = $bgra[$i * 4 + 3]
    $planes[$i] = if ($a -eq 0) { 0 } else { [byte](($bgra[$i * 4] + 2 * $bgra[$i * 4 + 1] + $bgra[$i * 4 + 2]) / 4) }
    $planes[$w * $h + $i] = $a
}
$ms = [IO.MemoryStream]::new()
$header = [byte[]]@(0x42, 0x4F, 0x49, 0x41, ($w -band 0xff), ($w -shr 8), ($h -band 0xff), ($h -shr 8))
$ms.Write($header, 0, 8)
$deflate = [IO.Compression.DeflateStream]::new($ms, [IO.Compression.CompressionLevel]::Optimal, $true)
$deflate.Write($planes, 0, $planes.Length)
$deflate.Dispose()
$atlasPath = Join-Path $assets 'atlas.bin'
[IO.File]::WriteAllBytes($atlasPath, $ms.ToArray())
Remove-Item (Join-Path $assets 'atlas.png') -ErrorAction SilentlyContinue

$rs = @"
//! Position of each icon in the atlas, as (ID, slot) pairs.
//!
//! Generated by `scripts/make-icons.ps1`. Do not edit by hand.

/// Side of an icon in the atlas, in pixels.
pub(crate) const ICON_SIZE: u32 = $Size;
/// Icons per row of the atlas.
pub(crate) const COLUMNS: u32 = $Columns;
/// Unit and building ids and their slots.
pub(crate) const UNITS: &[(u16, u16)] = &[$($map.UNIT -join ', ')];
/// Tech ids and their slots.
pub(crate) const TECHS: &[(u8, u16)] = &[$($map.TECH -join ', ')];
/// Upgrade ids and their slots.
pub(crate) const UPGRADES: &[(u8, u16)] = &[$($map.UPGRADE -join ', ')];

"@
[IO.File]::WriteAllText((Join-Path $root 'app\src\ui\icon_map.rs'), $rs, [Text.UTF8Encoding]::new($false))

Write-Host "Icons: $slot  Atlas: $((Get-Item $atlasPath).Length) bytes"
foreach ($m in $missing) { Write-Host "Missing icon: $($m[0]) $($m[1])" }
