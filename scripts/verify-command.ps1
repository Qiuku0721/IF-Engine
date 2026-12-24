# Run against fresh, isolated saves and the same Bevy controls as the menu.
param([string]$Folder=("output/command-"+[guid]::NewGuid().ToString("N")))
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$client=Join-Path $root 'target/debug/game-client.exe'
$oldProbe=$env:IF_COMMAND_PROBE
Push-Location -LiteralPath (New-Item -ItemType Directory -Path $Folder).FullName
try {
    foreach($case in @(
        @{name='isles'; pack='ember.isles'; country='ember.isles:aurora'; tabs=2},
        @{name='channel'; pack='sample.northsea/channel.toml'; country='ns:fra'; tabs=0,5,6},
        @{name='joint'; pack='sample.joint'; country='demo:a'; tabs=1,2,3,4,5,6},
        @{name='base'; pack='base'; country='base:birch'; tabs=3}
    )){
        $source=Join-Path $root "packs/$($case.pack)"
        $slot=[guid]::NewGuid().ToString('N')
        & $client campaign-new $source $case.country $slot
        if($LASTEXITCODE){throw "new $source"}
        $save="output/campaigns/$slot/world.json"
        $hash=(Get-FileHash $save).Hash
        foreach($tab in $case.tabs){
            $env:IF_COMMAND_PROBE="$tab"
            $picture="$($case.name)-$tab"
            & $client campaign-smoke $source $case.country $slot *> "$picture.log"
            if($LASTEXITCODE){throw "command probe $picture failed"}
            if((Get-FileHash $save).Hash -ne $hash){throw "probe changed campaign $slot"}
            $image=if($case.name -eq 'base'){'content-desk'}else{'content-map'}
            Copy-Item -LiteralPath "output/$image.png" -Destination "$picture.png"
            Write-Output "$picture OK"
        }
    }
} finally {
    $env:IF_COMMAND_PROBE=$oldProbe
    Pop-Location
}
