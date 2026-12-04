# Opens the app with a replay, saves a PNG of its window and closes it.
#
# Usage: scripts\capture-window.ps1 -Replay <file.rep> -Out <capture.png> [-Lang <code>] [-Keys <keys>]
#
# -Lang picks the interface language (en, es); by default, the system one.
# -Keys is sent with SendKeys before the capture (for example "v" or "{PGDN}{PGDN}").

param(
    [Parameter(Mandatory)][string]$Replay,
    [Parameter(Mandatory)][string]$Out,
    [string]$Exe = (Join-Path (Split-Path $PSScriptRoot -Parent) 'target\release\buildbase.exe'),
    [string]$Lang,
    [int]$WaitMs = 800,
    [string]$Keys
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

$arguments = @("`"$Replay`"")
if ($Lang) { $arguments = @('--lang', $Lang) + $arguments }
$p = Start-Process $Exe -ArgumentList $arguments -PassThru
try {
    $deadline = (Get-Date).AddSeconds(5)
    while ($p.MainWindowHandle -eq 0 -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 50; $p.Refresh() }
    $h = $p.MainWindowHandle
    # Top-left corner of the screen, so no other window or the taskbar covers it
    # (SWP_NOSIZE | SWP_NOZORDER).
    [void][Win]::SetWindowPos($h, [IntPtr]::Zero, 16, 16, 0, 0, 0x0005)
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
