# Run against fresh, isolated saves and the same Bevy controls as the menu.
param([string]$Folder=("output/council-"+[guid]::NewGuid().ToString("N")))
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$client=Join-Path $root 'target/debug/game-client.exe'
$oldProbe=$env:IF_COUNCIL_PROBE
Push-Location -LiteralPath (New-Item -ItemType Directory -Path $Folder).FullName
try {
    foreach($case in @(
        @{name='isles'; pack='ember.isles'; country='ember.isles:aurora'; tabs=3,4,5},
        @{name='channel'; pack='sample.northsea/channel.toml'; country='ns:fra'; tabs=3,5},
        @{name='joint'; pack='sample.joint'; country='demo:a'; tabs=1},
        @{name='base'; pack='base'; country='base:birch'; tabs=5,6},
        @{name='talk'; pack='sample.joint'; extra='sample.diplomacy'; country='demo:a'; tabs=1,2,6},
        @{name='minister'; pack='base'; extra='sample.cabinet'; country='base:alder'; tabs=0}
    )){
        $source=Join-Path $root "packs/$($case.pack)"
        if($case.extra){
            $compiled=Join-Path $pwd $case.name
            & (Join-Path $root 'target/debug/game-cli.exe') compile $compiled $source (Join-Path $root "packs/$($case.extra)") | Out-Null
            if($LASTEXITCODE){throw "compile $compiled"}
            $source=$compiled
        }
        $slot=[guid]::NewGuid().ToString('N')
        & $client campaign-new $source $case.country $slot
        if($LASTEXITCODE){throw "new $source"}
        $save="output/campaigns/$slot/world.json"
        $hash=(Get-FileHash $save).Hash
        foreach($tab in $case.tabs){
            $env:IF_COUNCIL_PROBE="$tab"
            $picture="$($case.name)-$tab"
            & $client campaign-smoke $source $case.country $slot *> "$picture.log"
            if($LASTEXITCODE){throw "council probe $picture failed"}
            if((Get-FileHash $save).Hash -ne $hash){throw "probe changed campaign $slot"}
            $image=if($case.name -in 'base','minister'){'content-desk'}else{'content-map'}
            Copy-Item -LiteralPath "output/$image.png" -Destination "$picture.png"
            Write-Output "$picture OK"
        }
    }
} finally {
    $env:IF_COUNCIL_PROBE=$oldProbe
    Pop-Location
}
