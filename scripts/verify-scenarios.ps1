# Use the same empty installation twice. Archive the first run outside the
# installation, including all profiles, compiled content, saves and room data.
param([string]$Folder=('output/scenarios-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
$bin=Join-Path $repo 'target/debug'
function Invoke-ScenarioTool([string[]]$Parameters,[string]$Program='game-cli') {
    $result=& "$bin/$Program.exe" @Parameters
    if ($LASTEXITCODE) {throw "$Program failed $Parameters"}
    $result
}
function Assert-SameSave([string]$Left,[string]$Right) {
    if ((Get-FileHash -LiteralPath $Left).Hash -ne (Get-FileHash -LiteralPath $Right).Hash) {
        throw "different saves $Left and $Right"
    }
}
function Test-ScenarioInstall($Name,$Id,$Source,$Manifest,$EventKey,$OptionKey,$Stock) {
    $live=(New-Item -ItemType Directory -Path "$root/live").FullName
    Push-Location -LiteralPath $live
    try {
        $null=New-Item -ItemType Directory -Path packs
        # Even during export the catalog is empty. Only the explicitly named
        # working copy is accessible to the dependency solver.
        $export=Invoke-ScenarioTool @('author','export','packs',"$repo/packs/$Source","packs/$Id") | ConvertFrom-Json
        Copy-Item -LiteralPath "$repo/docs/examples/$Name-room.json" -Destination 'room.json'
        $entry="packs/$Id/$Manifest"
        $catalog=Invoke-ScenarioTool @('mods','list','packs') | ConvertFrom-Json
        if ($catalog.errors.Count -or $catalog.packs.Count -ne 1 -or $catalog.packs[0].id -cne $Id -or
            $catalog.packs[0].depends.Count) {throw "unexpected dependencies in $Name"}
        Invoke-ScenarioTool @('author','check','packs',$entry) > check.json
        $info=Get-Content -Raw check.json | ConvertFrom-Json
        Invoke-ScenarioTool @('mods','create','packs','profiles',$Name,$Id) > profile.json
        $summary=Invoke-ScenarioTool @('mods','switch','profiles',$Name)
        $summary | Set-Content summary.json
        $data=$summary | ConvertFrom-Json
        if ($data.packs.Count -ne 1 -or $data.packs[0].id -cne $Id -or $data.appearance.Count -or
            $info.lock -cne $data.lock -or $export.lock -cne $data.lock -or $info.scenario -cne $data.scenario) {
            throw "profile or export mismatch $Name"
        }
        Invoke-ScenarioTool @('author','test','packs',$entry,'1','test') > test.log
        Invoke-ScenarioTool @('author','preview','packs',$entry,$EventKey,'1','preview') > preview.log
        $preview=(Get-Content -Raw preview/report.json | ConvertFrom-Json -Depth 60).preview
        $choice=@($preview.branches | Where-Object {$_.option.key -ceq $OptionKey})
        if ($preview.branches.Count -ne 2 -or $choice.Count -ne 1 -or
            $choice[0].result.industry.stock -ne $Stock -or $choice[0].result.tick -ne 48) {
            throw "unexpected outcome $Name"
        }
        foreach ($program in 'game-cli','game-client','game-server','game-peer') {
            foreach ($inputPath in $entry,'test/bundle','preview/bundle','profiles') {
                if ((Invoke-ScenarioTool @('content-info',$inputPath) $program) -cne $summary) {
                    throw "$program disagrees for $inputPath"
                }
            }
        }
        Invoke-ScenarioTool @('resume','test/test.json','1','restored.json','profiles') > restored.log
        Invoke-ScenarioTool @('hourly','2','direct.json',$entry) > direct.log
        Assert-SameSave 'restored.json' 'direct.json'
        & "$PSScriptRoot/verify-room.ps1" -Workspace $live -Folder tcp -LockedContent -Config room.json `
            -Packs @($entry) -EventKey $EventKey -OptionKey $OptionKey
        Assert-SameSave 'preview/pending.json' 'tcp/pending.json'
        Assert-SameSave "preview/$($choice[0].save)" 'tcp/room-restored.json'
        Invoke-ScenarioTool @('resume','tcp/room-restored.json','1','day3.json','profiles') > day3.log
        Invoke-ScenarioTool @('resume','tcp/choice.json','3','choice-day3.json','test/bundle') > choice-day3.log
        Assert-SameSave 'day3.json' 'choice-day3.json'
        Invoke-ScenarioTool @('--content-smoke','--content=profiles','--smoke-day') 'game-client' > client.log
        if (!(Test-Path -LiteralPath 'output/content-map.png')) {throw "no map rendered for $Name"}
        Write-Output "--content-smoke $Name passed"
        Write-Output "scenario $Id four binaries and saves match scenario=$($data.scenario) lock=$($data.lock) world=$($choice[0].world)"
    } finally {Pop-Location}
    if ((Resolve-Path -LiteralPath $live).Path -ne (Join-Path $root 'live') -or $Name -notin 'channel','isles') {
        throw 'unexpected staging directory'
    }
    Rename-Item -LiteralPath $live -NewName $Name
}
Push-Location -LiteralPath $repo
try {
    $root=(New-Item -ItemType Directory -Path $Folder).FullName
    Test-ScenarioInstall channel official.channel sample.northsea/channel.toml channel.toml official.channel:stores official.channel:mill 88
    Test-ScenarioInstall isles ember.isles ember.isles manifest.toml ember.isles:drought ember.isles:condense 34
    # A missing original must never be silently replaced by the new scenario.
    & "$bin/game-cli.exe" resume "$root/channel/test/test.json" 1 "$root/wrong.json" "$root/isles/profiles" *> "$root/wrong-save.log"
    if (!$LASTEXITCODE -or !(Select-String 'official.channel' "$root/wrong-save.log")) {throw 'wrong save accepted'}
    & "$bin/game-server.exe" export "$root/wrong.json" "$root/channel/tcp/network" "$root/isles/profiles" *> "$root/wrong-room.log"
    if (!$LASTEXITCODE -or !(Select-String 'official.channel' "$root/wrong-room.log") -or (Test-Path "$root/wrong.json")) {
        throw 'wrong room accepted'
    }
    Write-Output "isolated scenarios verified ($Folder)"
} finally {Pop-Location}
