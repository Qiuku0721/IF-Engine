param([string]$Folder = ('output/integrated-' + [guid]::NewGuid().ToString('N').Substring(0,8)))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    if (!(Test-Path -LiteralPath $Folder)) { New-Item -ItemType Directory -Path $Folder | Out-Null }
    function Invoke-IntegratedCheck([string[]]$Parameters) {
        & .\target\debug\game-cli.exe @Parameters >> "$Folder/integrated.log"
        if ($LASTEXITCODE -ne 0) {throw "integrated CLI failed $Parameters"}
    }
    $base='packs/sample.joint'
    $source=@("$base/map.json","$base/joint.json",'packs/sample.diplomacy/rules.json','1939-09-01')
    $logic="$Folder/integrated/logic.json"
    Invoke-IntegratedCheck (@('diplomacy-compile')+$source+@("$Folder/integrated","$base/population.json"))
    $grant='packs/sample.ai/national.json'
    Invoke-IntegratedCheck @('ai-run',$logic,'demo:a','24',"$Folder/integrated-cargo.json",'-',$grant)
    Invoke-IntegratedCheck @('ai-run',$logic,'demo:a','2136',"$Folder/integrated-restored.json","$Folder/integrated-cargo.json")
    Invoke-IntegratedCheck @('ai-run',$logic,'demo:a','2160',"$Folder/integrated-direct.json",'-',$grant)
    $state=Get-Content -Raw -LiteralPath "$Folder/integrated-cargo.json" | ConvertFrom-Json
    if ($state.info.format -ne 15 -or $state.state.admin.holdings[0].escrow -ne 120 -or
        ($state.state.people.mobilized | Measure-Object -Sum).Sum -ne 2900) {throw 'missing integrated balances'}
    if ((Get-FileHash "$Folder/integrated-direct.json").Hash -ne (Get-FileHash "$Folder/integrated-restored.json").Hash) {
        throw 'integrated replay differs'
    }
    Write-Output "integrated saves match ($Folder)"
    $old='crates/session/tests/fixtures/round17'
    Invoke-IntegratedCheck @('joint-compile',"$base/map.json","$base/joint.json",'1939-09-01',"$Folder/compat-joint")
    Invoke-IntegratedCheck (@('diplomacy-compile')+$source+@("$Folder/compat-dip"))
    Invoke-IntegratedCheck @('joint-run',"$Folder/compat-joint/logic.json",'demo:b','24',"$Folder/from-12.json","$old/joint-cargo.json","$base/raid.json")
    Invoke-IntegratedCheck @('diplomacy-run',"$Folder/compat-dip/logic.json",'demo:b','66',"$Folder/from-13.json","$old/dip-part.json")
    Invoke-IntegratedCheck @('ai-run',"$Folder/compat-dip/logic.json",'demo:b','72',"$Folder/from-14.json","$old/ai-part.json")
    $expected=@{
        12='66E6572372C944A29E671C01FB81C5086CB15AA3B298A2E3F80401B816B0E9BD'
        13='9212E2E9C6A6E86093DE945B7F66323A9D9EBDDA4473BB38D9C91E1B32F5244B'
        14='69D2761E1C005FA51E2E80E5F2B4DCEDA65496E5580052788E8C5DDB88B761F5'
    }
    foreach ($format in 12,13,14) {
        $actual=(Get-FileHash "$Folder/from-$format.json").Hash
        if ($actual -ne $expected[$format]) { throw "round 17 format $format diverged $actual" }
        Write-Output "round 17 format $format replay matched $actual"
    }
} finally { Pop-Location }
