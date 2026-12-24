#requires -Version 7.0
param([string]$Folder=("output/worker-"+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
$client="$root/target/debug/game-client.exe"
Push-Location (New-Item -ItemType Directory -Path $Folder).FullName
try {
    Copy-Item "$root/packs/world.relief" pack -Recurse
    & "$root/target/debug/game-cli.exe" compile bundle pack > manifest.log
    if($LASTEXITCODE){throw 'export failed'}
    $baseline=$null
    foreach($threads in 0,4){foreach($delay in 0,180){
        $slot=[guid]::NewGuid().ToString('N')
        & $client campaign-new bundle tide:north $slot
        if($LASTEXITCODE){throw 'new failed'}
        $info=[Diagnostics.ProcessStartInfo]::new($client)
        $info.WorkingDirectory=$PWD.Path
        $info.UseShellExecute=$false
        $info.CreateNoWindow=$true
        $info.WindowStyle='Hidden'
        $info.RedirectStandardOutput=$info.RedirectStandardError=$true
        $info.Environment['IF_WORKER_DELAY_MS']="$delay"
        $info.Environment['IF_WORKER_THREADS']="$threads"
        foreach($arg in 'campaign-thread-probe','bundle','tide:north',$slot){$info.ArgumentList.Add($arg)}
        $p=[Diagnostics.Process]::Start($info)
        $out=$p.StandardOutput.ReadToEndAsync()
        $err=$p.StandardError.ReadToEndAsync()
        $peak=0
        $limit=[datetime]::UtcNow.AddMinutes(2)
        $log="worker-$threads-$delay.log"
        try{
            while(!$p.WaitForExit(5)){
                if([datetime]::UtcNow -gt $limit){throw 'worker timeout'}
                $p.Refresh()
                if(!$p.HasExited){$peak=[math]::Max([long]$peak,$p.PeakWorkingSet64)}
            }
            $out.Result,$err.Result | Set-Content $log
            if($p.ExitCode){throw "worker failed $log"}
        }finally{
            if(!$p.HasExited){$p.Kill();$p.WaitForExit()}
            $p.Dispose()
        }
        $line=(Select-String -Path $log -Pattern '^worker_probe').Line
        if($line -notmatch 'advance_interactions=(\d+) save_interactions=(\d+)'){throw 'no metrics'}
        if($delay -gt 0 -and ([int]$Matches[1] -lt 2 -or [int]$Matches[2] -lt 2)){throw 'no interaction during simulated stalls'}
        "threads=$threads delay_ms=$delay peak_MiB=$([math]::Round($peak/1MB,2)) $line"
        $dir="output/campaigns/$slot"
        $status=& $client campaign-check pack tide:north $slot | ConvertFrom-Json
        if($LASTEXITCODE -or $status.tick -ne 24 -or $status.pending -ne 0){throw 'restore failed'}
        $hash=(Get-FileHash "$dir/world.json").Hash
        if(!$baseline){$baseline=$hash}
        if($hash -ne $baseline -or (Get-FileHash "$dir/world.auto.json").Hash -ne $baseline){throw 'world mismatch'}
        "tick=24 world=$hash"
    }}
}finally{
    Pop-Location
}
