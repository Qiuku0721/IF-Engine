param([switch]$Capture)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    $files=@{
        'viewer.json'='DFE84F7E94070A9253A0CAEBEEFFB43BC594BD88B19CB97050D582B72B462ADB'
        'preview.png'='0E81624722798D3F879F3C4BCE93BBA37F49A0A379ED03978F6086DCDC4BBA17'
    }
    foreach ($name in $files.Keys) {
        $path="output/1936/$name"
        if (!(Test-Path $path) -or (Get-FileHash $path).Hash -ne $files[$name]) {
            throw "缺少本地 1936 年研究数据或版本不一致：$path。请查看 docs/world-1936.md。"
        }
    }
    Write-Host 'CShapes 2.0 · Schvitz et al. · CC BY-NC-SA 4.0 · 仅限非商业研究预览'
    .\scripts\cargo.ps1 -CargoArguments @('build','--locked','-p','game-client','--example','world1936')
    [string[]]$options=if($Capture){@('--capture')}else{@()}
    & .\target\debug\examples\world1936.exe @options
    if ($LASTEXITCODE){throw "1936 preview exited with code $LASTEXITCODE"}
} finally { Pop-Location }
