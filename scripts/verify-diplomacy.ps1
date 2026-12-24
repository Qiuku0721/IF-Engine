param([string]$Folder = ('output/diplomacy-' + [guid]::NewGuid().ToString('N').Substring(0,8)))
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    if (-not (Test-Path -LiteralPath $Folder)) {New-Item -ItemType Directory -Path $Folder | Out-Null}
    $joint='packs/sample.joint'
    $pack='packs/sample.diplomacy'
    $exe='.\target\debug\game-cli.exe'
    & $exe diplomacy-compile "$joint/map.json" "$joint/joint.json" "$pack/rules.json" 1939-09-01 "$Folder/diplomacy"
    if ($LASTEXITCODE -ne 0) {throw 'diplomacy compilation failed'}
    function Invoke-DiplomaticStep([string]$Label,[string]$Side,[int]$Hours,[string]$Previous,[string]$Order='',[string]$Mode='diplomacy-run'){
        $params=@($Mode,"$Folder/diplomacy/logic.json","demo:$Side",$Hours,"$Folder/dip-$Label.json")
        if ($Previous) {$params+="$Folder/dip-$Previous.json"} else {$params+='-'}
        if ($Order) {$params+=$Order}
        $lines=& $exe @params
        if ($LASTEXITCODE -ne 0) {throw "failed diplomatic stage $Label"}
        $lines | Set-Content -LiteralPath "$Folder/dip-$Label.log" -Encoding utf8
        return ($lines[0].Substring(10) | ConvertFrom-Json)
    }
    $v=Invoke-DiplomaticStep declare a 1 '' "$pack/declare.json"
    if ($v.wars.Count -ne 0) {throw 'premature declaration'}
    $v=Invoke-DiplomaticStep landing a 13 declare "$joint/landing.json" joint-run
    if ($v.wars[0].status -ne 'War') {throw 'declaration did not take effect'}
    $last='landing'
    foreach ($stage in @('truce','peace')) {
        $v=Invoke-DiplomaticStep "$stage-draft" a 1 $last "$pack/$stage.json"
        $draft=$v.treaties[-1]
        if ($stage -eq 'peace' -and $v.wars[0].status -ne 'Ceasefire') {throw 'missing truce'}
        foreach ($action in @('propose','approve')) {
            $file="$Folder/dip-$stage-$action-order.json"
            @{$action=@{revision=$draft.revision;digest=$draft.digest}} | ConvertTo-Json | Set-Content -Encoding utf8 -LiteralPath $file
        }
        $v=Invoke-DiplomaticStep "$stage-offer" a 1 "$stage-draft" "$Folder/dip-$stage-propose-order.json"
        $v=Invoke-DiplomaticStep "$stage-signed" b 1 "$stage-offer" "$Folder/dip-$stage-approve-order.json"
        if ($v.treaties[-1].status -ne 'Approved') {throw "missing approvals for $stage"}
        $last="$stage-signed"
    }
    $v=Invoke-DiplomaticStep part a 10 $last
    if ($v.debts[0].paid -ne 200 -or $v.withdrawals.Count -ne 1) {throw 'peace settlement or withdrawal missing'}
    $v=Invoke-DiplomaticStep restored b 66 part
    $v=Invoke-DiplomaticStep direct a 76 $last
    if ($v.debts[0].paid -ne 600 -or $v.payments.Count -ne 3) {throw 'installment mismatch'}
    if ((Get-FileHash "$Folder/dip-direct.json").Hash -ne (Get-FileHash "$Folder/dip-restored.json").Hash) {throw 'peace save divergence'}
    Write-Output "diplomacy saves match ($Folder)"
} finally {Pop-Location}
