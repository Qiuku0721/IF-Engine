. "$PSScriptRoot/menu-preview.ps1"
Save-MenuPreview home
foreach($id in 'world.base','ember.isles','official.channel','sample.joint','base'){
    Invoke-MenuButton New
    $ui.Choices.SelectedItem=$ui.Choices.Items | Where-Object {$_.Tag.pack.id -ceq $id}
    if(!$ui.Accept.IsEnabled){throw "missing $id $($ui.Details.Text)"}
    Save-MenuPreview scenarios
    $encoding=[Console]::OutputEncoding
    try {
        if($id -eq 'world.base'){[Console]::OutputEncoding=[Text.Encoding]::GetEncoding(936)}
        Invoke-MenuAction
    } finally {[Console]::OutputEncoding=$encoding}
    if($state.page -ne 'countries'){throw $ui.Details.Text}
    if($id -eq 'world.base' -and ($ui.Choices.Items.Count -ne 242 -or
        $ui.Choices.Items[0].Content -notmatch '阿鲁巴.*earth:abw')){
        throw 'World country labels failed to decode under CP936'
    }
    $ui.Choices.SelectedIndex=1
    if(!$ui.Accept.IsEnabled){throw $ui.Details.Text}
    Save-MenuPreview "country-$id"
    $country=$ui.Choices.SelectedItem.Tag.country
    Invoke-MenuButton Accept
    if($state.page -ne 'home' -or !$ui.Continue.IsEnabled){throw $ui.Details.Text}
    Invoke-MenuButton Load
    if(!$ui.Accept.IsEnabled -or $ui.Choices.SelectedItem.Tag.country -cne $country){throw "resume $id $($ui.Details.Text)"}
    Save-MenuPreview saves
    Invoke-MenuButton Continue
    if($state.page -ne 'home' -or $state.failure){throw $ui.Details.Text}
    Write-Output "$id / $country / new and resume OK"
}
$baseEntry=$ui.Choices.SelectedItem.Tag
# Exercise a saved manager configuration, then compare a real alternate catalog.
$null=Invoke-GameJson $cli @('mods','create',$packs,$store,'harbour','sample.harvest')
$null=& $cli mods switch $store harbour
Show-Scenarios
if($ui.Choices.SelectedItem.Tag.profile -cne 'harbour'){throw 'active profile not selected'}
Invoke-MenuAction
if($state.page -ne 'countries' -or $state.entry.lock.order -cnotcontains 'sample.harvest'){throw $ui.Details.Text}
$originalPacks=$packs
$packs=(New-Item -ItemType Directory -Path 'alternate').FullName
try{
    Show-Saves
    if(!$ui.Accept.IsEnabled -or $ui.Details.Text -notmatch '缺包'){throw $ui.Details.Text}
    Save-MenuPreview missing
    Copy-Item -LiteralPath "$originalPacks/base" -Destination "$packs/base" -Recurse
    $manifest="$packs/base/manifest.toml"
    (Get-Content -Raw $manifest).Replace('0.1.0','9.0.0') | Set-Content $manifest
    Show-Saves
    if(!$ui.Accept.IsEnabled -or $ui.Details.Text -notmatch '版本不符.*9.0.0'){throw $ui.Details.Text}
    Save-MenuPreview version
}finally{$packs=$originalPacks}
Show-Saves
$metadata="$slots/$($baseEntry.slot)/entry.json"
$original=[IO.File]::ReadAllBytes($metadata)
try{
    $baseEntry.lock.packs[0].version='8.0.0'
    $baseEntry | ConvertTo-Json -Depth 80 | Set-Content -LiteralPath $metadata
    Show-Saves
    if($ui.Accept.IsEnabled -or $ui.Details.Text -notmatch '版本不符.*8.0.0.*0.1.0'){throw "wrong snapshot accepted $($ui.Details.Text)"}
    Save-MenuPreview conflict
    $baseEntry.profile='absent'
    $baseEntry | ConvertTo-Json -Depth 80 | Set-Content -LiteralPath $metadata
    Show-Saves
    if($ui.Accept.IsEnabled -or $ui.Details.Text -notmatch 'base@8.0.0'){throw "missing profile accepted $($ui.Details.Text)"}
}finally{[IO.File]::WriteAllBytes($metadata,$original)}
Show-Saves
$save="$slots/$($ui.Choices.SelectedItem.Tag.slot)/world.json"
$bytes=[IO.File]::ReadAllBytes($save)
try{
    Set-Content -LiteralPath $save 'bad'
    Show-Saves
    if($ui.Accept.IsEnabled){throw 'corrupt save accepted'}
    Save-MenuPreview damaged
}finally{[IO.File]::WriteAllBytes($save,$bytes)}
Show-Saves
if(!$ui.Accept.IsEnabled){throw 'repaired save unavailable'}
Write-Output 'Active profile, missing source, version change, snapshot conflicts, damage and recovery OK'
Write-Output 'Menu smoke passed'
