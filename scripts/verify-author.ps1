# Generated sources must work outside the editor on all four entry points.
param([string]$Folder=('output/author-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    $null=New-Item -ItemType Directory -Path $Folder
    $packs="$Folder/packs"
    $null=New-Item -ItemType Directory -Path $packs
    Copy-Item -LiteralPath 'packs/world.base' -Destination $packs -Recurse
    function Invoke-AuthorCheck([string[]]$Parameters,[string]$Program='game-cli') {
        $result=& ".\target\debug\$Program.exe" @Parameters
        if ($LASTEXITCODE) {throw "failed $Program $Parameters"}
        $result
    }
    foreach ($kind in 'mill','harbor') {
        $id="studio.$kind"
        $draft="$Folder/$kind"
        $preview="$draft-preview"
        $test="$draft-test"
        $meta=Invoke-AuthorCheck @('author','new',$kind,$id,$draft,'2','100','35','5000','冬粮储备计划') | ConvertFrom-Json -AsHashtable
        'private' | Set-Content -LiteralPath "$draft/notes.txt"
        $info=Invoke-AuthorCheck @('author','check',$packs,$draft) | ConvertFrom-Json -AsHashtable
        $report=Invoke-AuthorCheck @('author','preview',$packs,$draft,$meta.event,'2',$preview) | ConvertFrom-Json -AsHashtable
        $trial=Invoke-AuthorCheck @('author','test',$packs,$draft,'1',$test) | ConvertFrom-Json -AsHashtable
        if ((Get-FileHash "$test/test.json").Hash -ne (Get-FileHash "$preview/before.json").Hash) {throw 'pre-trigger checkpoint'}
        $export=Invoke-AuthorCheck @('author','export',$packs,$draft,"$packs/$id") | ConvertFrom-Json -AsHashtable
        if ((Test-Path -LiteralPath "$packs/$id/notes.txt") -or $export.lock -ne $info.lock -or
            $trial.lock -ne $info.lock -or $report.lock -ne $info.lock) {throw 'wrong export'}
        Invoke-AuthorCheck @('mods','create',$packs,"$Folder/store",$kind,$id) > "$draft.profile.json"
        $selected=Invoke-AuthorCheck @('mods','switch',"$Folder/store",$kind)
        $selected | Set-Content -LiteralPath "$draft.summary.json"
        $sources=@("$packs/world.base","$packs/$id")
        $reverse=$sources.Clone()
        [array]::Reverse($reverse)
        foreach ($prog in 'game-cli','game-client','game-server','game-peer') {
            foreach ($inputPaths in @($sources,$reverse,@("$preview/bundle"),@("$test/bundle"),@("$Folder/store"))) {
                if ((Invoke-AuthorCheck (@('content-info')+$inputPaths) $prog) -cne $selected) {throw "$prog disagrees for $kind"}
            }
        }
        $v=$report.preview
        if ($v.branches.Count -ne 2 -or $v.initial.tick -ne 25) {throw "missing branches $kind"}
        foreach ($b in $v.branches) {
            $path="$draft-$($b.option.index)"
            Invoke-AuthorCheck @('event-choose',"$preview/pending.json",$v.country,"$($v.instance)",$b.option.key,"$path.chosen","$Folder/store") > "$path.log"
            Invoke-AuthorCheck @('resume',"$path.chosen",'2',"$path.day3","$test/bundle") > "$path.day3.log"
            if ((Get-FileHash "$path.day3").Hash -ne (Get-FileHash "$preview/$($b.save)").Hash) {throw "branch differs $path"}
        }
        Write-Output "author $kind four binaries, two branch saves match scenario=$($info.scenario) lock=$($info.lock)"
        $options=@('--content-smoke',"--content=$test/bundle")
        if ($kind -eq 'harbor') {$options+='--smoke-day'}
        Invoke-AuthorCheck $options 'game-client' > "$test/client.log"
        Write-Output "--content-smoke author $kind passed"
    }
    # Exercise a political patch independently of event templates and keep the original geography.
    $draft="$Folder/transfer"
    $null=New-Item -ItemType Directory -Path $draft
    @'
format = 3
id = "studio.transfer"
version = "1.0.0"
api_version = 1
depends = ["world.base@^1"]
definitions = "new.json"
patches = "patch.json"
'@ | Set-Content "$draft/manifest.toml" -Encoding utf8NoBOM
    '{"countries":["studio.transfer:local"]}' | Set-Content "$draft/new.json" -Encoding utf8NoBOM
    $field="$draft/patch.json"
    '[{"table":"regions","id":"earth:r_fra","field":"pick","value":123456}]' | Set-Content $field -Encoding utf8NoBOM
    $why=& .\target\debug\game-cli.exe author export $packs $draft "$Folder/invalid" 2>&1
    if (!$LASTEXITCODE -or ($why -join ' ') -notmatch 'immutable key regions/earth:r_fra/pick' -or
        (Test-Path "$Folder/invalid")) {throw "pick guard: $why"}
    '[{"table":"regions","id":"earth:r_fra","field":"controller","value":"studio.transfer:local"}]' |
        Set-Content $field -Encoding utf8NoBOM
    $info=Invoke-AuthorCheck @('author','check',$packs,$draft) | ConvertFrom-Json -AsHashtable
    $test=Invoke-AuthorCheck @('author','test',$packs,$draft,'0',"$draft-test") | ConvertFrom-Json -AsHashtable
    $export=Invoke-AuthorCheck @('author','export',$packs,$draft,"$packs/studio.transfer") | ConvertFrom-Json -AsHashtable
    foreach($view in $info,$test,$export) {
        $delta=$view.map.changes.'earth:r_fra'
        if ($view.map.changes.Count -ne 1 -or $delta.base.controller -ne 'earth:fra' -or
            $delta.opening.controller -ne 'studio.transfer:local' -or
            $delta.opening.controller_source -ne 'studio.transfer/patch.json') {throw 'incorrect opening summary'}
    }
    $bundle="$draft-test/bundle"
    $map=Get-Content "$bundle/report.json" -Raw | ConvertFrom-Json -AsHashtable -Depth 100
    if ($map.history.'earth:r_fra'.controller -ne 'earth:fra' -or
        $map.opening.regions.'earth:r_fra'.controller -ne 'studio.transfer:local') {throw 'wrong opening report'}
    $reference=Invoke-AuthorCheck @('content-info',"$packs/world.base","$packs/studio.transfer")
    foreach ($prog in 'game-cli','game-client','game-server','game-peer') {
        if ((Invoke-AuthorCheck @('content-info',$bundle) $prog) -cne $reference) {throw "patched map differs for $prog"}
    }
    Write-Output 'fixed pick, political patch, opening report and offline four-program match passed'
    .\scripts\mod-author.ps1 -Packs $packs -Smoke "$Folder/window"
    Write-Output "author verification finished ($Folder)"
} finally {Pop-Location}
