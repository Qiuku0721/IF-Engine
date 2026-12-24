# Compare deterministic artifacts with the round 18 engine prototype.
param(
    [Parameter(Mandatory)][string]$Folder,
    [ValidateSet('regression', 'soak')][string]$Suite = 'regression'
)
$ErrorActionPreference = 'Stop'
$manifest = Join-Path $PSScriptRoot "baseline/$Suite.sha256"
$seen = [Collections.Generic.HashSet[string]]::new()
foreach ($line in Get-Content -LiteralPath $manifest) {
    if ($line -cnotmatch '^([0-9A-F]{64})  ([a-zA-Z0-9-]+(?:/[a-z]+)?(?:\.lock)?\.(?:json|days))$') {
        throw "Invalid entry in $manifest : $line"
    }
    $expected, $file = $Matches[1], $Matches[2]
    if (!$seen.Add($file)) { throw "Duplicate baseline entry: $file" }
    $path = Join-Path $Folder $file
    $actual = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash
    if ($actual -ne $expected) {
        throw "Round 18 $Suite divergence in $path : expected $expected, got $actual"
    }
}
$count = @{ regression = 26; soak = 14 }[$Suite]
if ($seen.Count -ne $count) { throw "Expected $count entries in $manifest, got $($seen.Count)" }
Write-Output "Round 18 $Suite baseline matched ($($seen.Count) files)"
