param([string[]] $CargoArguments)
$ErrorActionPreference = 'Stop'
$workspace = Split-Path $PSScriptRoot -Parent
Push-Location -LiteralPath $workspace
$previousPath = $env:PATH
$previousCompilerPath = $env:COMPILER_PATH
try {
    & (Join-Path $PSScriptRoot 'prepare-toolchain.ps1')
    $env:PATH = (Join-Path $workspace '.tools\gnu-bin') + [System.IO.Path]::PathSeparator + $previousPath
    $env:COMPILER_PATH = (Join-Path $workspace '.tools\gnu-bin') + [System.IO.Path]::DirectorySeparatorChar
    & cargo @CargoArguments
    if ($LASTEXITCODE -ne 0) { throw "cargo exited with code $LASTEXITCODE" }
} finally {
    $env:COMPILER_PATH = $previousCompilerPath
    $env:PATH = $previousPath
    Pop-Location
}
