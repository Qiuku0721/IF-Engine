#requires -Version 7.0
# Run the headless build and audit normal dependencies, not test-only helpers.
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $metadata=cargo metadata --format-version 1 --locked --no-deps | ConvertFrom-Json
    if($LASTEXITCODE){throw 'cargo metadata failed'}
    $allowed=@{
        'game-content'=@()
        'game-sim'=@('game-content')
        'game-protocol'=@('game-content','game-sim')
        'game-transport'=@('game-content','game-protocol')
        'game-session'=@('game-content','game-protocol','game-sim')
        'game-server'=@('game-content','game-protocol','game-transport','game-session')
        'game-client'=@('game-content','game-protocol','game-transport','game-session')
    }
    foreach($name in $allowed.Keys | Sort-Object){
        $pkg=$metadata.packages | Where-Object name -eq $name
        if(!$pkg){throw "missing $name"}
        $refs=@($pkg.dependencies | Where-Object {$_.kind -eq $null -and $_.name -like 'game-*'} | Select-Object -ExpandProperty name)
        foreach($ref in $refs){
            if($ref -notin $allowed[$name]){throw "$name -> $ref violates the module boundary"}
        }
        "$name -> $($refs -join ', ')"
        $tree=cargo tree --locked -p $name --prefix none --edges normal
        if($LASTEXITCODE){throw "dependency tree failed for $name"}
        if($name -ne 'game-client' -and ($tree -match '^(bevy|bevy_\w+|wgpu|winit|game-client) ')){
            throw "graphics dependency in $name"
        }
        if($name -eq 'game-client' -and ($tree -match '^game-server ')){throw 'client links the server'}
    }
    cargo build --locked -p game-server --bins
    if($LASTEXITCODE){throw 'headless build failed'}
    cargo build --locked -p game-cli -p game-client
    if($LASTEXITCODE){throw 'client build failed'}
    cargo test --locked -p game-session --test room protocol_
    if($LASTEXITCODE){throw 'projection comparison failed'}
    cargo test --locked -p game-session --test room remote_map_has_no_local_world
    if($LASTEXITCODE){throw 'remote isolation failed'}
    'protocol boundaries and standalone builds OK'
}finally{Pop-Location}
