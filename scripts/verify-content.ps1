# Check all four binaries against the same source, reversed inputs and a standalone distribution.
param([string]$Folder=('output/content-'+[guid]::NewGuid().ToString('N').Substring(0,8)), [string]$Legacy)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    New-Item -ItemType Directory -Path $Folder | Out-Null
    $cli='.\target\debug\game-cli.exe'
    function Invoke-ContentCommand([string]$Program, [string[]]$Parameters) {
        $value = & $Program @Parameters
        if ($LASTEXITCODE) {throw "$Program failed $Parameters"}
        return $value
    }
    $north='packs/sample.northsea'
    $joint='packs/sample.joint'
    $dip='packs/sample.diplomacy'
    $cases=[ordered]@{
        world=@('packs/world.base')
        alternate=@('packs/world.alternate')
        regular=@('packs/base','packs/sample.harvest','packs/sample.cabinet')
        early=@($north)
        late=@("$north/late.toml")
        contrast=@("$north/late.toml","$north/contrast.toml")
        army=@($north,"$north/army.toml")
        battle=@($north,"$north/battle.toml")
        technology=@($north,"$north/battle.toml","$north/technology.toml")
        joint=@($joint)
        diplomacy=@($joint,$dip)
        integrated=@($joint,$dip,"$joint/population.toml")
        foundry=@($joint,$dip,"$joint/population.toml",'packs/sample.foundry','packs/sample.balance')
    }
    $cases.relief=$cases.foundry+@('packs/sample.relief')
    $cases.deskUi=$cases.regular+@('packs/sample.bulletin')
    $cases.bulletin=$cases.relief+@('packs/sample.bulletin')
    $cases.dusk=$cases.bulletin+@('packs/sample.dusk')
    # Request only the top-level packages. The catalog must recover the same
    # dependencies, alternate TOML files, load order and exact hashes.
    $store="$Folder/profiles"
    $early='sample.northsea#manifest.toml'
    $late='sample.northsea#late.toml'
    $choices=@{
        world=@('world.base')
        alternate=@('world.alternate')
        regular=@('sample.cabinet','sample.harvest')
        early=@($early)
        late=@($late)
        contrast=@($late,'sample.contrast')
        army=@($early,'sample.army')
        battle=@($early,'sample.battle')
        technology=@($early,'sample.technology')
        joint=@('sample.joint')
        diplomacy=@('sample.diplomacy')
        integrated=@('sample.service','sample.diplomacy')
        foundry=@('sample.balance')
        relief=@('sample.relief')
        deskUi=@('sample.cabinet','sample.harvest','sample.bulletin')
        bulletin=@('sample.relief','sample.bulletin')
        dusk=@('sample.relief','sample.dusk')
    }
    $report=@{}
    foreach ($case in $cases.Keys) {
        $paths=$cases[$case]
        $bundle="$Folder/$case"
        $expected=Invoke-ContentCommand $cli (@('compile',$bundle)+$paths)
        $name=$case.ToLowerInvariant()
        Invoke-ContentCommand $cli (@('mods','create','packs',$store,$name)+$choices[$case]) > "$bundle.profile.json"
        $selected=Invoke-ContentCommand $cli @('mods','switch',$store,$name)
        if ($selected -cne $expected) {throw "managed selection differs for $case"}
        $expected | Set-Content -LiteralPath "$bundle.summary.json" -Encoding utf8
        $report[$case]=$expected | ConvertFrom-Json -AsHashtable
        $info=$report[$case]
        if (!$info.packs.Count -or !$info.scenario -or !$info.lock) {throw "missing lock or digest $case"}
        [array]$reverse=$paths.Clone()
        [array]::Reverse($reverse)
        foreach ($program in 'game-cli','game-client','game-server','game-peer') {
            $binary=".\target\debug\$program.exe"
            foreach ($variant in @($paths,$reverse,@($bundle),@($store),@("$store/set-$name"))) {
                $actual=Invoke-ContentCommand $binary (@('content-info')+$variant)
                if ($expected -cne $actual) {throw "$program disagrees for $case $variant"}
            }
        }
        if ($Legacy -and $case -notin 'world','alternate','regular','foundry','relief','deskUi','bulletin','dusk') {
            $old=Invoke-ContentCommand $cli @('content-info',"$Legacy/$case/logic.json") | ConvertFrom-Json -AsHashtable
            if ($old.packs.Count -or $old.scenario -cne $info.scenario) {throw "legacy map mismatch $case"}
        }
        Write-Output "content $case $($info.packs.id -join ',') scenario=$($info.scenario) lock=$($info.lock)"
    }
    if ($report.regular.scenario -cne '7f9a93416bb983f6522d78ab3865171f3a6b876eb9ddd110b3487d4007e12d77' -or
        $report.early.scenario -eq $report.late.scenario -or $report.late.lock -ne $report.contrast.lock -or
        $report.late.map.appearance -eq $report.contrast.map.appearance) { throw 'opening or appearance mismatch' }
    Invoke-ContentCommand $cli @('map-compare',"$Folder/late","$Folder/contrast")
    foreach ($case in 'world','regular','contrast','integrated','foundry','relief') {
        $first=if ($case -eq 'contrast') {'late'} else {$case}
        Invoke-ContentCommand $cli @('lock',"$Folder/$case.lock","$Folder/$first")
        Invoke-ContentCommand $cli (@('verify-lock',"$Folder/$case.lock")+$cases[$case])
        Invoke-ContentCommand $cli @('hourly','1',"$Folder/$case.day1","$Folder/$first") > "$Folder/$case.day1.log"
        Invoke-ContentCommand $cli (@('resume',"$Folder/$case.day1",'1',"$Folder/$case.resumed")+$cases[$case]) > "$Folder/$case.resumed.log"
        Invoke-ContentCommand $cli @('hourly','2',"$Folder/$case.direct","$Folder/$case") > "$Folder/$case.direct.log"
        if ((Get-FileHash "$Folder/$case.resumed").Hash -ne (Get-FileHash "$Folder/$case.direct").Hash) {
            throw "locked replay differs for $case"
        }
        Write-Output "locked $case saves match"
    }
    if ($Legacy) {
        & $cli map-run "$Legacy/late/logic.json" 0 "$Folder/rejected.json" "$Folder/contrast.day1" 2> "$Folder/locked-to-legacy.log"
        if (!$LASTEXITCODE -or !(Select-String 'missing pack' "$Folder/locked-to-legacy.log")) {throw 'lost lock on legacy map'}
        & $cli map-run "$Folder/late" 0 "$Folder/rejected.json" "$Legacy/map2.json" 2> "$Folder/legacy-to-locked.log"
        if (!$LASTEXITCODE -or !(Select-String 'unexpected pack' "$Folder/legacy-to-locked.log")) {throw 'injected lock into legacy save'}
    }
    .\scripts\verify-room.ps1 -Folder "$Folder/tcp" -LockedContent
    .\scripts\verify-room.ps1 -Folder "$Folder/foundry-tcp" -LockedContent -Packs $cases.foundry
    .\scripts\verify-room.ps1 -Folder "$Folder/relief-tcp" -LockedContent -Relief -Packs $cases.relief
    foreach ($case in 'deskUi','bulletin','dusk') {
        $base=if($case -eq 'deskUi'){'regular'}else{'relief'}
        if ($report[$base].lock -cne $report[$case].lock -or
            $report[$base].scenario -cne $report[$case].scenario) {throw "presentation changed $case logic"}
        Invoke-ContentCommand $cli @('verify-lock',"$Folder/$base.lock","$Folder/$case")
        Invoke-ContentCommand $cli (@('resume',"$Folder/$base.day1",'1',"$Folder/$case.day2")+$cases[$case]) > "$Folder/$case.day2.log"
        if ((Get-FileHash "$Folder/$case.day2").Hash -ne (Get-FileHash "$Folder/$base.direct").Hash) {throw "UI changed $case replay"}
        if ($base -eq 'relief') { Invoke-ContentCommand $cli @('map-compare',"$Folder/$base","$Folder/$case") }
        foreach ($locale in 'en-GB','zh-CN') {
            $preview=Invoke-ContentCommand $cli @('ui-info',$locale,"$Folder/$case")
            $preview | Set-Content "$Folder/$case.$locale.json" -Encoding utf8
            if ($preview -cne (Invoke-ContentCommand $cli (@('ui-info',$locale)+$cases[$case]))) {throw "resource roundtrip $case"}
            $ui=$preview | ConvertFrom-Json -AsHashtable
            $panel=$ui.panels.'sample.bulletin:daily'
            if (!$ui.images[$panel.image] -or !$ui.icons[$panel.icon] -or !$ui.texts[$panel.title]) {throw "incomplete $case"}
            if ($case -eq 'dusk') {
                $title=if($locale -eq 'en-GB'){'Emergency grain budget'}else{'西港粮食应急预算'}
                if ($ui.texts.'sample.relief:policy' -cne $title -or $ui.sources.'icons/sample.bulletin:seal' -ne 'sample.dusk/seal.png') {throw "translation or replacement $case"}
            }
        }
    }
    .\scripts\verify-room.ps1 -Folder "$Folder/dusk-tcp" -LockedContent -Relief -Packs $cases.relief -Presentation $cases.dusk
    if ((Get-FileHash "$Folder/dusk-tcp/room-restored.json").Hash -ne (Get-FileHash "$Folder/relief-tcp/room-restored.json").Hash) {throw 'appearance changed room replay'}
    .\scripts\verify-room.ps1 -Folder "$Folder/profile-tcp" -LockedContent -Relief -Packs @("$store/set-relief") -Presentation @("$store/set-dusk")
    if ((Get-FileHash "$Folder/profile-tcp/room-restored.json").Hash -ne (Get-FileHash "$Folder/relief-tcp/room-restored.json").Hash) {throw 'profile changed room replay'}
    .\scripts\verify-mods.ps1 -Folder "$Folder/manager"
    foreach ($choice in 'boost','save') {
        $branch="$Folder/relief.$choice"
        Invoke-ContentCommand $cli (@('event-choose',"$Folder/relief.day1",'demo:a','1',"sample.relief:$choice",$branch)+$cases.relief) > "$branch.log"
        Invoke-ContentCommand $cli @('resume',$branch,'2',"$branch.day3","$Folder/relief") > "$branch.day3.log"
        $state=(Get-Content -Raw "$branch.day3" | ConvertFrom-Json -AsHashtable -Depth 100).state
        $expected=if ($choice -eq 'boost') {10} else {6}
        if ($state.accounts.sites[3].last.flows.'demo:food'.produced -ne $expected -or
            $state.rules.region_state.'sample.relief:reviews'.'demo:west' -ne 1 -or
            $state.rules.modifiers.Count -ne 0 -or $state.rules.records.Count -ne 3) {throw "wrong outcome $choice"}
        Invoke-ContentCommand $cli @('event-choose',"$Folder/relief.day1",'demo:a','1',"sample.relief:$choice","$branch.ui","$Folder/bulletin") > "$branch.ui.log"
        Invoke-ContentCommand $cli @('resume',"$branch.ui",'2',"$branch.dusk","$Folder/dusk") > "$branch.dusk.log"
        if ((Get-FileHash "$branch.day3").Hash -ne (Get-FileHash "$branch.dusk").Hash) {throw "appearance changed $choice"}
        Write-Output "relief $choice produced $expected, reviewed once, UI saves match"
    }
    Write-Output "content verification finished ($Folder)"
} finally { Pop-Location }
