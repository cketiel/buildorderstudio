# Measures the app: executable size, start-up time (median of N launches, with
# and without a replay), memory (working set and private bytes) and replay
# parsing time.
#
# Usage: scripts\measure.ps1 [-Runs 15]

param(
    [int]$Runs = 15,
    [string]$Exe = (Join-Path (Split-Path $PSScriptRoot -Parent) 'target\release\buildorderstudio.exe')
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$replay = (Resolve-Path (Join-Path $root 'tests\corpus\legacy_1v1_pvz_long_python.rep')).Path
$log = Join-Path ([IO.Path]::GetTempPath()) 'buildorderstudio-startup.txt'

function Median($values) {
    $s = @($values | Sort-Object)
    if ($s.Count -eq 0) { return $null }
    if ($s.Count % 2) { $s[[int][Math]::Floor($s.Count / 2)] } else { ($s[$s.Count / 2 - 1] + $s[$s.Count / 2]) / 2 }
}

function Measure-Launch([string[]]$arguments) {
    Remove-Item $log -ErrorAction SilentlyContinue
    $env:BO_STARTUP_LOG = $log
    $mem = @()
    try {
        for ($i = 0; $i -lt $Runs; $i++) {
            $p = if ($arguments) { Start-Process $Exe -ArgumentList $arguments -PassThru } else { Start-Process $Exe -PassThru }
            $deadline = (Get-Date).AddSeconds(5)
            while ($p.MainWindowHandle -eq 0 -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 20; $p.Refresh() }
            Start-Sleep -Milliseconds 800
            $p.Refresh()
            $mem += [pscustomobject]@{ ws = $p.WorkingSet64 / 1MB; priv = $p.PrivateMemorySize64 / 1MB }
            $p.CloseMainWindow() | Out-Null
            if (-not $p.WaitForExit(2000)) { $p.Kill() }
        }
    } finally {
        Remove-Item env:BO_STARTUP_LOG -ErrorAction SilentlyContinue
    }
    $times = Get-Content $log | ForEach-Object { [double]$_ }
    [pscustomobject]@{
        startup_median = Median $times
        startup_min = ($times | Measure-Object -Minimum).Minimum
        startup_max = ($times | Measure-Object -Maximum).Maximum
        ws_median = Median ($mem | ForEach-Object ws)
        priv_median = Median ($mem | ForEach-Object priv)
    }
}

$size = (Get-Item $Exe).Length
"Executable: {0:N0} bytes ({1:N0} KB)" -f $size, ($size / 1KB)
$empty = Measure-Launch @()
"No replay    - startup median {0:N0} ms (min {1:N0}, max {2:N0}); memory: working set {3:N1} MB, private {4:N1} MB" -f $empty.startup_median, $empty.startup_min, $empty.startup_max, $empty.ws_median, $empty.priv_median
$full = Measure-Launch @("`"$replay`"")
"With replay  - startup median {0:N0} ms (min {1:N0}, max {2:N0}); memory: working set {3:N1} MB, private {4:N1} MB" -f $full.startup_median, $full.startup_min, $full.startup_max, $full.ws_median, $full.priv_median
"Replay parsing (replay crate, mean of 200 passes per replay):"
Push-Location $root
try { cargo run --release -q -p replay --example bench 2>$null | Select-Object -Last 1 } finally { Pop-Location }
