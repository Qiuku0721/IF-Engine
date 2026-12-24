#requires -Version 7.0
param([string]$Folder=("output/theater-"+[guid]::NewGuid().ToString('N')),[switch]$NoGraphics)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$client="$root/target/debug/game-client.exe"
$cli="$root/target/debug/game-cli.exe"
$keys='IF_THEATER_PROBE','IF_FOCUS_REGION','IF_FOCUS_ZOOM','IF_LAYER_PROBE'
$old=@{}
foreach($key in $keys){$old[$key]=[Environment]::GetEnvironmentVariable($key)}
function Invoke-TheaterCli([string]$log,[string[]]$parameters){
    & $cli @parameters *> $log
    if($LASTEXITCODE){throw "failed $log"}
}
Push-Location (New-Item -ItemType Directory -Path $Folder).FullName
try{
    $pack="$root/packs/sample.northsea"
    Invoke-TheaterCli north.log @('compile','north',$pack,"$pack/battle.toml")
    Invoke-TheaterCli late.log @('compile','late',"$pack/late.toml")
    Invoke-TheaterCli earth.log @('compile','earth',"$root/packs/world.base")
    $data=(Get-Content north/content.json -Raw | ConvertFrom-Json -Depth 100 -AsHashtable)[0]
    $unit=[array]::IndexOf([string[]]$data.extensions.units.id,'ns:echo')
    if($unit -lt 0){throw 'missing attacker'}
    foreach($k in 'ns:r_fra3','ns:r_calais'){
        $id=[array]::IndexOf([string[]]$data.geography.land,$k)
        if($id -lt 0){throw "unknown $k"}
        @{Attack=@{force=@{Unit=$unit};to=$id}} | ConvertTo-Json -Depth 5 | Set-Content order.json
        if($k -eq 'ns:r_fra3'){
            Invoke-TheaterCli road.log @('army-run','north','ns:bel','12','road.json','-','order.json')
        }else{
            Invoke-TheaterCli port.log @('army-run','north','ns:bel','8','port.json','road.json','order.json')
        }
    }
    python -X utf8 "$root/scripts/audit-theater.py"
    if($LASTEXITCODE){throw 'spatial audit failed'}
    Push-Location $root
    try {
        cargo test --locked -p game-session --test theater -- --nocapture
        if($LASTEXITCODE){throw 'theater regression failed'}
    } finally {Pop-Location}
    if(!$NoGraphics){
        $env:IF_THEATER_PROBE='1'
        $env:IF_FOCUS_REGION='ns:r_calais'
        $env:IF_FOCUS_ZOOM='2.35'
        $env:IF_LAYER_PROBE='1'
        foreach($seat in 'ns:fra','ns:bel'){
            $slot=[guid]::NewGuid().ToString('N')
            & $client campaign-new north $seat $slot
            if($LASTEXITCODE){throw 'new campaign failed'}
            $save="output/campaigns/$slot/world.json"
            foreach($stage in 'start','road','port'){
                if($stage -eq 'start' -and $seat -eq 'ns:bel'){continue}
                if($stage -ne 'start'){Copy-Item -LiteralPath "$stage.json" -Destination $save}
                $before=(Get-FileHash $save).Hash
                $label=$seat.Substring(3)+"-$stage"
                & $client campaign-smoke north $seat $slot *> "$label.log"
                if($LASTEXITCODE -or (Get-FileHash $save).Hash -ne $before){throw "restore failed $label"}
                Copy-Item output/content-map.png "$label.png"
                (Select-String -Path "$label.log" -Pattern '^tick=').Line
            }
        }
    }
}finally{
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$old[$key])}
    Pop-Location
}
