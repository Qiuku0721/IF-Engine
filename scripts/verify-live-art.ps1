# PowerShell 7. Capture the live Bevy renderer using fresh campaigns.
param([string]$Folder="output/art-live-$([guid]::NewGuid().ToString('N'))")
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$client="$root/target/debug/game-client.exe"
$settings='IF_OFFICE_PROBE','IF_COMMAND_PROBE','IF_COUNCIL_PROBE','IF_ART_TRACE','IF_DETAIL_PROBE','IF_ART_BENCH','IF_LAYER_PROBE','IF_ARMY_PROBE','IF_ROUTE_PROBE'
$before=@{}
foreach($key in $settings){$before[$key]=[Environment]::GetEnvironmentVariable($key)}
function Invoke-LiveView($Name,$Options){
    foreach($key in $settings){if($Options[$key]){Set-Item "Env:$key" $Options[$key]}else{Remove-Item "Env:$key" -ErrorAction SilentlyContinue}}
    $env:IF_ART_TRACE='1'
    & $client campaign-smoke $source $country $slot *> "$Name.log"
    if($LASTEXITCODE -or (Get-FileHash $save).Hash -ne $hash){throw "probe failed or save changed $Name"}
    $cache=Select-String -LiteralPath "$Name.log" -Pattern 'screen texture cache rgba=(\d+)'
    if(!$cache -or $cache[-1].Matches[0].Groups[1].Value -as [int] -gt 67108864){throw "texture cache $Name"}
    Copy-Item output/content-map.png "$Name.png"
    Write-Output "$Name OK"
}
Push-Location -LiteralPath (New-Item -Type Directory -Path $Folder).FullName
try{
    foreach($which in 'ember.isles','sample.northsea/channel.toml'){
        $source="$root/packs/$which"
        $isles=$which -eq 'ember.isles'
        $country=if($isles){'ember.isles:aurora'}else{'ns:fra'}
        $slot=[guid]::NewGuid().ToString('N')
        & $client campaign-new $source $country $slot
        if($LASTEXITCODE){throw "create $which"}
        $save="output/campaigns/$slot/world.json"
        $hash=(Get-FileHash $save).Hash
        if($isles){
            foreach($i in 0..3){Invoke-LiveView "map-$i" @{IF_LAYER_PROBE="$i"}}
            Invoke-LiveView event-detail @{IF_COUNCIL_PROBE='3';IF_DETAIL_PROBE='1'}
            Invoke-LiveView people @{IF_OFFICE_PROBE='2'}
            Invoke-LiveView works @{IF_OFFICE_PROBE='4'}
        }else{
            Invoke-LiveView channel @{}
            Invoke-LiveView orders @{IF_ARMY_PROBE='1'}
            Invoke-LiveView technology-detail @{IF_OFFICE_PROBE='5';IF_DETAIL_PROBE='1'}
        }
    }
}finally{
    foreach($key in $settings){if($before[$key]){Set-Item "Env:$key" $before[$key]}else{Remove-Item "Env:$key" -ErrorAction SilentlyContinue}}
    Pop-Location
}
