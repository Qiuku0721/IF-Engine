#requires -Version 7.0
param([string]$Folder=('output/remote-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
$bin="$repo/target/debug"
$dir=(New-Item -ItemType Directory -Path $Folder).FullName
function Start-MapWorker([string]$Program,[string[]]$Parameters,[string]$Label){
    $info=[Diagnostics.ProcessStartInfo]::new("$bin/$Program.exe")
    $info.WorkingDirectory=$dir
    $info.UseShellExecute=$false
    $info.CreateNoWindow=$true
    $info.WindowStyle='Hidden'
    $info.Environment['IF_ROOM_STOP']="$until"
    $info.RedirectStandardOutput=$info.RedirectStandardError=$true
    $info.StandardOutputEncoding=$info.StandardErrorEncoding=[Text.Encoding]::UTF8
    foreach($arg in $Parameters){$info.ArgumentList.Add($arg)}
    $p=[Diagnostics.Process]::Start($info)
    $jobs.Add($p)
    @{proc=$p;out=$p.StandardOutput.ReadLineAsync();err=$p.StandardError.ReadToEndAsync();name=$Label}
}
Push-Location $dir
$jobs=[Collections.Generic.List[Diagnostics.Process]]::new()
try {
    Copy-Item "$repo/packs/world.relief" -Destination pack -Recurse
    '{"countries":["tide:north","tide:south"]}' | Set-Content config.json
    & "$bin/game-cli.exe" compile bundle pack > manifest.log
    if($LASTEXITCODE){throw 'compile failed'}
    foreach($until in 168,336){
        $params=if($until -eq 168){@('new','127.0.0.1:0','room','config.json','bundle')}else{@('resume','127.0.0.1:0','room','bundle')}
        $hostJob=Start-MapWorker game-server $params "server-$until"
        if(!$hostJob.out.Wait(60000) -or $hostJob.out.Result -notmatch '^room (.+)$'){throw "server failed $until"}
        $address=$Matches[1]
        $seats=foreach($n in 0,1){Start-MapWorker game-client @('remote-probe',$address,"room/seat-$n.json",'bundle') "seat$n-$until"}
        $limit=[datetime]::UtcNow.AddMinutes(4)
        do{
            Start-Sleep -Milliseconds 300
            foreach($j in $seats){
                if($j.proc.HasExited -and $j.proc.ExitCode){throw "$($j.name) failed"}
            }
            if([datetime]::UtcNow -gt $limit){throw "timeout at $until"}
        }while(!$seats[0].proc.HasExited -or !$seats[1].proc.HasExited)
        foreach($j in $seats){
            $j.err.Result | Set-Content "$($j.name).log"
            $line=(@($j.out.Result)+@($j.proc.StandardOutput.ReadToEnd() -split "\r?\n") | Where-Object {$_ -match "^seat="}) | Select-Object -First 1
            if($line -notmatch "to=$until .*privacy=ok"){throw 'missing measurements'}
            $line
            $line | Add-Content metrics.log
        }
        $hostJob.proc.Kill()
        $hostJob.proc.WaitForExit()
    }
    foreach($item in 'rejoined','draft-checked','north-168.png','south-168.png','north-336.png','south-336.png'){
        if(!(Test-Path $item)){throw "missing $item"}
    }
    & "$bin/game-server.exe" export remote.json room bundle
    if($LASTEXITCODE){throw 'checkpoint replay failed'}
    $slot=[guid]::NewGuid().ToString('N')
    & "$bin/game-client.exe" campaign-new pack tide:north $slot
    if($LASTEXITCODE){throw 'new failed'}
    $old=$env:IF_RELIEF_PROBE
    try{
        $env:IF_RELIEF_PROBE='joint'
        & "$bin/game-client.exe" campaign-smoke pack tide:north $slot *> local.log
        if($LASTEXITCODE){throw 'local route failed'}
    }finally{$env:IF_RELIEF_PROBE=$old}
    $hash=(Get-FileHash remote.json).Hash
    if($hash -ne (Get-FileHash "output/campaigns/$slot/world.json").Hash){throw 'world mismatch'}
    "336 hours matched $hash"
}finally{
    foreach($p in $jobs){if(!$p.HasExited){$p.Kill();$p.WaitForExit()}}
    foreach($j in @($hostJob)+@($seats)){if($j){$j.err.Result | Set-Content "$($j.name).log"}}
    foreach($p in $jobs){$p.Dispose()}
    Pop-Location
}
