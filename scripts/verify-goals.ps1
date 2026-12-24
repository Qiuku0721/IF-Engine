#requires -Version 7.0
param([string]$Folder=('output/goals-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
$client="$repo/target/debug/game-client.exe"
$cli="$repo/target/debug/game-cli.exe"
$old=$env:IF_GOALS_PROBE
function Invoke-CampaignBinary($Program,[string[]]$Parameters){
    $value=& $Program @Parameters
    if ($LASTEXITCODE) {throw "$Program failed $Parameters"}
    $value
}
Push-Location (New-Item -ItemType Directory -Path $Folder).FullName
try {
    Copy-Item -LiteralPath "$repo/packs/world.corridor" -Destination pack -Recurse
    $info=Invoke-CampaignBinary $client @('campaign-info','pack') | ConvertFrom-Json
    if (($info.countries -join ',') -ne 'tide:north,tide:south') {throw 'AI in player list'}
    $slot=[guid]::NewGuid().ToString('N')
    Invoke-CampaignBinary $client @('campaign-new','pack','tide:north',$slot)
    Invoke-CampaignBinary $cli @('hourly','12','checkpoint','pack')
    Invoke-CampaignBinary $cli @('resume','checkpoint','18','resumed','pack')
    Invoke-CampaignBinary $cli @('hourly','30','direct','pack')
    if ((Get-FileHash direct).Hash -ne (Get-FileHash resumed).Hash){throw 'save divergence'}
    Copy-Item -LiteralPath pack -Destination cautious -Recurse
    $rules=Get-Content cautious/campaign.json -Raw | ConvertFrom-Json -AsHashtable
    $rules.campaign.opponents.'tide:west'.stock_target=10000
    $rules | ConvertTo-Json -Depth 20 | Set-Content cautious/campaign.json -Encoding utf8
    Invoke-CampaignBinary $cli @('hourly','30','reserve','cautious')
    $normal=(Get-Content direct -Raw | ConvertFrom-Json -AsHashtable -Depth 100).state.campaign
    $reserve=(Get-Content reserve -Raw | ConvertFrom-Json -AsHashtable -Depth 100).state.campaign
    if ($normal[4][-1] -lt 12000 -or $reserve[4][-1] -ne 0 -or $normal[0][-1] -ne $reserve[0][-1]) {throw 'unexpected opponent response'}
    Write-Output "day 20 harbor repair points $($normal[4][-1]) vs $($reserve[4][-1])"
    $env:IF_GOALS_PROBE='1' 
    foreach($phase in 'direct','checkpoint','reserve'){
        $pack=if($phase -eq 'reserve'){'cautious'}else{'pack'}
        Copy-Item -LiteralPath $phase -Destination "output/campaigns/$slot/world.json"
        Invoke-CampaignBinary $client @('campaign-smoke',$pack,'tide:north',$slot) > "$phase.log"
        Copy-Item -LiteralPath output/content-map.png -Destination "$phase.png"
    }
    Write-Output '30 days matched, captured objectives and final report'
} finally {
    $env:IF_GOALS_PROBE=$old
    Pop-Location
}
