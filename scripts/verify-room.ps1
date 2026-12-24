param(
    [string]$Folder, [switch]$LockedContent, [switch]$Relief, [string[]]$Presentation,
    [string[]]$Packs=@('packs/sample.joint','packs/sample.diplomacy'),
    [string]$Workspace=(Split-Path $PSScriptRoot -Parent),
    [string]$Bin=(Join-Path $PSScriptRoot '../target/debug'),
    [string]$Config='packs/sample.room/room.json', [string]$EventKey, [string]$OptionKey
)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath $Workspace
$children=[Collections.Generic.List[Diagnostics.Process]]::new()
try {
    if (!$Folder) { $Folder='output/room-'+[guid]::NewGuid().ToString('N').Substring(0,8) }
    New-Item -ItemType Directory -Force -Path $Folder | Out-Null
    $root=(Resolve-Path $Folder).Path
    $run=Join-Path $root 'network'
    $logic=Join-Path $root 'room-content/logic.json'
    $server=Join-Path $Bin 'game-server.exe'
    $client=Join-Path $Bin 'game-peer.exe'
    $cli=Join-Path $Bin 'game-cli.exe'
    $countries=(Get-Content -LiteralPath $Config -Raw | ConvertFrom-Json).countries
    if ($Relief) {
        $EventKey='sample.relief:policy'
        $OptionKey='sample.relief:boost'
    }
    if ($LockedContent) {
        $logic=Join-Path $root 'room-content'
        [string[]]$distribution=if ($Presentation) {$Presentation} else {$Packs}
        & $cli compile $logic @distribution > "$root/room-content.log"
    } else {
        & $cli diplomacy-compile packs/sample.joint/map.json packs/sample.joint/joint.json packs/sample.diplomacy/rules.json 1939-09-01 "$root/room-content"
    }
    if ($LASTEXITCODE) {throw "room compile failed"}
    [string[]]$inputs=if ($LockedContent) {$Packs} else {$logic}
    function Start-RoomProcess([string]$File,[string[]]$Parameters) {
        $p=[Diagnostics.Process]::new()
        $p.StartInfo.FileName=(Resolve-Path $File).Path
        $p.StartInfo.WorkingDirectory=$PWD.Path
        $p.StartInfo.UseShellExecute=$false
        $p.StartInfo.CreateNoWindow=$true
        $p.StartInfo.RedirectStandardInput=$true
        $p.StartInfo.RedirectStandardOutput=$true
        $p.StartInfo.RedirectStandardError=$true
        foreach ($arg in $Parameters) {$p.StartInfo.ArgumentList.Add($arg)}
        if (!$p.Start()) {throw "failed to launch $File"}
        $children.Add($p)
        return $p
    }
    function Read-RoomLine($Process) {
        $task=$Process.StandardOutput.ReadLineAsync()
        if (!$task.Wait(15000)) {throw "room response timeout"}
        if (!$task.Result) {throw "unexpected exit $($Process.StandardError.ReadToEnd())"}
        return $task.Result
    }
    function Receive-RoomView($Process,[string]$Line='') {
        if ($Line) {$Process.StandardInput.WriteLine($Line)}
        $reply=(Read-RoomLine $Process) | ConvertFrom-Json -AsHashtable -Depth 80
        if ($reply.result.Err) {throw "command $Line failed $($reply.result.Err)"}
        return $reply.view
    }
    function Stop-RoomProcess($Process) {
        if (!$Process.HasExited) {$Process.Kill()}
        if (!$Process.WaitForExit(5000)) {throw "process failed to stop"}
    }
    function Open-RoomPair([string]$Mode) {
        $parameters=@($Mode,'127.0.0.1:0',$run)
        if ($Mode -eq 'new') {$parameters+=$Config}
        if ($Mode -eq 'new') { $parameters+=$inputs } else { $parameters+=$logic }
        $s=Start-RoomProcess $server $parameters
        $address=(Read-RoomLine $s) -replace '^room ',''
        $a=Start-RoomProcess $client @($address,"$run/seat-0.json",$logic)
        $first=Receive-RoomView $a
        $b=Start-RoomProcess $client (@($address,"$run/seat-1.json") + $inputs)
        $second=Receive-RoomView $b
        if ($first.country -cne $countries[0] -or $second.country -cne $countries[1]) {throw "wrong seat"}
        return @{Server=$s; A=$a; B=$b; Address=$address; First=$first; Second=$second}
    }
    $pair=Open-RoomPair 'new'
    foreach ($p in @($pair.A,$pair.B)) {
        $null=Receive-RoomView $p 'poll'
        $null=Receive-RoomView $p '{"ready":true}'
    }
    $null=Receive-RoomView $pair.A 'poll'
    $v=Receive-RoomView $pair.A '"start"'
    if ($EventKey) {
        $v=Receive-RoomView $pair.A '"step"'
        $item=$v.state.events.pending[0]
        $choice=@($item.options | Where-Object key -CEQ $OptionKey)
        if ($item.key -cne $EventKey -or $choice.Count -ne 1 -or !$choice[0].available) {throw "missing agenda $EventKey / $OptionKey"}
        $intent=@{event=@{government=$v.state.government;request=1;instance=$item.instance;option=$choice[0].index}}
    } else {
        $order=Get-Content packs/sample.ai/national.json -Raw | ConvertFrom-Json -AsHashtable
        $intent=@{control=@{government=$v.state.government;request=1;order=$order}}
    }
    $submit=@{submit=@{tick=$v.state.next_tick;intent=$intent}} | ConvertTo-Json -Compress -Depth 40
    $v=Receive-RoomView $pair.A $submit
    if (!$v.'ticket/1' -or $v.'ticket/1'.receipt) {throw "expected queued order"}
    # Abrupt restart after admission. No client or server receives a shutdown command.
    Stop-RoomProcess $pair.Server
    Stop-RoomProcess $pair.A
    Stop-RoomProcess $pair.B
    $old=$pair.Address.Split('#')[1]
    $pair=Open-RoomPair 'resume'
    if ($pair.Address.EndsWith($old) -or !$pair.First.'ticket/1' -or $pair.Second.'ticket/1') {throw "restore failed"}
    $null=Receive-RoomView $pair.A 'poll'
    $v=Receive-RoomView $pair.A '"step"'
    if ($EventKey) {
        $v=Receive-RoomView $pair.A $submit
        if ($v.'ticket/1'.receipt.decision -ne 'Applied' -or $v.state.next_tick -ne 2 -or
            $v.state.events.production.Count -ne 1 -or
            $v.state.events.production[0].option -cne $OptionKey) {throw "choice retry diverged for $OptionKey"}
        $other=Receive-RoomView $pair.B 'full'
        if ($other.'ticket/1' -or $other.state.events.production -or
            ($Relief -and $other.state.events.region_state.'sample.relief:route'.ContainsKey('demo:west'))) {throw 'private choice leaked'}
        foreach ($hour in 3..48) {$v=Receive-RoomView $pair.A '"step"'}
        $full=Receive-RoomView $pair.A 'full'
        if ($Relief -and $full.state.events.region_state.'sample.relief:reviews'.'demo:west' -ne 1) {throw 'wrong review count'}
    } else {
        if (!$v.ai.pending -or $v.state.next_tick -ne 1) {throw "missing authorization"}
        Stop-RoomProcess $pair.A
        $wait=[Diagnostics.Stopwatch]::StartNew()
        do {
            $v=Receive-RoomView $pair.B 'poll'
            if ($wait.Elapsed.TotalSeconds -gt 5) {throw "disconnect not detected"}
        } while ($v.room.seats[0].online)
        if ($v.ai.pending -or $v.'ticket/1') {throw "private grant leaked"}
        $a=Start-RoomProcess $client @($pair.Address,"$run/seat-0.json",$logic)
        $v=Receive-RoomView $a
        if (!$v.ai.pending) {throw "pending grant lost"}
        $v=Receive-RoomView $a $submit
        if ($v.'ticket/1'.receipt.decision -ne 'Applied' -or $v.state.next_tick -ne 1) {throw "retry advanced clock"}
        foreach ($hour in 2..4) {$v=Receive-RoomView $a '"step"'}
        $full=Receive-RoomView $a 'full'
        if ($full.ai.recent.Count -ne 4 -or $full.next_request -ne 6 -or $v.state.next_tick -ne 4) {throw "AI dispatch diverged"}
    }
    $full | ConvertTo-Json -Depth 80 | Set-Content "$root/room-visible.json" -Encoding utf8
    Stop-RoomProcess $pair.Server
    & $server export "$root/room-restored.json" $run $inputs
    if ($LASTEXITCODE) {throw "room export failed"}
    if ($EventKey) {
        & $cli ai-run $logic $countries[0] 1 "$root/pending.json" > "$root/open.log"
        if ($LASTEXITCODE) {throw "agenda opening failed"}
        & $cli event-choose "$root/pending.json" $countries[0] $item.instance $OptionKey "$root/choice.json" $logic > "$root/choice.log"
        if ($LASTEXITCODE) {throw "choice failed"}
        & $cli resume "$root/choice.json" 2 "$root/room-direct.json" $logic > "$root/room-direct.log"
    } else {
        & $cli ai-run $logic $countries[0] 4 "$root/room-direct.json" - packs/sample.ai/national.json > "$root/room-direct.log"
    }
    if ($LASTEXITCODE -or (Get-FileHash "$root/room-restored.json").Hash -ne (Get-FileHash "$root/room-direct.json").Hash) {throw "room save divergence"}
    Write-Output "room saves match ($Folder)"
} finally {
    foreach ($child in $children) {
        if (!$child.HasExited) {$child.Kill(); $child.WaitForExit()}
        $child.Dispose()
    }
    Pop-Location
}
