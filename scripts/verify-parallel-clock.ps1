#requires -Version 7.0
param([string]$Folder=("output/parallel-"+[guid]::NewGuid().ToString('N')),[int]$Runs=5)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
Push-Location $root
try{
    cargo build --release --locked -p game-session --example clock_bench
    if($LASTEXITCODE){throw 'release build failed'}
    $dir=(New-Item -ItemType Directory -Path $Folder).FullName
    $rows=foreach($name in 'world.base','world.corridor','world.relief','sample.joint'){
        $baseline=$null
        for($run=0;$run -le $Runs;$run++){
            foreach($threads in 0,1,2,4){
                $info=[Diagnostics.ProcessStartInfo]::new("$root/target/release/examples/clock_bench.exe")
                $info.UseShellExecute=$false
                $info.CreateNoWindow=$true
                $info.WindowStyle='Hidden'
                $info.RedirectStandardOutput=$info.RedirectStandardError=$true
                $info.ArgumentList.Add($name)
                $info.ArgumentList.Add("$threads")
                $p=[Diagnostics.Process]::Start($info)
                $out=$p.StandardOutput.ReadToEndAsync()
                $err=$p.StandardError.ReadToEndAsync()
                $peak=0
                try{
                    while(!$p.WaitForExit(1)){
                        $p.Refresh()
                        if(!$p.HasExited){$peak=[math]::Max([long]$peak,$p.PeakWorkingSet64)}
                    }
                    if($p.ExitCode -ne 0 -or $err.Result -notmatch 'days=(\d+) hours_s=([\d.]+) receipt_us_p95=(\d+)'){throw $err.Result}
                    $days=[int]$Matches[1]
                    $rate=[double]$Matches[2]
                    $latency=[int]$Matches[3]
                    if(!$baseline){$baseline=$out.Result}
                    if($out.Result -cne $baseline -or $days -ne ($out.Result.Trim() -split "`n").Count){throw "trace mismatch $name $run $threads"}
                    if($run -eq 1){$out.Result | Set-Content -NoNewline "$dir/$name-$threads.trace"}
                    if($run -gt 0){
                        [pscustomobject]@{pack=$name;threads=$threads;run=$run;days=$days;hours_s=$rate;receipt_us_p95=$latency;peak_MB=[math]::Round($peak/1MB,2)}
                    }
                }finally{$p.Dispose()}
            }
        }
    }
    $rows | Export-Csv "$dir/results.csv" -NoTypeInformation
    $rows | Group-Object pack,threads | ForEach-Object {
        $r=$_.Group
        $i=[math]::Floor($r.Count/2)
        [pscustomobject]@{pack=$r[0].pack;threads=$r[0].threads;hours_s=($r.hours_s|Sort-Object)[$i];receipt_us_p95=($r.receipt_us_p95|Sort-Object)[$i];peak_MB=($r.peak_MB|Measure-Object -Maximum).Maximum}
    } | Export-Csv "$dir/summary.csv" -NoTypeInformation
    Get-Content "$dir/summary.csv"
}finally{Pop-Location}
