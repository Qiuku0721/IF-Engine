param([string]$Folder = ('output/joint-' + [guid]::NewGuid().ToString('N').Substring(0,8)))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    if (-not (Test-Path -LiteralPath $Folder)) {
        New-Item -ItemType Directory -Path $Folder | Out-Null
    }
    $pack='packs/sample.joint'
    $logic="$Folder/joint/logic.json"
    & .\target\debug\game-cli.exe joint-compile "$pack/map.json" "$pack/joint.json" 1939-09-01 "$Folder/joint"
    if ($LASTEXITCODE -ne 0){throw 'joint compilation failed'}
    function Invoke-JointStep([string]$Label,[string]$Side,[int]$Hours,[string]$Previous,[string]$Order=''){
        $parameters=@('joint-run',$logic,"demo:$Side",$Hours,"$Folder/joint-$Label.json")
        if ($Previous) {$parameters+="$Folder/joint-$Previous.json"} else {$parameters+='-'}
        if ($Order) {$parameters+="$pack/$Order.json"}
        $lines=& .\target\debug\game-cli.exe @parameters
        if ($LASTEXITCODE -ne 0){throw "failed joint stage $Label"}
        $lines | Set-Content -LiteralPath "$Folder/joint-$Label.log" -Encoding utf8
        $view=($lines[0].Substring(6) | ConvertFrom-Json)
        Write-Host "$Label | missions=$($view.missions.Count) | tracks=$($view.tracks.Count) | reports=$($view.reports.Count)"
        return $view
    }
    $v=Invoke-JointStep 'embarked' a 4 '' landing
    if($v.missions[0].stage -ne 'outbound' -or $null -eq $v.missions[0].passenger){throw 'embarkation missing'}
    $v=Invoke-JointStep 'landed' a 3 'embarked'
    if($v.reports.event -notcontains 'landed'){throw 'landing missing'}
    $v=Invoke-JointStep 'return' a 6 'landed'
    if($v.missions[0].stage -ne 'returning'){throw 'return leg missing'}
    $v=Invoke-JointStep 'restored' a 11 'return'
    $v=Invoke-JointStep 'direct' a 24 '' landing
    if((Get-FileHash "$Folder/joint-direct.json").Hash -ne (Get-FileHash "$Folder/joint-restored.json").Hash){throw 'landing save divergence'}
    Write-Output 'joint landing saves match'
    $v=Invoke-JointStep 'convoy' a 1 '' convoy
    $v=Invoke-JointStep 'cargo' a 23 'convoy' escort
    $v=Invoke-JointStep 'contact' b 2 'cargo' raid
    if($v.tracks.Count -eq 0){throw 'missing track'}
    $v=Invoke-JointStep 'raid-restored' a 22 'contact'
    $v=Invoke-JointStep 'raid-direct' b 24 'cargo' raid
    if((Get-FileHash "$Folder/joint-raid-direct.json").Hash -ne (Get-FileHash "$Folder/joint-raid-restored.json").Hash){throw 'interception save divergence'}
    $order=((Get-Content "$Folder/joint-raid-restored.log" -TotalCount 2)[1].Substring(8) | ConvertFrom-Json)
    if($order.sent -ne 60 -or $order.lost -le 0 -or ($order.accepted+$order.lost) -ne 60 -or $order.escrow -ne 0){throw 'invalid freight settlement'}
    Write-Output "joint interception saves match ($Folder)"
} finally {Pop-Location}
