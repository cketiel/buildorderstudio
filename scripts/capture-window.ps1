# Opens the app with a replay, saves a PNG of its window and closes it.
#
# Usage: scripts\capture-window.ps1 [-Replay <file.rep>] -Out <capture.png> [-Lang <code>] [-Keys <keys>]
#
# Without -Replay the app shows its start page. The app keeps its settings in
# a temporary file (BUILDORDERSTUDIO_SETTINGS), so the user's own are left alone.
# -Lang picks the interface language (en, es); by default, the system one.
# -Keys is sent with SendKeys before the capture (for example "v" or "{PGDN}{PGDN}").
# -Size sets the window size in physical pixels ("900,700").
# -Folder sets the folder the explorer shows (for example tests\corpus, so a
# screenshot does not show your own replays).

param(
    [string]$Replay,
    [Parameter(Mandatory)][string]$Out,
    [string]$Exe = (Join-Path (Split-Path $PSScriptRoot -Parent) 'target\release\buildorderstudio.exe'),
    [string]$Lang,
    [int]$WaitMs = 800,
    [string]$Keys,
    # Window size in physical pixels, "width,height" (by default, the app's own).
    [string]$Size,
    # Folder the explorer shows (by default, StarCraft's replays folder).
    [string]$Folder
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Win {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
    // DWMWA_EXTENDED_FRAME_BOUNDS (9): the visible frame, without the invisible resize borders.
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RECT r, int size);
}
'@

$arguments = @()
if ($Replay) { $arguments += "`"$Replay`"" }
if ($Lang) { $arguments = @('--lang', $Lang) + $arguments }
$env:BUILDORDERSTUDIO_SETTINGS = Join-Path $env:TEMP 'buildorderstudio-capture-settings.ini'
$settings = if ($Folder) { "replays_dir=$((Resolve-Path $Folder).Path)" } else { '' }
Set-Content -Path $env:BUILDORDERSTUDIO_SETTINGS -Value $settings -Encoding UTF8
$p = if ($arguments) { Start-Process $Exe -ArgumentList $arguments -PassThru } else { Start-Process $Exe -PassThru }
try {
    $deadline = (Get-Date).AddSeconds(5)
    while ($p.MainWindowHandle -eq 0 -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 50; $p.Refresh() }
    $h = $p.MainWindowHandle
    # Top-left corner of the screen, so no other window or the taskbar covers it
    # (SWP_NOSIZE | SWP_NOZORDER).
    if ($Size) {
        $w, $hh = $Size.Split(',') | ForEach-Object { [int]$_ }
        [void][Win]::SetWindowPos($h, [IntPtr]::Zero, 16, 16, $w, $hh, 0x0004)
    } else {
        [void][Win]::SetWindowPos($h, [IntPtr]::Zero, 16, 16, 0, 0, 0x0005)
    }
    Start-Sleep -Milliseconds $WaitMs
    $r = New-Object Win+RECT
    if ([Win]::DwmGetWindowAttribute($h, 9, [ref]$r, 16) -ne 0) { [void][Win]::GetWindowRect($h, [ref]$r) }
    # Screen copy (PrintWindow on GPU content left processes hanging).
    [void][Win]::SetForegroundWindow($h)
    Start-Sleep -Milliseconds 150
    if ($Keys) {
        [System.Windows.Forms.SendKeys]::SendWait($Keys)
        Start-Sleep -Milliseconds 700
    }
    $bmp = [Drawing.Bitmap]::new($r.Right - $r.Left, $r.Bottom - $r.Top)
    $g = [Drawing.Graphics]::FromImage($bmp)
    $g.CopyFromScreen($r.Left, $r.Top, 0, 0, $bmp.Size)
    $g.Dispose()
    $bmp.Save($Out, [Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    Write-Host "Screenshot: $Out"
} finally {
    if (-not $p.HasExited) { $p.CloseMainWindow() | Out-Null; Start-Sleep -Milliseconds 200; if (-not $p.HasExited) { $p.Kill() } }
}
