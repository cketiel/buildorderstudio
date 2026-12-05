# Measures the app's rendering (frames per second) by scrolling replays from
# top to bottom in both views. Without arguments it uses the whole corpus.
#
# Usage: scripts\bench-render.ps1 [-Replays <rep1>,<rep2>] [-Out <report.tsv>] [-Gpu]

param(
    [string[]]$Replays,
    [string]$Out = (Join-Path ([IO.Path]::GetTempPath()) 'buildorderstudio-bench.tsv'),
    [string]$Exe = (Join-Path (Split-Path $PSScriptRoot -Parent) 'target\release\buildorderstudio.exe'),
    [switch]$Gpu
)

$ErrorActionPreference = 'Stop'
if (-not $Replays) {
    $corpus = Join-Path (Split-Path $PSScriptRoot -Parent) 'tests\corpus'
    $Replays = Get-ChildItem $corpus -Recurse -Filter *.rep | ForEach-Object FullName
}
$arguments = @('--bench', "`"$Out`"") + ($Replays | ForEach-Object { "`"$_`"" })
if ($Gpu) { $env:BO_GPU = '1' }
try {
    $p = Start-Process $Exe -ArgumentList $arguments -PassThru
    if (-not $p.WaitForExit(600000)) { $p.Kill(); throw 'The benchmark did not finish within 10 minutes.' }
} finally {
    Remove-Item env:BO_GPU -ErrorAction SilentlyContinue
}
Get-Content $Out -Encoding UTF8
