param([string[]] $CargoArguments)
$ErrorActionPreference = 'Stop'
$workspace = Split-Path $PSScriptRoot -Parent
Push-Location -LiteralPath $workspace
$previousPath = $env:PATH
try {
    & (Join-Path $PSScriptRoot 'prepare-toolchain.ps1')
    $env:PATH = (Join-Path $workspace '.tools\gnu-bin') + [System.IO.Path]::PathSeparator + $previousPath
    & cargo @CargoArguments
    if ($LASTEXITCODE -ne 0) { throw "cargo exited with code $LASTEXITCODE" }
} finally {
    $env:PATH = $previousPath
    Pop-Location
}
