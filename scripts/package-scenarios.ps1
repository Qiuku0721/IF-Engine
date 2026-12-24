# Produce independent local Windows kits. No compiled cache, room, or credentials.
param([string]$Folder=('output/kits-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    .\scripts\cargo.ps1 -CargoArguments @('build','--release','--locked','-p','game-cli','-p','game-server')
    $root=(New-Item -ItemType Directory -Path $Folder).FullName
    foreach ($name in 'channel','isles') {
        $id,$source,$manifest,$option=if ($name -eq 'channel') {
            'official.channel','sample.northsea/channel.toml','channel.toml','official.channel:mill'
        } else {
            'ember.isles','ember.isles','manifest.toml','ember.isles:condense'
        }
        $kit=(New-Item -ItemType Directory -Path "$root/$id").FullName
        $null=New-Item -ItemType Directory -Path "$kit/packs"
        foreach ($exe in 'game-cli','game-server','game-peer') {
            Copy-Item -LiteralPath "target/release/$exe.exe" -Destination $kit
        }
        & "$kit/game-cli.exe" author export "$kit/packs" "packs/$source" "$kit/packs/$id"
        if ($LASTEXITCODE) {throw "cannot export $id"}
        Copy-Item -LiteralPath "docs/examples/$name-room.json" -Destination "$kit/room.json"
        Copy-Item -LiteralPath 'scripts/verify-room.ps1' -Destination $kit
        Copy-Item -LiteralPath 'scripts/play-scenario.ps1' -Destination $kit
        Copy-Item -LiteralPath 'docs/mod-round26.md' -Destination $kit
        @{project="packs/$id/$manifest";option=$option} | ConvertTo-Json | Set-Content "$kit/selection.json"
        'Windows x64 · PowerShell 7。解压后运行 .\play-scenario.ps1，对照单机与本机双席房间。详见 mod-round26.md。仅供本地测试，许可待定。' |
            Set-Content "$kit/README.txt" -Encoding utf8BOM
        [IO.Compression.ZipFile]::CreateFromDirectory($kit,"$kit.zip")
        Write-Output "scenario kit $kit.zip"
    }
} finally {Pop-Location}
