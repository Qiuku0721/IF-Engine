param([string]$Folder = ('output/ai-' + [guid]::NewGuid().ToString('N').Substring(0,8)))
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    if (-not (Test-Path -LiteralPath $Folder)) {New-Item -ItemType Directory -Path $Folder | Out-Null}
    $cli='.\target\debug\game-cli.exe'
    $pack='packs/sample.ai'
    & $cli diplomacy-compile packs/sample.joint/map.json packs/sample.joint/joint.json packs/sample.diplomacy/rules.json 1939-09-01 "$Folder/ai"
    if ($LASTEXITCODE -ne 0) {throw 'AI scenario compilation failed'}
    function Invoke-AiStep([string]$Label,[int]$Hours,[string]$Previous,[string]$Order='',[string]$Side='a') {
        $params=@('ai-run',"$Folder/ai/logic.json","demo:$Side",$Hours,"$Folder/ai-$Label.json")
        if ($Previous) {$params+="$Folder/ai-$Previous.json"} else {$params+='-'}
        if ($Order) {$params+="$pack/$Order.json"}
        $lines=& $cli @params
        if ($LASTEXITCODE -ne 0) {throw "AI stage failed $Label"}
        $lines | Set-Content -LiteralPath "$Folder/ai-$Label.log" -Encoding utf8
        return ($lines[0].Substring(3) | ConvertFrom-Json)
    }
    $v=Invoke-AiStep pending 1 '' national
    if (!$v.pending -or $v.active -or $v.plan.obligations -ne 120) {throw 'wrong approval or freight reserve'}
    $v=Invoke-AiStep part 167 pending
    if ($v.plan.weekly.tick -ne 168 -or $v.recent.Count -lt 3) {throw 'missing weekly review or commands'}
    $v=Invoke-AiStep restored 72 part '' b
    if ($v.active -or $v.plan -or $v.recent.Count) {throw 'private control leak'}
    $v=Invoke-AiStep direct 240 '' national
    if ($v.tick -ne 240 -or $v.active.request -ne 1) {throw 'AI progress mismatch'}
    if ((Get-FileHash "$Folder/ai-restored.json").Hash -ne (Get-FileHash "$Folder/ai-direct.json").Hash) {throw 'AI save divergence'}
    $save=Get-Content -LiteralPath "$Folder/ai-direct.json" -Raw | ConvertFrom-Json
    if ($save.state.transport.orders.'0'.accepted -ne 60 -or $save.state.regions[3].industry.other_stocks.'ns:kit' -ne 180) {throw 'delivery or production target failed'}
    $v=Invoke-AiStep delegate 2 '' delegate
    if ($v.recent[-1].receipt.decision -ne 'Applied' -or $v.recent[-1].domain -ne 'Task') {throw 'missing authorized task'}
    $v=Invoke-AiStep manual 2 delegate manual
    if ($v.active -or $v.pending -or $v.plan) {throw 'manual takeover failed'}
    Write-Output "AI saves match ($Folder)"
} finally {Pop-Location}
