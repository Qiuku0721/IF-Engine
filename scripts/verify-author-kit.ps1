#requires -Version 7.0
param([Parameter(Mandatory)][string]$Zip)
$ErrorActionPreference='Stop'
$zipPath=(Resolve-Path -LiteralPath $Zip).Path
$dir=Join-Path ([IO.Path]::GetTempPath()) ("IF 事件工坊 "+[guid]::NewGuid().ToString('N'))
[IO.Compression.ZipFile]::ExtractToDirectory($zipPath,$dir)
$oldPath=$env:PATH
$oldSmoke=$env:IF_AUTHOR_SMOKE
$oldEncoding=[Console]::OutputEncoding
Push-Location -LiteralPath $dir
try {
    $env:PATH="$PSHOME;$env:SystemRoot\System32;$env:SystemRoot"
    $env:IF_AUTHOR_SMOKE='1'
    [Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
    if ((Get-Command cargo,rustc -ErrorAction SilentlyContinue)) {throw 'Rust unexpectedly available'}
    if (!(Test-Path docs/author-guide.md) -or !(Test-Path packs/world.base/manifest.toml) -or
        !(Test-Path packs/world.base/opening.json) -or @(Get-ChildItem packs -Recurse -File).Count -ne 2) {throw 'unexpected kit inputs'}
    function Invoke-KitJson([string[]]$Arguments) {
        $json=& .\game-cli.exe @Arguments
        if ($LASTEXITCODE) {throw "kit command failed: $Arguments"}
        ($json -join "`n") | ConvertFrom-Json -AsHashtable -Depth 100
    }
    foreach($kind in 'mill','harbor'){
        $id="studio.$kind"
        $draft="草稿 $kind"
        $title="冬粮储备 $kind"
        $meta=Invoke-KitJson @('author','new',$kind,$id,$draft,'2','100','35','5000',$title)
        $info=Invoke-KitJson @('author','check','packs',$draft)
        if (($info.order -join ',') -cne "world.base,$id" -or $info.events[0].title -cne $title -or
            $info.map.version -ne 'earth-v1' -or $info.days -ne 90) {throw "kit dependencies or UTF-8: $kind"}
        $v=Invoke-KitJson @('author','preview','packs',$draft,$meta.event,'2',"$kind-preview")
        $t=Invoke-KitJson @('author','test','packs',$draft,'1',"$kind-test")
        if($v.preview.branches.Count -ne 2 -or $v.preview.branches[0].result.industry.stock -ne 436 -or
            $v.preview.branches[1].result.industry.stock -ne 501 -or
            (Get-FileHash "$kind-test/test.json").Hash -ne (Get-FileHash "$kind-preview/before.json").Hash) {
            throw "branch results or checkpoint mismatch: $kind"
        }
        $map=Get-Content "$kind-test/bundle/report.json" -Raw | ConvertFrom-Json -AsHashtable -Depth 100
        if ($map.opening.regions.Count -ne 242 -or !$map.opening.regions[$meta.region].controller_source) {
            throw "missing opening report: $kind"
        }
        'private' | Set-Content "$draft/notes.txt"
        $e=Invoke-KitJson @('author','export','packs',$draft,"packs/$id")
        $again=Invoke-KitJson @('author','check','packs',"packs/$id")
        $offline=Invoke-KitJson @('content-info',"$kind-test/bundle")
        foreach($r in $v,$t,$e,$again,$offline){
            if ($r.lock -cne $info.lock -or $r.scenario -cne $info.scenario) {throw "kit drift: $kind"}
        }
        if (@(Get-ChildItem "packs/$id" -File).Count -ne 2) {throw 'unexpected private files'}
        Write-Output "$kind | source, preview 436/501, checkpoint, export and offline reload passed"
    }
    foreach ($kind in 'mill','harbor') {
        & .\Start.cmd -Smoke "window-$kind" -SmokeTemplate $kind
        if ($LASTEXITCODE -or !(Test-Path "window-$kind/preview.png")) {throw "packaged WPF smoke failed: $kind"}
        Write-Output "Start.cmd $kind | CP936 and Chinese branch labels passed"
    }
    Write-Output "ZIP verified without Rust: $dir"
} finally {
    Pop-Location
    $env:PATH=$oldPath
    $env:IF_AUTHOR_SMOKE=$oldSmoke
    [Console]::OutputEncoding=$oldEncoding
}
