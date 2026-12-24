. "$PSScriptRoot/menu-preview.ps1"
Invoke-MenuButton New
$ui.Choices.SelectedItem=$ui.Choices.Items | Where-Object {$_.Tag.pack.id -ceq $CampaignTest}
Invoke-MenuButton Accept
if($state.page -ne 'countries'){throw $ui.Details.Text}
if($CampaignTest -eq 'official.channel'){
    $ui.Choices.SelectedItem=$ui.Choices.Items | Where-Object {$_.Tag.country -ceq 'ns:fra'}
    if(!$ui.Accept.IsEnabled){throw 'missing French seat'}
}
Save-MenuPreview countries
$country=$ui.Choices.SelectedItem.Tag.country
Invoke-MenuButton Accept
if($state.failure -or !$ui.Continue.IsEnabled){throw $ui.Details.Text}
Invoke-MenuButton Load
$entry=$ui.Choices.SelectedItem.Tag
if(!$ui.Accept.IsEnabled -or $entry.country -cne $country){throw $ui.Details.Text}
$path=Get-ProfilePath $entry.profile
$info=Invoke-GameJson $client @('campaign-info',$path)
$dir="$slots/$($entry.slot)"
Copy-Item "$dir/client.err" first.log
Copy-Item "$($entry.profile).png" first.png
foreach($phase in 'first','final'){
    if($phase -eq 'final'){
        Invoke-MenuButton Accept
        if($state.failure){throw $state.failure}
    }
    $check=Invoke-GameJson $client @('campaign-check',$path,$country,$entry.slot)
    $tick=if($CampaignTest -eq 'base'){0}elseif($phase -eq 'first'){2}else{24*$info.days}
    if($check.tick -ne $tick -or ($check.flag -join ',') -cne ($info.flags[$country] -join ',')){throw "campaign $phase"}
    Write-Output "$CampaignTest $country option=$Route tick=$tick flag=$($check.flag)"
    Copy-Item "$dir/world.json" "$phase.json"
}
