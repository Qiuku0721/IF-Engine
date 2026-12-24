#requires -Version 7.0
param([string]$Folder=("output/pledges-"+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$cli="$root/target/debug/game-cli.exe"
$client="$root/target/debug/game-client.exe"
$old=$env:IF_PLEDGE_PROBE
function Invoke-PledgeTool($program,[string[]]$params,[string]$log){
    & $program @params *> $log
    if($LASTEXITCODE){throw "failed $log"}
}
Push-Location (New-Item -ItemType Directory -Path $Folder).FullName
try{
    New-Item -ItemType Directory -Path packs | Out-Null
    Invoke-PledgeTool $cli @('author','export','packs',"$root/packs/world.compact",'packs/world.compact') author.log
    $pack='packs/world.compact'
    Invoke-PledgeTool $cli @('compile','bundle',$pack) compile.log
    Copy-Item $pack cautious -Recurse
    $data=Get-Content cautious/campaign.json -Raw | ConvertFrom-Json -AsHashtable
    $data.campaign.opponents.'tide:west'.sites.'earth:r_irl'.stock_target=10000
    $data | ConvertTo-Json -Depth 20 | Set-Content cautious/campaign.json -Encoding utf8
    Invoke-PledgeTool $cli @('hourly','14','full.json',$pack) full.log
    foreach($branch in 'transit','success','breach','reserve'){
        $slot=[guid]::NewGuid().ToString('N')
        $map=if($branch -eq 'reserve'){'cautious'}else{'bundle'}
        $source=if($branch -eq 'reserve'){'cautious'}else{$pack}
        $env:IF_PLEDGE_PROBE=$branch
        Invoke-PledgeTool $client @('campaign-new',$map,'tide:north',$slot) "$branch-new.log"
        Invoke-PledgeTool $client @('campaign-smoke',$map,'tide:north',$slot) "$branch.log"
        Invoke-PledgeTool $client @('campaign-check',$source,'tide:north',$slot) "$branch-check.log"
        Copy-Item output/content-map.png "$branch.png"
        Copy-Item "output/campaigns/$slot/world.json" "$branch.json"
        $save=Get-Content "$branch.json" -Raw | ConvertFrom-Json -AsHashtable -Depth 100
        if($save.info.format -ne 18){throw 'wrong format'}
        "$branch tick=$($save.state.next_tick) sent=$($save.state.pledges.sent -join ',') received=$($save.state.pledges.received -join ',') works=$($save.state.campaign[3][-1])"
    }
    Invoke-PledgeTool $cli @('resume','transit.json','9','resumed.json',$pack) resumed.log
    foreach($file in 'success.json','resumed.json'){
        if((Get-FileHash $file).Hash -ne (Get-FileHash full.json).Hash){throw 'world mismatch'}
    }
    "14 days matched $((Get-FileHash full.json).Hash)"
    Move-Item -LiteralPath $pack -Destination disabled
    Invoke-PledgeTool $cli @('hourly','30','legacy.json',"$root/packs/world.corridor") legacy.log
    if((Get-Content legacy.json -Raw|ConvertFrom-Json -AsHashtable -Depth 100).info.format -ne 17){throw 'legacy mismatch'}
    'removed standalone pack, old campaign still format 17'
}finally{
    $env:IF_PLEDGE_PROBE=$old
    Pop-Location
}
