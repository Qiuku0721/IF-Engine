# Build the local, source-free author kit using the existing locked CLI.
param([string]$Folder=('output/author-kit-'+[guid]::NewGuid().ToString('N')))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    .\scripts\cargo.ps1 -CargoArguments @('build','-p','game-cli','--release','--locked')
    $root=(New-Item -ItemType Directory -Path $Folder).FullName
    $cli='.\target\release\game-cli.exe'
    Copy-Item -LiteralPath $cli -Destination $root
    foreach ($folderName in 'scripts','docs','packs') {
        $null=New-Item -ItemType Directory -Path "$root/$folderName"
    }
    foreach ($file in 'mod-author.ps1','mod-author.cmd','mod-author.xaml') {
        Copy-Item -LiteralPath "scripts/$file" -Destination "$root/scripts"
    }
    Copy-Item -LiteralPath 'docs/author-guide.md' -Destination "$root/docs"
    # The preset and both templates now use the same embedded geography.
    $null=New-Item -ItemType Directory -Path "$root/packs/world.base"
    Copy-Item -LiteralPath 'packs/world.base/manifest.toml','packs/world.base/opening.json' -Destination "$root/packs/world.base"
    '@call "%~dp0scripts\mod-author.cmd" %*' | Set-Content -LiteralPath "$root/Start.cmd" -Encoding ascii
    'Windows x64 · PowerShell 7。双击 Start.cmd 打开事件工坊。教程见 docs/author-guide.md。此包供本地验证，项目许可待定。' |
        Set-Content -LiteralPath "$root/README.txt" -Encoding utf8BOM
    [IO.Compression.ZipFile]::CreateFromDirectory($root,"$root.zip")
    # Verify the exact ZIP users receive, with no access to the source tree via relative paths.
    & "$PSScriptRoot/verify-author-kit.ps1" -Zip "$root.zip"
    Write-Output "author kit $root.zip"
} finally {Pop-Location}
