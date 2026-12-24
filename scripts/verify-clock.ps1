#requires -Version 7.0
param([string]$Folder=("output/clock-"+[guid]::NewGuid().ToString("N")))
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$client="$root/target/debug/game-client.exe"
$old=$env:IF_RELIEF_PROBE
$slot=[guid]::NewGuid().ToString('N')
Push-Location (New-Item -ItemType Directory -Path $Folder).FullName
try {
    Copy-Item "$root/packs/world.relief" pack -Recurse
    & "$root/target/debug/game-cli.exe" compile bundle pack > manifest.log
    if($LASTEXITCODE){throw 'bundle export failed'}
    & $client campaign-new bundle tide:north $slot
    if($LASTEXITCODE){throw 'new failed'}
    $dir="output/campaigns/$slot"
    $initial=(Get-FileHash "$dir/world.json").Hash
    foreach($stage in 'queue','resume'){
        $env:IF_RELIEF_PROBE=$stage
        & $client campaign-smoke bundle tide:north $slot *> "$stage.log"
        if($LASTEXITCODE){throw "$stage failed"}
        Copy-Item output/content-map.png "$stage.png"
        $status=& $client campaign-check pack tide:north $slot | ConvertFrom-Json
        if($LASTEXITCODE){throw 'restore failed'}
        $status | ConvertTo-Json -Compress
        if($stage -eq 'queue'){
            if($status.pending -ne 3 -or $status.tick -ne 0){throw 'pending mismatch'}
            if((Get-FileHash "$dir/world.backup.json").Hash -ne $initial){throw 'original backup lost'}
            $pending=(Get-FileHash "$dir/world.json").Hash
        }else{
            if($status.pending -ne 0 -or $status.tick -ne 2){throw 'settlement mismatch'}
            if((Get-FileHash "$dir/world.backup.json").Hash -ne $pending){throw 'checkpoint backup lost'}
        }
    }
}finally{
    $env:IF_RELIEF_PROBE=$old
    Pop-Location
}
