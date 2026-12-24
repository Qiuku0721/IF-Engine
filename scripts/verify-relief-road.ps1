#requires -Version 7.0
param([string]$Folder=('output/relief-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
$client="$repo/target/debug/game-client.exe"
$cli="$repo/target/debug/game-cli.exe"
$old=$env:IF_RELIEF_PROBE
Push-Location (New-Item -ItemType Directory -Path $Folder).FullName
try {
    Copy-Item -LiteralPath "$repo/packs/world.relief" -Destination pack -Recurse
    & $cli compile bundle pack
    if ($LASTEXITCODE) { throw 'offline export failed' }
    foreach($route in 'supply','works','treaty','transit','solo','joint'){
        $slot=[guid]::NewGuid().ToString('N')
        $env:IF_RELIEF_PROBE=$route
        & $client campaign-new bundle tide:north $slot
        if ($LASTEXITCODE) { throw "new $route failed" }
        & $client campaign-smoke bundle tide:north $slot *> "$route.log"
        if ($LASTEXITCODE) { throw "smoke $route failed" }
        Copy-Item -LiteralPath output/content-map.png -Destination "$route.png"
        if ($route -in 'solo','joint'){
            $file="output/campaigns/$slot/world.json"
            $state=(Get-Content $file -Raw | ConvertFrom-Json -AsHashtable -Depth 100).state
            if ($state.next_tick -ne 336 -or $state.relief.delivered -ne 640) {throw "$route incomplete"}
            & $client campaign-check pack tide:north $slot
            if ($LASTEXITCODE) {throw "source restore $route failed"}
            Write-Output "$route $($state.relief | ConvertTo-Json -Compress)"
        }
    }
} finally {
    $env:IF_RELIEF_PROBE=$old
    Pop-Location
}
