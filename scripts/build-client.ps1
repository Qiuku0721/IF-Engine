$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'cargo.ps1') -CargoArguments @('build','-p','game-client','--locked')
