# Run in an isolated working directory, including the campaign and screenshots.
param([string]$Folder=('output/world-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
$map=Join-Path $repo 'packs/world.base'
$client=Join-Path $repo 'target/debug/game-client.exe'
$cli=Join-Path $repo 'target/debug/game-cli.exe'
$oldRegion=$env:IF_FOCUS_REGION
$oldZoom=$env:IF_FOCUS_ZOOM
Push-Location -LiteralPath (New-Item -ItemType Directory -Path $Folder).FullName
try {
    function Invoke-WorldTool($Executable,[string[]]$Parameters) {
        $result=& $Executable @Parameters
        if ($LASTEXITCODE) {throw "failed $Executable $Parameters"}
        $result
    }
    $info=Invoke-WorldTool $client @('campaign-info',$map) | ConvertFrom-Json -AsHashtable
    if ($info.countries.Count -ne 242 -or $info.days -ne 90 -or !$info.labels['earth:chn']) {
        throw 'unexpected world catalog'
    }
    Invoke-WorldTool $cli @('hourly','30','day30',$map) > day30.log
    Invoke-WorldTool $cli @('resume','day30','60','resumed',$map) > resume.log
    Invoke-WorldTool $cli @('hourly','90','direct',$map) > direct.log
    if ((Get-FileHash direct).Hash -ne (Get-FileHash resumed).Hash) {throw 'world save divergence'}
    Write-Output "90 days matched $((Get-FileHash direct).Hash)"
    $slot=[guid]::NewGuid().ToString('N')
    Invoke-WorldTool $client @('campaign-new',$map,'earth:chn',$slot)
    foreach ($focus in 'overview','gbr','bel','jpn') {
        $env:IF_FOCUS_REGION=if($focus -ne 'overview'){"earth:r_$focus"}else{$null}
        $env:IF_FOCUS_ZOOM='12'
        Invoke-WorldTool $client @('campaign-smoke',$map,'earth:chn',$slot) > "$focus.log"
        Move-Item -LiteralPath output/content-map.png -Destination "$focus.png"
        Write-Output "Captured $focus.png"
    }
} finally {
    $env:IF_FOCUS_REGION=$oldRegion
    $env:IF_FOCUS_ZOOM=$oldZoom
    Pop-Location
}
