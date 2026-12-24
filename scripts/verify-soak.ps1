# Long-running release checks, separate from the desktop smoke suite.
param([string]$Folder=('output/soak-'+[guid]::NewGuid().ToString('N').Substring(0,8)))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
$oldSoak=$env:WORKSERVER_SOAK
try {
    $root=(New-Item -ItemType Directory -Path $Folder).FullName
    Write-Output "soak output $root"
    & {
        rustc -Vv
        Get-CimInstance Win32_Processor | Format-List Name,NumberOfLogicalProcessors
        Get-CimInstance Win32_OperatingSystem | Format-List Caption,TotalVisibleMemorySize
        Get-CimInstance Win32_VideoController | Format-List Name,DriverVersion
        powercfg /getactivescheme
    } *> "$root/environment.log"
    .\scripts\cargo.ps1 -CargoArguments @('build','-p','game-session','--example','soak','--release','--locked')
    $env:WORKSERVER_SOAK=$root
    .\scripts\cargo.ps1 -CargoArguments @('test','--release','-p','game-session','--test','integrated','--locked','--','campaign_matrix','--nocapture') *> "$root/matrix.log"
    Get-Content "$root/matrix.log" -Tail 12
    foreach ($suffix in 'days','json'){
        $reference=(Get-FileHash "$root/Raid-42-1.$suffix").Hash
        foreach($threads in 2,4,8) {
            if((Get-FileHash "$root/Raid-42-$threads.$suffix").Hash -ne $reference){throw "raid differs for $threads threads"}
        }
    }
    foreach ($mode in 'scale','fixed','growth','room') {
        $process=Start-Process -WindowStyle Hidden -FilePath '.\target\release\examples\soak.exe' -PassThru `
            -ArgumentList @($mode,('"'+$root+'"')) -RedirectStandardOutput "$root/$mode.log" -RedirectStandardError "$root/$mode.err"
        $timer=[Diagnostics.Stopwatch]::StartNew()
        $samples=[Collections.Generic.List[object]]::new()
        while (!$process.WaitForExit(100)) {
            $process.Refresh()
            if ($process.HasExited) { break }
            $samples.Add([pscustomobject]@{ms=$timer.ElapsedMilliseconds;working_bytes=$process.WorkingSet64;peak_bytes=$process.PeakWorkingSet64})
        }
        $process.WaitForExit()
        $samples | Export-Csv -NoTypeInformation -LiteralPath "$root/$mode-memory.csv"
        if ($process.ExitCode -ne 0) {Get-Content "$root/$mode.err";throw "$mode failed"}
        Get-Content "$root/$mode.log" | Select-String 'summary |days=1827 |room day=365|_us n=|_bytes n=' | ForEach-Object {$_.Line}
        Write-Output "$mode peak working bytes $(($samples | Measure-Object peak_bytes -Maximum).Maximum)"
    }
    .\scripts\verify-baseline.ps1 -Folder $root -Suite soak
    Write-Output 'soak verification finished'
} finally {
    $env:WORKSERVER_SOAK=$oldSoak
    Pop-Location
}
