. "$PSScriptRoot/menu-preview.ps1"
function Wait-Lobby {
    $end=[datetime]::UtcNow.AddSeconds(15)
    while($net.server.line -or $net.peer.line){
        if([datetime]::UtcNow -gt $end){throw 'lobby response timeout'}
        Start-Sleep -Milliseconds 20
        Update-Lobby
    }
}
function Click-Lobby($Button){
    Update-LobbyControls
    if(!$ui[$Button].IsEnabled){throw "$Button disabled / $($ui.Notice.Text) / $($ui.Roster.Text)"}
    Invoke-MenuButton $Button
    Wait-Lobby
    if($ui.Notice.Text -match '失败|中断|未确认|已退出'){throw "$Button / $($ui.Notice.Text)"}
}
function Refresh-Seat {
    Send-LobbyCommand poll
    Wait-Lobby
}
function Wait-LobbyRefresh {
    $frame=[Windows.Threading.DispatcherFrame]::new()
    $deadline=[Windows.Threading.DispatcherTimer]::new()
    $deadline.Interval=[timespan]::FromSeconds(2)
    $deadline.Add_Tick({$frame.Continue=$false})
    $heartbeat.Start()
    $deadline.Start()
    try{[Windows.Threading.Dispatcher]::PushFrame($frame)}
    finally{$deadline.Stop();$heartbeat.Stop()}
    Wait-Lobby
}
function Use-Guest([scriptblock]$Action){
    $net=$guest.net
    $ui=$guest.ui
    $window=$guest.window
    $heartbeat=$guest.timer
    & $Action
}
Save-MenuPreview home
$cases=if($CampaignTest){$CampaignTest}else{'world.base','ember.isles','official.channel','sample.joint','base'}
foreach($id in $cases){
    Invoke-MenuButton Multi
    $ui.Choices.SelectedItem=$ui.Choices.Items | Where-Object {$_.Tag.pack.id -ceq $id}
    Invoke-MenuButton Accept
    if($state.page -ne 'lobby'){throw $ui.Details.Text}
    $heartbeat.Stop()
    $originalEntry=$state.entry
    $path=$net.path
    $info=Invoke-GameJson $client @('campaign-info',$path)
    $guest=@{ui=@{};window=[Windows.Markup.XamlReader]::Parse((Get-Content "$PSScriptRoot/play.xaml" -Raw))}
    & {
        $window=$guest.window
        Set-MenuArt $window
        $ui=$guest.ui
        foreach($key in 'Scene','Sheet','Crest'){$ui[$key]=$window.FindName($key)}
        $ui.Crest.Source=Get-MenuBitmap 'round28/packs/art.core/crest.png'
        . "$PSScriptRoot/lobby.ps1"
        $guest.net=$net
        $guest.timer=$heartbeat
        Show-Lobby $path $info
        $heartbeat.Stop()
    }
    try {
        Click-Lobby CreateRoom
        if(!$net.match){throw "create / $($ui.Notice.Text) $($ui.Roster.Text)"}
        if($ui.RemoteMap.IsEnabled -ne [bool]$info.has_map){throw "remote map availability $id"}
        Save-MenuPreview "$id-room"
        $addr=$net.address
        $seat="$($net.dir)/seat-1.json"
        if(!$CampaignTest -and $id -eq 'ember.isles'){
            $null=Invoke-GameJson $cli @('mods','create',$packs,$store,'wrong','base')
            Use-Guest {
                $ui.Scene.Background=[Windows.Media.ImageBrush]::new((Get-MenuBitmap 'round28/packs/lobby_scene/lobby_scene.png'))
                $wrong=Get-ProfilePath wrong
                $state=@{entry=@{profile='wrong';lock=Invoke-GameJson $cli @('mods','show',$store,'wrong')};scene='lobby_scene'}
                Show-Lobby $wrong (Invoke-GameJson $client @('campaign-info',$wrong))
                $heartbeat.Stop()
                $ui.Address.Text=$addr
                $ui.SeatFile.Text=$seat
                Click-Lobby CheckRoom
                if($ui.Join.IsEnabled -or $ui.Roster.Text -notmatch '缺包' -or $ui.Roster.Text -notmatch '本地多出'){throw 'wrong profile accepted'}
                Save-MenuPreview mismatch
                $state.entry=$originalEntry
                Show-Lobby $path $info
                $heartbeat.Stop()
            }
        }
        Click-Lobby Join
        Use-Guest {
            $ui.Address.Text=$addr
            if($id -eq 'ember.isles'){
                $ui.SeatFile.Text=$seat.Replace('seat-1','seat-0')
                Click-Lobby CheckRoom
                Invoke-MenuButton Join
                Wait-Lobby
                if($net.view -or $ui.Notice.Text -notmatch 'already connected'){throw "duplicate seat / $($ui.Notice.Text)"}
            }
            $ui.SeatFile.Text=$seat
            Click-Lobby CheckRoom
            Click-Lobby Join
            if($net.view.country -cne $info.countries[1]){throw 'guest country'}
            Click-Lobby Ready
        }
        Wait-LobbyRefresh
        if(!$net.view.room.seats[1].ready){throw 'automatic refresh'}
        Click-Lobby Ready
        Save-MenuPreview "$id-ready"
        Click-Lobby Begin
        Click-Lobby Step
        if($net.view.room.tick -ne 1){throw 'first hour'}
        if($id -eq 'ember.isles'){
            if($ui.Roster.Text -notmatch '事件 #'){throw $ui.Roster.Text}
            Save-MenuPreview event
            $ui.Events.SelectedIndex=$Route
            if($ui.Events.SelectedItem.Tag.option -ne $Route){throw 'wrong event option'}
            Click-Lobby Decide
            if(!$net.view.'ticket/1'){throw 'missing choice'}
        }
        Use-Guest {
            Refresh-Seat
            if($ui.Step.IsEnabled -or $net.view.'ticket/1'){throw 'guest permissions'}
            $net.peer.proc.Kill()
            $net.peer.proc.WaitForExit()
            Update-Lobby
            if($net.view -or $ui.Roster.Text){throw 'stale seat'}
        }
        Start-Sleep -Milliseconds 160
        Refresh-Seat
        if($net.view.room.seats[1].online){throw 'lost connection not detected'}
        Save-MenuPreview "$id-offline"
        Use-Guest {Click-Lobby CheckRoom;Click-Lobby Join}
        Refresh-Seat
        if(!$net.view.room.seats[1].online){throw 'reconnect'}
        $old=$addr
        $net.server.proc.Kill()
        $net.server.proc.WaitForExit()
        Update-Lobby
        Use-Guest {if($net.peer){Invoke-MenuButton Leave}}
        Click-Lobby ResumeRoom
        $addr=$net.address
        if($addr.Split('#')[1] -ceq $old.Split('#')[1]){throw 'stale code'}
        Click-Lobby Join
        Use-Guest {$ui.Address.Text=$addr;Click-Lobby CheckRoom;Click-Lobby Join}
        Refresh-Seat
        if($net.view.room.tick -ne 1 -or !$net.view.room.started){throw 'restore'}
        if($id -eq 'ember.isles'){
            Click-Lobby Step
            if($net.view.'ticket/1'.receipt.decision -ne 'Applied' -or $net.view.room.tick -ne 2){throw 'restored choice'}
        }
        Save-MenuPreview "$id-restored"
        if($CampaignTest){
            foreach($tick in 3..720){
                Click-Lobby Step
                if($tick % 24 -eq 0){Use-Guest {Refresh-Seat}}
                if($net.view.room.tick -ne $tick){throw "step $tick"}
            }
            Use-Guest {Refresh-Seat}
            foreach($panel in $ui,$guest.ui){
                if($panel.Notice.Text -notmatch "本局已结束" -or $panel.Decide.IsEnabled -or $panel.Step.IsEnabled -or $panel.Clock.Text -notmatch '已终局' -or $panel.Flags.Children.Count -ne 2){throw 'terminal controls'}
                foreach($i in 0,1){
                    $flag=$panel.Flags.Children[$i]
                    $country=$info.countries[$i]
                    $actual=$flag.Children | ForEach-Object {$_.Fill.Color.ToString()}
                    $expected=$info.flags[$country] | ForEach-Object {'#FF{0:X6}' -f $_}
                    if($flag.ToolTip -cne $country -or ($actual -join ',') -cne ($expected -join ',')){throw "flag $country"}
                }
            }
            Save-MenuPreview terminal
            Use-Guest {Save-MenuPreview guest; Disconnect-Lobby}
        }
        Click-Lobby StopRoom
        if($CampaignTest){
            & "$root/target/debug/game-server.exe" export "$PWD/network.json" $net.dir $path
            if($LASTEXITCODE){throw 'export'}
        }
        Click-Lobby ExitLobby
        Write-Output "$id / double join, ready, start, dropped peer, reconnect, host crash and restore OK"
    }finally{
        Use-Guest {Disconnect-Lobby}
        Disconnect-Lobby
        $hostJob=$net.server
        Stop-LobbyHost
        if($hostJob -and $CampaignTest){$hostJob.err.Result | Set-Content server.err}
    }
}
Write-Output 'Lobby smoke passed'

