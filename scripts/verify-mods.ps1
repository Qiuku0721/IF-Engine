# End-to-end manager checks. All mutations are confined to fresh copies.
param([string]$Folder=('output/mods-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    $null=New-Item -ItemType Directory -Path $Folder
    $store="$Folder/sets"
    $cli='.\target\debug\game-cli.exe'
    function Invoke-ModCheck([string[]]$Parameters) {
        $result=& $cli @Parameters
        if ($LASTEXITCODE) {throw "manager failed $Parameters"}
        $result
    }
    function Assert-ModFailure([string]$Label,[string[]]$Parameters,[string[]]$Reasons) {
        $log="$Folder/$Label.log"
        & $cli @Parameters *> $log
        if (!$LASTEXITCODE) {throw "unexpected success $Parameters"}
        $msg=Get-Content -Raw -LiteralPath $log
        foreach ($reason in $Reasons) {
            if (!$msg.Contains($reason)) {throw "expected $reason in $msg"}
        }
    }
    $catalog=Invoke-ModCheck @('mods','list','packs') | ConvertFrom-Json -AsHashtable
    if ($catalog.errors.Count -or 'sample.service' -notin $catalog.packs.id) {throw 'missing catalog entry'}
    Invoke-ModCheck @('mods','create','packs',$store,'express','sample.express') > "$Folder/express.json"
    $first=Invoke-ModCheck @('mods','switch',$store,'express')
    Invoke-ModCheck @('hourly','1',"$Folder/day1",$store) > "$Folder/day1.log"
    Assert-ModFailure 'missing' @('mods','edit','packs',$store,'both','unused','+sample.local') @('set-both')
    Assert-ModFailure 'field' @('mods','edit','packs',$store,'express','both','+sample.local') @(
        'sample.express/patches.json','sample.local/patches.json','capacity','90','40','disable','replaces')
    if ((Test-Path "$store/set-both") -or (Invoke-ModCheck @('content-info',$store)) -cne $first) {throw 'conflict leaked'}
    Invoke-ModCheck @('mods','edit','packs',$store,'express','local','-sample.express','+sample.local') > "$Folder/local.json"
    $second=Invoke-ModCheck @('mods','switch',$store,'local')
    if ($first -ceq $second) {throw 'swap ignored'}
    Assert-ModFailure 'wrong-save' @('resume',"$Folder/day1",'1',"$Folder/rejected",$store) @('pack')
    Assert-ModFailure 'duplicate' @('mods','create','packs',$store,'local','sample.express') @('already exists')
    $null=Invoke-ModCheck @('mods','switch',$store,'express')
    Invoke-ModCheck @('resume',"$Folder/day1",'1',"$Folder/day2",$store) > "$Folder/day2.log"
    Invoke-ModCheck @('hourly','2',"$Folder/direct",'packs/base','packs/sample.express') > "$Folder/direct.log"
    if ((Get-FileHash "$Folder/day2").Hash -ne (Get-FileHash "$Folder/direct").Hash) {throw 'profile restore mismatch'}
    $null=Invoke-ModCheck @('mods','verify','packs',$store,'express')
    $saved=Invoke-ModCheck @('mods','profiles',$store) | ConvertFrom-Json -AsHashtable
    if ($saved.active -ne 'express' -or $saved.profiles.Count -ne 2) {throw 'active or profile count'}
    Write-Output 'mod conflict, swap and original saves match'

    $source="$Folder/source"
    $null=New-Item -ItemType Directory -Path $source
    foreach ($p in 'base','sample.harvest','sample.bulletin') {
        Copy-Item -LiteralPath "packs/$p" -Destination "$source/$p" -Recurse
    }
    $null=Invoke-ModCheck @('mods','create',$source,$store,'old','sample.harvest','sample.bulletin')
    $old=Invoke-ModCheck @('mods','switch',$store,'old')
    Copy-Item -LiteralPath "$source/sample.harvest" -Destination "$source/new" -Recurse
    $file="$source/new/manifest.toml"
    (Get-Content -Raw -LiteralPath $file).Replace('0.1.0','0.2.0') | Set-Content -LiteralPath $file -NoNewline
    $null=Invoke-ModCheck @('mods','verify',$source,$store,'old')
    $null=Invoke-ModCheck @('mods','update',$source,$store,'old','new')
    $new=Invoke-ModCheck @('mods','show',$store,'new') | ConvertFrom-Json -AsHashtable
    if ($new.packs[-1].version -ne '0.2.0') {throw 'update missed higher version'}
    Add-Content -LiteralPath "$source/sample.bulletin/en.json" -Value ' '
    Assert-ModFailure 'translation' @('mods','verify',$source,$store,'old') @('changed pack file sample.bulletin/en.json')
    Add-Content -LiteralPath "$source/sample.harvest/rules.json" -Value ' '
    Assert-ModFailure 'logic' @('mods','verify',$source,$store,'old') @('changed pack file sample.harvest/rules.json')
    Move-Item -LiteralPath $source -Destination "$Folder/uninstalled"
    $null=Invoke-ModCheck @('mods','switch',$store,'new')
    if ((Invoke-ModCheck @('mods','switch',$store,'old')) -cne $old) {throw 'offline rollback failed'}
    Write-Output 'mod lock, upgrade, drift and offline rollback passed'
} finally {Pop-Location}
