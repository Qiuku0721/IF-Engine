# Run in PowerShell 7. Each invocation owns a fresh installation and separate room credentials.
param([string]$Folder="output/round43-$([guid]::NewGuid().ToString('N'))")
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
$install=(New-Item -ItemType Directory -Path $Folder).FullName
$bin="$install/target/debug"
$null=New-Item -ItemType Directory -Path $bin,"$install/packs","$install/scripts"
Copy-Item "$repo/target/debug/game-*.exe" $bin
Copy-Item "$repo/art" $install -Recurse
foreach($name in 'play.ps1','play.xaml','menu-preview.ps1','lobby.ps1','test-lobby.ps1','test-campaign.ps1'){
    Copy-Item "$repo/scripts/$name" "$install/scripts"
}
function Install-Scenario($Source,$Id){
    & "$bin/game-cli.exe" author export "$install/packs" "$repo/packs/$Source" "$install/packs/$Id"
    if($LASTEXITCODE){throw "export $Id"}
}
function Test-Route($Id,$Index,$Expected){
    $out="$install/$Id-$Index"
    & "$install/scripts/play.ps1" -Smoke $out -CampaignTest $Id -Route $Index
    $digest=(Get-FileHash "$out/final.json").Hash
    Write-Output "$Id $Index SHA256 $digest"
    if($digest -ne $Expected){throw "terminal baseline mismatch $Id $Index"}
    if($Id -eq 'ember.isles'){
        & "$install/scripts/play.ps1" -Smoke "$out/tcp" -CampaignTest $Id -Route $Index -LobbyTest
        if((Get-FileHash "$out/tcp/network.json").Hash -ne $digest){throw 'network mismatch'}
        Write-Output "matched multiplayer $digest"
    }
}
Install-Scenario ember.isles ember.isles
if(@(Get-ChildItem "$install/packs").Count -ne 1){throw 'unexpected packs'}
# Reference saves from round 26, with independent CLI event selection and resume.
Test-Route ember.isles 0 6E3751F46BDE12FE7B944DD6A76C1447B2A94914FEEC1E20E507644D02D061DB
Test-Route ember.isles 1 F363D4EE9B23DA07EA0A7645A30D5F14135053EE84E1792F354644E393177653
Install-Scenario sample.northsea/channel.toml official.channel
Test-Route official.channel 0 AB12F7658F2CD74334A0658CAA64679FB17ECF2B74BE4B95BE0CD6DD52F87BA9
Test-Route official.channel 1 5C18B6E4F297D3BEB3BA2EA922E13B6C807CF99175BDD237B33184E67F973311
Copy-Item "$repo/packs/base" "$install/packs" -Recurse
& "$install/scripts/play.ps1" -Smoke "$install/base" -CampaignTest base
Write-Output "campaign acceptance passed $install"
