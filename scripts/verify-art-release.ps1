# Run from a built workspace after npm ci --prefix scripts/art.
param([string]$Folder=('output/release-'+[guid]::NewGuid().ToString('N').Substring(0,8)))
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    $root=(New-Item -ItemType Directory -Path $Folder).FullName
    & "$PSScriptRoot/verify-art.ps1" -Terrain -Folder "$root/map" *> "$root/map.log"
    & "$PSScriptRoot/verify-art.ps1" -Military -Folder "$root/base" *> "$root/base.log"
    node scripts/art/check-release.mjs "$root/final"
    if ($LASTEXITCODE) {throw 'Inventory or capacity check failed'}
    node scripts/art/proof-release.mjs "$root/final"
    if ($LASTEXITCODE) {throw 'Screen composition failed'}
    node scripts/art/review-release.mjs "$root/final"
    if ($LASTEXITCODE) {throw 'Frozen proofs differ'}
    Write-Output "Release checks passed. Review $root/final/index.html"
} finally { Pop-Location }
