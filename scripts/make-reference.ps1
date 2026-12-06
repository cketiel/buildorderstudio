# Writes the screp reference output for each corpus replay, used by the
# replay crate tests. screp (https://github.com/icza/screp) is only a development
# reference; it is not part of the product.
#
# Usage: scripts\make-reference.ps1 [-Screp <path to screp.exe>]

param(
    # Defaults to screp on the PATH.
    [string]$Screp = 'screp'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$corpus = Join-Path $root 'tests\corpus'
$out = Join-Path $root 'tests\reference'

if (-not (Get-Command $Screp -ErrorAction SilentlyContinue)) { throw "screp not found ($Screp). Install it or pass its path with -Screp." }
New-Item -ItemType Directory -Force $out | Out-Null

foreach ($rep in Get-ChildItem $corpus -Filter *.rep -Recurse) {
    $rel = $rep.DirectoryName.Substring($corpus.Length).TrimStart('\')
    $dir = if ($rel) { Join-Path $out $rel } else { $out }
    New-Item -ItemType Directory -Force $dir | Out-Null
    $name = [IO.Path]::GetFileNameWithoutExtension($rep.Name)
    $target = Join-Path $dir "$name.json"
    $json = & $Screp -header -cmds -computed=false -indent=false $rep.FullName
    if ($LASTEXITCODE -ne 0) { Write-Warning "screp failed on $($rep.Name)"; continue }
    $text = $json -join "`n"
    [IO.File]::WriteAllText($target, $text, [Text.UTF8Encoding]::new($false))

    # Plain text summaries for the Rust tests, which have no JSON parser.
    $parsed = $text | ConvertFrom-Json
    $h = $parsed.Header

    # Commands: one line per command, "frame|player|type|argument".
    # The argument is a unit, tech or upgrade ID, or -1 if there is none.
    $sb = [Text.StringBuilder]::new()
    $errors = 0
    if ($parsed.Commands) {
        if ($parsed.Commands.ParseErrCmds) { $errors = @($parsed.Commands.ParseErrCmds).Count }
        foreach ($c in $parsed.Commands.Cmds) {
            $arg = -1
            if ($c.Unit) { $arg = $c.Unit.ID } elseif ($c.Tech) { $arg = $c.Tech.ID } elseif ($c.Upgrade) { $arg = $c.Upgrade.ID }
            [void]$sb.Append("$($c.Frame)|$($c.PlayerID)|$($c.Type.ID)|$arg`n")
        }
    }
    [void]$sb.Insert(0, "errors=$errors`n")
    [IO.File]::WriteAllText((Join-Path $dir "$name.commands.txt"), $sb.ToString(), [Text.UTF8Encoding]::new($false))
    $lines = @(
        "engine=$($h.Engine.ID)", "frames=$($h.Frames)", "type=$($h.Type.ID)",
        "width=$($h.MapWidth)", "height=$($h.MapHeight)", "speed=$($h.Speed.ID)",
        "title=$($h.Title)", "host=$($h.Host)", "map=$($h.Map)"
    )
    foreach ($p in $h.Players) {
        $lines += "player=$($p.SlotID)|$($p.ID)|$($p.Type.ID)|$($p.Race.ID)|$($p.Team)|$($p.Name)"
    }
    [IO.File]::WriteAllText((Join-Path $dir "$name.header.txt"), ($lines -join "`n"), [Text.UTF8Encoding]::new($false))
    Write-Host "OK  $($rep.Name)"
}
