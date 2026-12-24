# PowerShell 7. Each campaign runs with only its own pack installed.
param([string]$Folder=("output/openings-"+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$repo=Split-Path $PSScriptRoot -Parent
$client=Join-Path $repo 'target/debug/game-client.exe'
$cli=Join-Path $repo 'target/debug/game-cli.exe'
$root=(New-Item -ItemType Directory -Path $Folder).FullName
foreach ($case in @(
    @{id='world.base';country='earth:chn';days=90;seats=242},
    @{id='world.alternate';country='tide:north';days=30;seats=2}
)) {
    $id=$case.id
    $dir=(New-Item -ItemType Directory -Path "$root/$id").FullName
    Copy-Item -LiteralPath "$repo/packs/$id" -Destination "$dir/pack" -Recurse
    Push-Location $dir
    try {
        $info=& $client campaign-info pack | ConvertFrom-Json -AsHashtable
        if ($info.countries.Count -ne $case.seats -or $info.days -ne $case.days) {throw "$id catalog"}
        $slot=[guid]::NewGuid().ToString('N')
        $start=& $client campaign-new pack $case.country $slot | ConvertFrom-Json
        if (($start.flag -join ',') -ne ($info.flags[$case.country] -join ',')) {throw "$id flag mismatch"}
        & $cli hourly 10 checkpoint pack > checkpoint.log
        & $cli resume checkpoint ($case.days-10) resumed pack > resume.log
        & $cli hourly $case.days direct pack > direct.log
        $hash=(Get-FileHash direct).Hash
        if ($hash -ne (Get-FileHash resumed).Hash) {throw "$id save divergence"}
        Write-Output "$id $($info.date) $($case.seats) seats $($case.days) days matched $hash"
    } finally {Pop-Location}
}
