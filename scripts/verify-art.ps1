# Run after building the workspace and npm ci --prefix scripts/art.
param([string]$Folder=('output/art-'+[guid]::NewGuid().ToString('N').Substring(0,8)), [switch]$Brand, [switch]$Components, [switch]$Actions, [switch]$Systems, [switch]$Economy, [switch]$Development, [switch]$Military, [switch]$Terrain)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    $root=(New-Item -ItemType Directory -Path $Folder).FullName
    $pack='art/round27/art.core'
    function Invoke-ArtTool([string[]]$Parameters,[string]$Program='game-cli') {
        $result=& ".\target\debug\$Program.exe" @Parameters
        if ($LASTEXITCODE) {throw "$Program failed $Parameters"}
        $result
    }
    function Assert-ArtMatch($Left,$Right) {
        if ((Get-FileHash -LiteralPath $Left).Hash -cne (Get-FileHash -LiteralPath $Right).Hash) {
            throw "mismatch $Left and $Right"
        }
    }
    node scripts/art/export.mjs "$root/rebuilt" > "$root/export.log"
    if ($LASTEXITCODE) {throw 'art export failed'}
    $names=(Get-ChildItem -File $pack).Name
    if (Compare-Object $names (Get-ChildItem -File "$root/rebuilt").Name) {throw 'export inventory changed'}
    foreach ($file in $names) {Assert-ArtMatch "$pack/$file" "$root/rebuilt/$file"}
    if ($Terrain) {
        if ($Brand -or $Components -or $Actions -or $Systems -or $Economy -or $Development -or $Military) {throw 'Use -Terrain separately'}
        & "$PSScriptRoot/cargo.ps1" -CargoArguments @('build','--release','--locked','-p','game-cli')
        node scripts/art/export-terrain.mjs "$root/terrain"
        if ($LASTEXITCODE) {throw 'terrain export failed'}
        foreach ($file in Get-ChildItem "$root/terrain" -File -Recurse) {
            Assert-ArtMatch $file.FullName (Join-Path 'art/round35' ([IO.Path]::GetRelativePath("$root/terrain",$file.FullName)))
        }
        node scripts/art/check-terrain.mjs $root
        if ($LASTEXITCODE) {throw 'terrain checks failed'}
    }
    if ($Military) {
        $Development=$true
        node scripts/art/export-military.mjs "$root/military" "$root/military-scales"
        if ($LASTEXITCODE) {throw 'military export failed'}
        node scripts/art/check-military.mjs $root
        if ($LASTEXITCODE) {throw 'military checks failed'}
    }
    if ($Development) {
        $Economy=$true
        node scripts/art/export-development.mjs "$root/development" "$root/development-scales"
        if ($LASTEXITCODE) {throw 'development export failed'}
        node scripts/art/check-development.mjs $root
        if ($LASTEXITCODE) {throw 'development checks failed'}
    }
    if ($Economy) {
        $Systems=$true
        node scripts/art/export-economy.mjs "$root/economy" "$root/economy-scales"
        if ($LASTEXITCODE) {throw 'economy export failed'}
        node scripts/art/check-economy.mjs $root
        if ($LASTEXITCODE) {throw 'economy checks failed'}
    }
    if ($Systems) {
        $Actions=$true
        node scripts/art/export-systems.mjs "$root/systems" "$root/system-scales"
        if ($LASTEXITCODE) {throw 'system export failed'}
    }
    if ($Actions) {
        $Components=$true
        node scripts/art/export-actions.mjs "$root/actions" "$root/action-scales"
        if ($LASTEXITCODE) {throw 'action export failed'}
        node scripts/art/check-actions.mjs $root
        if ($LASTEXITCODE) {throw 'action checks failed'}
    }
    if ($Systems) {
        node scripts/art/check-systems.mjs $root
        if ($LASTEXITCODE) {throw 'system checks failed'}
    }
    if ($Components) {
        $Brand=$true
        node scripts/art/export-ui.mjs "$root/components" "$root/scales"
        if ($LASTEXITCODE) {throw 'component export failed'}
        node scripts/art/check-ui.mjs $root
        if ($LASTEXITCODE) {throw 'component checks failed'}
    }
    if ($Brand) {
        $mode=if ($Actions) {'--actions'} elseif ($Components) {'--ui'} else {'--brand'}
        & "$PSScriptRoot/cargo.ps1" -CargoArguments @('build','--release','--locked','-p','game-cli')
        $extra=if ($Military) {'--military'} elseif ($Development) {'--development'} elseif ($Economy) {'--economy'}
        node scripts/art/brand.mjs "$root/brand" "$root/fixtures" $mode $extra > "$root/brand.log"
        if ($LASTEXITCODE) {throw 'brand export failed'}
        if ($Systems) { $mode='--systems' }
        if ($Economy) { $mode='--economy' }
        if ($Development) { $mode=$extra }
        node scripts/art/check-brand.mjs $root $mode
        if ($LASTEXITCODE) {throw 'scene verification failed'}
    }
    function Test-ArtScenario($Name,$Entry,$EventKey,$OptionKey,$Locale) {
        $dir=(New-Item -ItemType Directory -Path "$root/$Name").FullName
        $plain=Invoke-ArtTool @('content-info',$Entry) | ConvertFrom-Json
        $selection=@($Entry,$pack,"art/round27/$Name")
        if ($Brand) {
            $scene=if ($Name -eq 'channel') {'loading_station'} else {'loading_port'}
            $selection=@($Entry,'art/round28/packs/art.core',"art/round28/packs/$scene","$root/fixtures/trial","$root/fixtures/$Name")
            if ($Components) { $selection+='art/round29/art.ui' }
            if ($Actions) { $selection+='art/round30/art.actions' }
            if ($Economy) { $selection+='art/round32/art.economy' }
            if ($Military) { $selection+=@('art/round34/art.military','art/round34/art.vehicles') }
            if ($Development) { $selection+='art/round33/art.development' }
            if ($Systems) { $selection+='art/round31/art.systems' }
        }
        if ($Terrain) {
            $selection=@($Entry,'art/round28/packs/art.core','art/round29/art.ui','art/round30/art.actions',
                'art/round31/art.systems','art/round32/art.economy','art/round33/art.development','art/round34/art.military',
                'art/round35/art.terrain','art/round35/art.events','art/round35/art.civic','art/round35/art.agenda',"art/round35/art.$Name")
        }
        $source=Invoke-ArtTool (@('content-info')+$selection)
        $source | Set-Content "$dir/summary.json"
        $summary=$source | ConvertFrom-Json
        if ($summary.lock -cne $plain.lock -or $summary.scenario -cne $plain.scenario -or
            $summary.appearance.Count -ne ($selection.Count-1) -or $summary.appearance[0].id -cne 'art.core') {throw 'lock changed'}
        Invoke-ArtTool @('author','preview','packs',$Entry,$EventKey,'1',"$dir/preview") > "$dir/preview.log"
        & "$PSScriptRoot/verify-room.ps1" -Folder "$dir/tcp" -LockedContent -Config "docs/examples/$Name-room.json" `
            -Packs @($Entry) -Presentation $selection -EventKey $EventKey -OptionKey $OptionKey
        $bundle="$dir/tcp/room-content"
        foreach ($program in 'game-cli','game-client','game-server','game-peer') {
            if ((Invoke-ArtTool @('content-info',$bundle) $program) -cne $source) {throw "$program offline mismatch"}
        }
        foreach ($tag in 'zh-CN','en-GB') {
            $info=Invoke-ArtTool @('ui-info',$tag,$bundle)
            if ($info -cne (Invoke-ArtTool (@('ui-info',$tag)+$selection))) {throw 'ui mismatch'}
            $info | Set-Content "$dir/$tag.json"
        }
        $preview=(Get-Content -Raw "$dir/preview/report.json" | ConvertFrom-Json -Depth 64).preview
        Assert-ArtMatch "$dir/preview/pending.json" "$dir/tcp/pending.json"
        foreach ($branch in $preview.branches) {
            $save="$dir/preview/$($branch.save)"
            if ($branch.option.key -ceq $OptionKey) {Assert-ArtMatch $save "$dir/tcp/room-restored.json"}
            $file="$dir/$($branch.save)"
            Invoke-ArtTool @('event-choose',"$dir/preview/pending.json",$preview.country,'1',$branch.option.key,"$file.chosen",$bundle) > "$file.choice.log"
            Invoke-ArtTool @('resume',"$file.chosen",'2',$file,$Entry) > "$file.log"
            Assert-ArtMatch $file $save
        }
        $client=(Resolve-Path 'target/debug/game-client.exe').Path
        Push-Location -LiteralPath $dir
        try {
            & $client --content-smoke "--content=$bundle" --smoke-day "--locale=$Locale" > client.log
            if ($LASTEXITCODE) {throw "client failed $Name"}
            Copy-Item -LiteralPath output/content-map.png -Destination client.png
        } finally {Pop-Location}
        Write-Output "$Name offline, four programs, GUI, both branches and TCP matched $($summary.lock)"
    }
    Test-ArtScenario channel packs/sample.northsea/channel.toml official.channel:stores official.channel:mill zh-CN
    Test-ArtScenario isles packs/ember.isles ember.isles:drought ember.isles:condense en-GB
    if ($Terrain) {node scripts/art/proof-terrain.mjs $root}
    elseif ($Brand) {node scripts/art/review.mjs $root $mode}
    else {node scripts/art/review.mjs $root}
    if ($LASTEXITCODE) {throw 'visual checks failed'}
    Write-Output "art verification finished ($root)"
} finally { Pop-Location }

