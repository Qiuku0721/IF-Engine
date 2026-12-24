# Run from an extracted, single-scenario kit using PowerShell 7.
$ErrorActionPreference='Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $selection=Get-Content -Raw selection.json | ConvertFrom-Json
    $project=$selection.project
    $out=(New-Item -ItemType Directory -Path ('run-'+[guid]::NewGuid().ToString('N'))).FullName
    function Invoke-ScenarioCli([string[]]$Parameters) {
        $result=& .\game-cli.exe @Parameters
        if ($LASTEXITCODE) {throw "game-cli failed $Parameters"}
        $result
    }
    $info=Invoke-ScenarioCli @('author','check','packs',$project) | ConvertFrom-Json
    $event=$info.events[0]
    Write-Output "$($event.title)   $($info.date)   $($info.days) 天"
    Write-Output "scenario=$($info.scenario) lock=$($info.lock)"
    $report=Invoke-ScenarioCli @('author','preview','packs',$project,$event.id,'1',"$out/preview") | ConvertFrom-Json -Depth 60
    $preview=$report.preview
    if ($preview.branches.Count -ne 2) {throw 'missing branches'}
    foreach ($branch in $preview.branches) {
        $prefix="$out/$($branch.option.index)"
        Write-Output "$($branch.option.title)   第 2 天末库存 $($branch.result.industry.stock)"
        Invoke-ScenarioCli @('event-choose',"$out/preview/pending.json",$preview.country,$preview.instance,$branch.option.key,"$prefix.chosen",$project) > "$prefix.log"
        Invoke-ScenarioCli @('resume',"$prefix.chosen",$info.days,"$prefix.end","$out/preview/bundle") > "$prefix.end.log"
        Invoke-ScenarioCli @('resume',"$out/preview/$($branch.save)",($info.days-2),"$prefix.restored",$project) > "$prefix.restored.log"
        $hash=(Get-FileHash "$prefix.end").Hash
        if ($hash -cne (Get-FileHash "$prefix.restored").Hash) {throw 'campaign diverged'}
        Write-Output "day $($info.days) SHA-256 $hash"
    }
    .\verify-room.ps1 -Workspace $PSScriptRoot -Bin $PSScriptRoot -Folder "$out/tcp" -LockedContent `
        -Packs @($project) -Config room.json -EventKey $event.id -OptionKey $selection.option
    $expected=$preview.branches | Where-Object {$_.option.key -ceq $selection.option}
    if ((Get-FileHash "$out/preview/$($expected.save)").Hash -cne (Get-FileHash "$out/tcp/room-restored.json").Hash) {
        throw 'preview and room diverged'
    }
    Write-Output "单机终局、预览与双席房间恢复对照通过。输出目录 $out"
} finally {Pop-Location}
