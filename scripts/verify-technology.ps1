param([string]$Folder = ('output/tech-' + [guid]::NewGuid().ToString('N').Substring(0,8)))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    if (-not (Test-Path -LiteralPath $Folder)) {
        New-Item -ItemType Directory -Path $Folder | Out-Null
    }
    $pack='packs/sample.northsea'
    $logic="$Folder/technology/logic.json"
    & .\target\debug\game-cli.exe tech-compile "$pack/map.json" "$pack/battle.json" "$pack/technology.json" '1939-09-01' "$Folder/technology"
    if ($LASTEXITCODE -ne 0){throw "technology compilation failed"}
    function Invoke-TechnologyStep([string]$Label,[int]$Hours,[string]$Previous,[string]$Order=''){
        $parameters=@('tech-run',$logic,'ns:fra',$Hours,"$Folder/tech-$Label.json")
        if ($Previous) {$parameters+="$Folder/tech-$Previous.json"}
        if ($Order) {$parameters+="$pack/$Order.json"}
        $lines=& .\target\debug\game-cli.exe @parameters
        if ($LASTEXITCODE -ne 0){throw "failed stage $Label"}
        $lines | Set-Content -LiteralPath "$Folder/tech-$Label.log" -Encoding utf8
        $report=($lines[0].Substring('technology='.Length) | ConvertFrom-Json)
        $issued=$report.issued[0]
        Write-Host "$Label | research=$($report.program.invested) | stock=$($report.stock.'ns:r_arras'.'ns:field') | issued=$($issued.model) | fire_bp=$($issued.fire_bp)"
        return $report
    }
    $v=Invoke-TechnologyStep 'knowledge' 120 ''
    if($v.program.progress.'ns:fieldwork'.completed -ne 5 -or $v.issued[0].model -ne 'ns:kit'){throw 'knowledge mismatch'}
    $v=Invoke-TechnologyStep 'pilot' 48 'knowledge' 'pilot'
    if($v.program.pilots.'ns:shop_arras' -notcontains 'ns:field'){throw 'missing line pilot'}
    $v=Invoke-TechnologyStep 'production' 72 'pilot' 'produce'
    if($v.stock.'ns:r_arras'.'ns:field' -ne 180){throw 'incorrect inventory'}
    $v=Invoke-TechnologyStep 'delivery' 2 'production' 'equip'
    if($v.shipments[0].arrival -ne 244 -or $v.stock.'ns:r_arras'.'ns:field' -ne 0){throw 'inventory not dispatched'}
    $v=Invoke-TechnologyStep 'training' 6 'delivery'
    if($v.shipments[0].ready -ne 268 -or $v.issued[0].model -ne 'ns:kit'){throw 'incorrect training'}
    $v=Invoke-TechnologyStep 'restored' 40 'training'
    if($v.issued[0].model -ne 'ns:field' -or $v.stock.'ns:r_lille'.'ns:kit' -ne 180){throw 'incorrect deployment'}
    $v=Invoke-TechnologyStep 'direct' 48 'production' 'equip'
    if((Get-FileHash "$Folder/tech-direct.json").Hash -ne (Get-FileHash "$Folder/tech-restored.json").Hash){throw 'technology save divergence'}
    & .\target\debug\game-cli.exe army-run $logic ns:fra 24 "$Folder/tech-combat.json" "$Folder/tech-direct.json" "$pack/attack.json" > "$Folder/tech-combat.log"
    if($LASTEXITCODE -ne 0){throw 'technology combat failed'}
    Write-Output "technology saves match ($Folder)"
} finally {Pop-Location}
