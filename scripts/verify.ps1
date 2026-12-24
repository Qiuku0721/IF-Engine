$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
cargo fmt --all --check
if($LASTEXITCODE -ne 0){throw "fmt failed"}
.\scripts\cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--locked','--','-D','warnings')
.\scripts\cargo.ps1 -CargoArguments @('test','--workspace','--locked')
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
function Invoke-GameVerification([string[]]$Parameters){
    & .\target\debug\game-cli.exe @Parameters
    if ($LASTEXITCODE -ne 0) {throw "CLI failed $Parameters"}
}
$folder='output/verify-'+[guid]::NewGuid().ToString('N').Substring(0,8)
New-Item -Type Directory -Path $folder | Out-Null
Write-Output $folder
Invoke-GameVerification @('fixture','docs/examples/world-case.json')
Invoke-GameVerification @('packs','packs/base','packs/sample.harvest')
Invoke-GameVerification @('check','packs/sample.cabinet','packs/base','packs/sample.harvest')
Invoke-GameVerification @('lock',"$folder/packs.lock.json",'packs/sample.cabinet','packs/base','packs/sample.harvest')
Invoke-GameVerification @('verify-lock',"$folder/packs.lock.json",'packs/base','packs/sample.harvest','packs/sample.cabinet')
Invoke-GameVerification @('hourly','1',"$folder/day1.json",'packs/sample.cabinet','packs/base','packs/sample.harvest')
Invoke-GameVerification @('inspect',"$folder/day1.json")
Invoke-GameVerification @('resume',"$folder/day1.json",'7',"$folder/restored.json",'packs/base','packs/sample.harvest','packs/sample.cabinet')
Invoke-GameVerification @('hourly','8',"$folder/direct.json",'packs/sample.cabinet','packs/base','packs/sample.harvest')
if ((Get-FileHash "$folder/restored.json").Hash -ne (Get-FileHash "$folder/direct.json").Hash) {throw "save divergence"}
Write-Output 'saves match'
Invoke-GameVerification @('hourly','1',"$folder/factory-day1.json",'packs/base','packs/sample.factory')
Invoke-GameVerification @('resume',"$folder/factory-day1.json",'7',"$folder/factory-restored.json",'packs/sample.factory','packs/base')
Invoke-GameVerification @('hourly','8',"$folder/factory-direct.json",'packs/base','packs/sample.factory')
if ((Get-FileHash "$folder/factory-restored.json").Hash -ne (Get-FileHash "$folder/factory-direct.json").Hash) {throw "industrial save divergence"}
Write-Output 'industrial saves match'
Invoke-GameVerification @('hourly','2',"$folder/freight-day2.json",'packs/base','packs/sample.factory','packs/sample.freight')
Invoke-GameVerification @('resume',"$folder/freight-day2.json",'6',"$folder/freight-restored.json",'packs/sample.freight','packs/sample.factory','packs/base')
Invoke-GameVerification @('hourly','8',"$folder/freight-direct.json",'packs/base','packs/sample.factory','packs/sample.freight')
if ((Get-FileHash "$folder/freight-restored.json").Hash -ne (Get-FileHash "$folder/freight-direct.json").Hash) {throw "freight save divergence"}
Write-Output 'freight saves match'
Invoke-GameVerification @('hourly','2',"$folder/population-day2.json",'packs/base','packs/sample.factory','packs/sample.population','packs/sample.freight')
Invoke-GameVerification @('resume',"$folder/population-day2.json",'6',"$folder/population-restored.json",'packs/sample.freight','packs/sample.population','packs/sample.factory','packs/base')
Invoke-GameVerification @('hourly','8',"$folder/population-direct.json",'packs/base','packs/sample.factory','packs/sample.population','packs/sample.freight')
if ((Get-FileHash "$folder/population-restored.json").Hash -ne (Get-FileHash "$folder/population-direct.json").Hash) {throw "population save divergence"}
Write-Output 'population saves match'
Invoke-GameVerification @('hourly','2',"$folder/engineering-day2.json",'packs/base','packs/sample.engineering')
Invoke-GameVerification @('resume',"$folder/engineering-day2.json",'6',"$folder/engineering-restored.json",'packs/sample.engineering','packs/base')
Invoke-GameVerification @('hourly','8',"$folder/engineering-direct.json",'packs/base','packs/sample.engineering')
if ((Get-FileHash "$folder/engineering-restored.json").Hash -ne (Get-FileHash "$folder/engineering-direct.json").Hash) {throw "engineering save divergence"}
Write-Output 'engineering saves match'
Invoke-GameVerification @('hourly','2',"$folder/events-day2.json",'packs/base','packs/sample.engineering','packs/sample.events')
Invoke-GameVerification @('resume',"$folder/events-day2.json",'6',"$folder/events-restored.json",'packs/sample.events','packs/sample.engineering','packs/base')
Invoke-GameVerification @('hourly','8',"$folder/events-direct.json",'packs/base','packs/sample.engineering','packs/sample.events')
if ((Get-FileHash "$folder/events-restored.json").Hash -ne (Get-FileHash "$folder/events-direct.json").Hash) {throw "event save divergence"}
Write-Output 'event saves match'
$map='packs/sample.northsea/map.json'
Invoke-GameVerification @('mapc','docs/examples/map-sample.json','1939-09-01',"$folder/bay",'3')
Invoke-GameVerification @('mapc',$map,'1939-09-01',"$folder/early",'128')
Invoke-GameVerification @('mapc',$map,'1940-07-01',"$folder/late",'512')
Invoke-GameVerification @('mapc',$map,'1940-07-01',"$folder/contrast",'37','packs/sample.northsea/contrast.json')
Invoke-GameVerification @('map-compare',"$folder/late","$folder/contrast")
if ((Get-FileHash "$folder/late/logic.json").Hash -ne (Get-FileHash "$folder/contrast/logic.json").Hash) {throw "style changed logic"}
Invoke-GameVerification @('map-run',"$folder/late/logic.json",'2',"$folder/map2.json")
Invoke-GameVerification @('map-run',"$folder/contrast/logic.json",'6',"$folder/map8-restored.json","$folder/map2.json")
Invoke-GameVerification @('map-run',"$folder/late/logic.json",'8',"$folder/map8.json")
if ((Get-FileHash "$folder/map8-restored.json").Hash -ne (Get-FileHash "$folder/map8.json").Hash) {throw "map save divergence"}
Write-Output 'map saves match'
$army='packs/sample.northsea/army.json'
$march='packs/sample.northsea/march.json'
Invoke-GameVerification @('army-compile',$map,$army,'1939-09-01',"$folder/army")
Invoke-GameVerification @('army-run',"$folder/army/logic.json",'ns:gbr','6',"$folder/march.json",'-',$march)
Invoke-GameVerification @('inspect',"$folder/march.json")
Invoke-GameVerification @('army-run',"$folder/army/logic.json",'ns:gbr','42',"$folder/army-restored.json","$folder/march.json")
Invoke-GameVerification @('army-run',"$folder/army/logic.json",'ns:gbr','48',"$folder/army-direct.json",'-',$march)
if ((Get-FileHash "$folder/army-restored.json").Hash -ne (Get-FileHash "$folder/army-direct.json").Hash) {throw "army save divergence"}
Write-Output 'army saves match'
$battle='packs/sample.northsea/battle.json'
$attack='packs/sample.northsea/attack.json'
Invoke-GameVerification @('battle-compile',$map,$battle,'1939-09-01',"$folder/battle")
Invoke-GameVerification @('army-run',"$folder/battle/logic.json",'ns:fra','10',"$folder/contact.json",'-',$attack)
Invoke-GameVerification @('inspect',"$folder/contact.json")
Invoke-GameVerification @('army-run',"$folder/battle/logic.json",'ns:fra','350',"$folder/battle-restored.json","$folder/contact.json")
Invoke-GameVerification @('army-run',"$folder/battle/logic.json",'ns:fra','360',"$folder/battle-direct.json",'-',$attack)
if ((Get-FileHash "$folder/battle-restored.json").Hash -ne (Get-FileHash "$folder/battle-direct.json").Hash) {throw "battle save divergence"}
Write-Output 'battle saves match'
.\scripts\verify-technology.ps1 -Folder $folder
.\scripts\verify-joint.ps1 -Folder $folder
.\scripts\verify-diplomacy.ps1 -Folder $folder
.\scripts\verify-ai.ps1 -Folder $folder
.\scripts\verify-room.ps1 -Folder $folder
.\scripts\verify-integrated.ps1 -Folder $folder
.\scripts\verify-baseline.ps1 -Folder $folder
.\scripts\verify-content.ps1 -Folder "$folder/content" -Legacy $folder
.\scripts\verify-author.ps1 -Folder "$folder/author"
.\scripts\verify-scenarios.ps1 -Folder "$folder/scenarios"
.\scripts\mod-manager.ps1 -Smoke "$folder/content/window"
Write-Output '--content-smoke managed passed'
foreach ($case in 'regular','integrated','foundry','relief') {
    & .\target\debug\game-client.exe --content-smoke "--content=$folder/content/$case"
    if ($LASTEXITCODE -ne 0) {throw "content probe failed $case"}
    Write-Output "--content-smoke $case passed"
}
foreach ($case in 'deskUi','bulletin','dusk') {
    $view=if($case -eq 'deskUi'){'desk'}else{'map'}
    [string[]]$opts=if ($case -eq 'dusk') {@('--locale=en-GB','--smoke-day')}else{@('--locale=zh-CN')}
    & .\target\debug\game-client.exe --content-smoke "--content=$folder/content/$case" @opts
    if ($LASTEXITCODE) {throw "resource probe failed $case"}
    Copy-Item -LiteralPath "output/content-$view.png" -Destination "$folder/content/$case.png"
    $image=[System.Drawing.Bitmap]::new((Resolve-Path "$folder/content/$case.png").Path)
    try {
        $width,$height,$origin=if($view -eq 'desk'){1304,640,960}else{1280,720,936}
        function Get-PanelPixel([int]$X,[int]$Y) {
            $image.GetPixel([int](($origin+$X)*$image.Width/$width),[int]($Y*$image.Height/$height))
        }
        $sky=Get-PanelPixel 28 105
        $seal=Get-PanelPixel 38 60
        if ($seal.R -lt 200 -or $seal.G -lt 150 -or
            ($case -eq 'dusk' -and $sky.G -gt 140) -or
            ($case -ne 'dusk' -and $sky.G -lt 155)) {throw "missing icon or wrong image for $case"}
    } finally { $image.Dispose() }
    Write-Output "--content-smoke $case passed"
}
foreach ($mode in @('--battle-smoke','--army-smoke','--map-smoke','--events-smoke','--engineering-smoke','--population-smoke','--smoke','--session-smoke','--cabinet-smoke','--factory-smoke','--freight-smoke')){
 & .\target\debug\game-client.exe $mode
 if ($LASTEXITCODE -ne 0){throw "probe failed $mode"}
 Write-Output "$mode passed"
}
Write-Output 'verification finished'

} finally { Pop-Location }
