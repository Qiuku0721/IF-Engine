# One local host and one seat per menu. Only process I/O runs off the WPF thread.
foreach($key in 'MainPanel Lobby Profile Bind Nations CreateRoom Archives ResumeRoom StopRoom Folder Address SeatFile Browse CheckRoom RemoteMap Join Leave Ready Begin Clock Flags Roster Events Decide Step Notice ExitLobby'.Split(' ')){
    $ui[$key]=$window.FindName($key)
}
$rooms="$PWD/output/rooms"
$net=@{}
$heartbeat=[Windows.Threading.DispatcherTimer]::new()
$heartbeat.Interval=[timespan]::FromMilliseconds(150)

function Start-LobbyProcess($Name,[string[]]$Parameters){
    $start=[Diagnostics.ProcessStartInfo]::new("$root/target/debug/$Name.exe")
    $start.WorkingDirectory=$PWD.Path
    $start.UseShellExecute=$false
    $start.CreateNoWindow=$true
    $start.RedirectStandardOutput=$start.RedirectStandardError=$start.RedirectStandardInput=$true
    $start.StandardErrorEncoding=$start.StandardOutputEncoding=[Text.Encoding]::UTF8
    foreach($arg in $Parameters){$start.ArgumentList.Add($arg)}
    $proc=[Diagnostics.Process]::Start($start)
    @{proc=$proc;err=$proc.StandardError.ReadToEndAsync();line=$proc.StandardOutput.ReadLineAsync();since=[datetime]::UtcNow}
}
function Close-LobbyProcess($Job){
    if(!$Job){return}
    try {
        if(!$Job.proc.HasExited){$Job.proc.Kill();$Job.proc.WaitForExit()}
    }finally{$Job.proc.Dispose()}
}
function Read-LobbyLine($Job){
    if(!$Job.line.IsCompleted){
        if(([datetime]::UtcNow-$Job.since).TotalSeconds -gt 30){throw '连接超时，请核对地址和房间码。'}
        return
    }
    $line=$Job.line.GetAwaiter().GetResult()
    if(!$line){
        if($Job.err.IsCompleted -and $Job.err.Result){throw $Job.err.Result.Trim()}
        throw '连接已关闭，请核对房间码并重连。'
    }
    $Job.line=$null
    $line
}
function Clear-LobbyView {
    $net.view=$net.match=$net.eventList=$null
    $ui.Clock.Text='等待核对房间配置'
    $ui.Flags.Children.Clear()
    $ui.Roster.Clear()
    $ui.Events.Items.Clear()
}
function Disconnect-Lobby {
    Close-LobbyProcess $net.peer
    $net.peer=$null
    Clear-LobbyView
}
function Stop-LobbyHost {
    if(!$net.server){return}
    if($ui.Address.Text -ceq $net.address){Disconnect-Lobby}
    Close-LobbyProcess $net.server
    $net.server=$null
    $ui.Notice.Text='主机已停止。恢复后请使用新房间码和原席位文件。'
}
function Update-LobbyControls {
    $idle=!$net.peer -and !$net.server.line -and !$net.map
    $active=$net.view -and !$net.peer.line
    $r=$net.view.room
    $me=$r.seats | Where-Object country -CEQ $net.view.country
    $ui.CreateRoom.IsEnabled=$idle -and !$net.server
    $ui.ResumeRoom.IsEnabled=$ui.CreateRoom.IsEnabled -and $ui.Archives.SelectedIndex -ge 0
    $ui.StopRoom.IsEnabled=[bool]$net.server -and !$net.map
    $ui.ExitLobby.IsEnabled=!$net.server -and !$net.map
    $ui.Bind.IsReadOnly=!$ui.CreateRoom.IsEnabled
    $ui.Nations.IsEnabled=$ui.Archives.IsEnabled=$ui.CreateRoom.IsEnabled
    $ui.Address.IsReadOnly=!$idle -or [bool]$net.server
    $ui.CheckRoom.IsEnabled=$ui.SeatFile.IsEnabled=$ui.Browse.IsEnabled=$idle
    $ui.Leave.IsEnabled=[bool]$net.peer
    $ui.RemoteMap.IsEnabled=$idle -and $net.match -and $net.hasMap -and $ui.SeatFile.Text.Trim().Length -gt 0
    $ui.Join.IsEnabled=$idle -and $net.match -and $ui.SeatFile.Text.Trim().Length -gt 0
    $ui.Ready.Content=if($me.ready){'取消准备'}else{'准备'}
    $ui.Ready.IsEnabled=$active -and !$r.started
    $ui.Begin.IsEnabled=$ui.Ready.IsEnabled -and $me.host -and !($r.seats | Where-Object {!$_.ready})
    $ui.Step.IsEnabled=$active -and $r.tick -lt $net.end -and $r.started -and !$r.speed -and ($me.host -or $r.settings.shared_clock) -and !($r.seats | Where-Object {!$_.online -and !$_.caretaker})
    $ui.Decide.IsEnabled=$active -and $r.tick -lt $net.end -and $r.started -and $ui.Events.SelectedIndex -ge 0
}
function Show-Lobby($Path,$Info){
    $null=New-Item -ItemType Directory -Force $rooms
    $net.Clear()
    $net.flags=$Info.flags
    $net.end=24*$Info.days
    $net.path=$Path
    $net.hasMap=[bool]$Info.has_map
    $ui.Address.Clear()
    $ui.SeatFile.Clear()
    $ui.Folder.Text='仅限本机或可信网络。每人只领取自己的 seat 文件。请勿公开房间目录。'
    $ui.Profile.Text="$($Info.date)     /     $($state.entry.lock.order -join '  →  ')     /     $($state.entry.profile)"
    $ui.Nations.Items.Clear()
    foreach($country in $Info.countries){$null=$ui.Nations.Items.Add($country)}
    foreach($country in ($Info.countries | Select-Object -First 2)){$null=$ui.Nations.SelectedItems.Add($country)}
    $ui.Archives.Items.Clear()
    foreach($dir in (Get-ChildItem $rooms -Directory | Sort-Object Name -Descending)){
        if(Test-Path -LiteralPath "$dir/room.json"){$null=$ui.Archives.Items.Add($dir.Name)}
    }
    $ui.Archives.SelectedIndex=0
    $ui.Notice.Text="仅在可信网络使用。房主先建立房间，客席填入地址与房间码，核对后选择席位文件。 $($state.warning)"
    Clear-LobbyView
    $state.page='lobby'
    $ui.Sheet.Visibility=$ui.MainPanel.Visibility='Collapsed'
    Set-MenuScene lobby_scene
    $ui.Lobby.Visibility='Visible'
    Update-LobbyControls
    $heartbeat.Start()
}
function Start-LobbyHost([switch]$Resume){
    $bind=$ui.Bind.Text.Trim()
    if(!$bind){throw '请填写监听地址。'}
    if($Resume){
        $net.dir="$rooms/$($ui.Archives.SelectedItem)"
        $parameters=@('resume',$bind,$net.dir,$net.path)
    }else{
        $countries=@($ui.Nations.Items | Where-Object {$ui.Nations.SelectedItems.Contains($_)})
        if($countries.Count -notin 2..4){throw '请选择 2 至 4 个国家。'}
        $name=(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,8)
        $net.dir="$rooms/$name"
        $config="$rooms/$name.json"
        @{countries=$countries} | ConvertTo-Json | Set-Content -LiteralPath $config -Encoding utf8NoBOM
        $parameters=@('new',$bind,$net.dir,$config,$net.path)
    }
    Clear-LobbyView
    $net.server=Start-LobbyProcess game-server $parameters
    $ui.Notice.Text='正在启动主机并校验战局…'
}
function Start-LobbyCheck {
    Clear-LobbyView
    $address=$ui.Address.Text.Trim()
    if($address -notmatch '^\S+:\d+#\w+$'){throw '请输入完整地址，如 127.0.0.1:端口#房间码'}
    $net.peer=Start-LobbyProcess game-peer @('compare',$address,$net.path)
    $net.peer.check=$true
    $ui.Notice.Text='正在核对房间与本地快照…'
}
function Open-RemoteMap {
    $file=$ui.SeatFile.Text.Trim().Trim('"')
    if(!(Test-Path -LiteralPath $file -PathType Leaf)){throw '找不到席位文件。'}
    $net.map=Start-LobbyProcess game-client @('remote',$ui.Address.Text.Trim(),$file,$net.path)

    $ui.Notice.Text='战略地图正在连接。请在地图内准备和下令。关闭地图窗口后可重新加入。'
}
function Join-Lobby {
    $file=$ui.SeatFile.Text.Trim().Trim('"')
    if(!(Test-Path -LiteralPath $file -PathType Leaf)){throw '找不到席位文件。'}
    $net.peer=Start-LobbyProcess game-peer @($ui.Address.Text.Trim(),$file,$net.path)
    $ui.Notice.Text='正在验证席位…'
}
function Send-LobbyCommand($Command){
    $net.peer.proc.StandardInput.WriteLine($Command)
    $net.peer.since=[datetime]::UtcNow
    $net.peer.line=$net.peer.proc.StandardOutput.ReadLineAsync()
    $net.peer.command=$Command
}
function Show-LobbyRoom($Room){
    if(!$ui.Flags.Children.Count -and $net.view){
        foreach($seat in $Room.seats){
            $flag=[Windows.Controls.StackPanel]::new()
            $flag.ToolTip=$seat.country
            $flag.VerticalAlignment='Center'
            $flag.Margin='0,0,6,0'
            foreach($rgb in $net.flags[$seat.country]){
                $band=[Windows.Shapes.Rectangle]::new()
                $band.Width=28
                $band.Height=6
                $band.Fill='#{0:X6}' -f $rgb
                $null=$flag.Children.Add($band)
            }
            $null=$ui.Flags.Children.Add($flag)
        }
    }
    $phase=if($Room.tick -ge $net.end){'已终局'}elseif(!$Room.started){'等待准备'}elseif($Room.paused){'已暂停'}else{"运行 ×$($Room.speed)"}
    $ui.Clock.Text="$phase     /     第 $($Room.tick) 小时     /     $($Room.seats.Count) 席     $($net.view.country)"
    foreach($seat in $Room.seats){
        $role=if($seat.host){'房主'}else{'客席'}
        $status=if($seat.caretaker){'AI 托管'}elseif(!$seat.online){'离线'}elseif($seat.ready){'就绪'}else{'在线'}
        "$role     $status     $($seat.country)"
    }
}
function Set-LobbyReport($Report){
    $net.match=!$Report.issues
    $ui.Notice.Text=if($net.match){'逻辑配置一致。请确认房间地址可信，再使用自己的席位文件加入。'}else{'配置不符，已禁止加入。请返回并选择相同的剧本和模组配置。'}
    $m=$Report.manifest
    $lines=@($Report.issues)
    $lines+=@(Show-LobbyRoom $Report.room)
    $lines+="房间    $($m.packs.ForEach({"$($_.id)@$($_.version)"}) -join ' → ')"
    $lines+="规则    $($m.rules)    /    协议 $($m.protocol)    /    游戏 $($m.game)    /    API $($m.api)"
    $lines+="摘要    $($m.digest)"
    $ui.Roster.Text=$lines -join "`n"
    $ui.Roster.ScrollToHome()
}
function Set-LobbyView($Reply){
    $v=$Reply.view
    $net.view=$v
    $lines=@(Show-LobbyRoom $v.room)
    $decisions=foreach($d in $v.decisions){
        if($d -is [Collections.IDictionary]){
            if($d.Contains('Event')){"事件 #$($d.Event)"}else{"条约 #$($d.Treaty)"}
        }elseif($d -eq 'ChooseSide'){'选择政府'}elseif($d -eq 'Finished'){'已终局'}else{$d}
    }
    if(!$decisions){$decisions='无'}
    $lines+="本席下一请求号    $($v.next_request)     /     待决事项    $($decisions -join '、')"
    if($v.next_request -gt 1){
        $ticket=$v["ticket/$($v.next_request-1)"]
        if($ticket){
            $status=if($ticket.receipt){$ticket.receipt.decision}else{'等待结算'}
            $lines+="请求 #$($ticket.request)    $status"
        }
    }
    $ui.Roster.Text=$lines -join "`n"
    $list=ConvertTo-Json -InputObject $v.state.events.pending -Compress -Depth 64
    if($list -cne $net.eventList){
        $net.eventList=$list
        Set-LobbyEvents $v
    }
    if($Reply.result.Err){$ui.Notice.Text="操作未确认，请核对当前状态。 $($Reply.result.Err)"}
    elseif($v.room.tick -ge $net.end){$ui.Notice.Text="本局已结束，共 $($v.room.tick) 小时。可断开席位，房主可停止主机。"}
    elseif(!$net.peer.command){$ui.Notice.Text='已接入本席。开局前请全员准备，开局后由房主推进。'}
    elseif($net.peer.command -ne 'poll'){$ui.Notice.Text='操作已确认。事件选择在下一小时结算。'}
    $net.next=[datetime]::UtcNow.AddSeconds(1)
}
function Set-LobbyEvents($v){
    $ui.Events.Items.Clear()
    foreach($event in $v.state.events.pending){
        foreach($option in $event.options){
            if(!$option.available){continue}
            $item=[Windows.Controls.ComboBoxItem]::new()
            $item.Content="$($event.key)    /    $($option.title)"
            $item.ToolTip=$item.Content
            $item.Tag=@{instance=$event.instance;option=$option.index}
            $null=$ui.Events.Items.Add($item)
        }
    }
    if($ui.Events.SelectedIndex -lt 0){$ui.Events.SelectedIndex=0}
}
function Update-Lobby {
    if($net.map -and $net.map.proc.HasExited){
        $ui.Notice.Text=if($net.map.proc.ExitCode){'地图未能启动，请检查席位文件和本地地图。'}else{'已退出地图，可重新加入。'}
        Close-LobbyProcess $net.map
        $net.map=$null
    }
    if($net.server){
        try{
            if($net.server.proc.HasExited){throw "主机已退出。 $($net.server.err.Result)"}
            if($net.server.line){
                $line=Read-LobbyLine $net.server
                if($line){
                    $net.server.drain=$net.server.proc.StandardOutput.ReadToEndAsync()
                    $net.address=$line -creplace '^room ',''
                    $ui.Address.Text=$net.address
                    $ui.SeatFile.Text="$($net.dir)/seat-0.json"
                    $name=Split-Path $net.dir -Leaf
                    if(!$ui.Archives.Items.Contains($name)){$ui.Archives.Items.Insert(0,$name)}
                    $ui.Archives.SelectedItem=$name
                    $ui.Folder.Text="仅分发对应席位的 seat-N.json。房主为 0，客席从 1 起。停止主机后可返回。`n$($net.dir)"
                    Start-LobbyCheck
                }
            }
        }catch{Stop-LobbyHost;$ui.Notice.Text=$_.Exception.Message}
    }
    if($net.peer){
        try {
            if($net.peer.line){
                $line=Read-LobbyLine $net.peer
                if($line){
                    $reply=$line | ConvertFrom-Json -AsHashtable -Depth 100
                    if($net.peer.check){
                        Disconnect-Lobby
                        Set-LobbyReport $reply
                    }else{Set-LobbyView $reply}
                }
            }elseif($net.peer.proc.HasExited){throw '连接中断，请重新核对配置并加入。'}
            elseif([datetime]::UtcNow -ge $net.next){Send-LobbyCommand poll}
        }catch{Disconnect-Lobby;$ui.Notice.Text="连接失败或中断，请重新核对后加入。 $($_.Exception.Message)"}
    }
    Update-LobbyControls
}
function Invoke-LobbyButton($Name){
    try {
        switch($Name){
            CreateRoom {Start-LobbyHost}
            ResumeRoom {Start-LobbyHost -Resume}
            StopRoom {Stop-LobbyHost}
            CheckRoom {Start-LobbyCheck}
            Browse {
                $dialog=[Microsoft.Win32.OpenFileDialog]::new()
                $dialog.Filter='席位文件|*.json'
                if($dialog.ShowDialog()){$ui.SeatFile.Text=$dialog.FileName}
            }
            RemoteMap {Open-RemoteMap}
            Join {Join-Lobby}
            Leave {Disconnect-Lobby;$ui.Notice.Text='席位已断开。核对配置后可使用原文件重连。'}
            Ready {
                $me=$net.view.room.seats | Where-Object country -CEQ $net.view.country
                Send-LobbyCommand (@{ready=!$me.ready} | ConvertTo-Json -Compress)
            }
            Begin {Send-LobbyCommand '"start"'}
            Step {Send-LobbyCommand '"step"'}
            Decide {
                $v=$net.view
                $event=$ui.Events.SelectedItem.Tag + @{government=$v.state.government;request=$v.next_request}
                Send-LobbyCommand (@{submit=@{tick=$v.state.next_tick;intent=@{event=$event}}} | ConvertTo-Json -Depth 10 -Compress)
            }
            ExitLobby {
                $heartbeat.Stop()
                Disconnect-Lobby
                $ui.Lobby.Visibility='Collapsed'
                $ui.MainPanel.Visibility='Visible'
                Show-Home
            }
        }
    }catch{$ui.Notice.Text=$_.Exception.Message}
    Update-LobbyControls
}
foreach($key in 'CreateRoom ResumeRoom StopRoom CheckRoom Browse RemoteMap Join Leave Ready Begin Step Decide ExitLobby'.Split(' ')){
    $ui[$key].Add_Click({param($sender,$eventArgs) Invoke-LobbyButton $sender.Name})
}
$ui.Address.Add_TextChanged({Clear-LobbyView;Update-LobbyControls})
$ui.SeatFile.Add_TextChanged({Update-LobbyControls})
$heartbeat.Add_Tick({Update-Lobby})
$window.Add_Closed({$heartbeat.Stop();Close-LobbyProcess $net.map;Disconnect-Lobby;Stop-LobbyHost})
