# PowerShell 7 / WPF. Rust owns pack resolution, snapshot checks and world saves.
param([string]$Smoke,[switch]$LobbyTest,[ValidateSet('ember.isles','official.channel','base')][string]$CampaignTest,[ValidateRange(0,1)][int]$Route=0)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
Add-Type -AssemblyName PresentationFramework
$root=$PWD.Path
$cli="$root/target/debug/game-cli.exe"
$client="$root/target/debug/game-client.exe"
$packs="$root/packs"
if ($Smoke) {Push-Location -LiteralPath (New-Item -ItemType Directory -Path $Smoke).FullName}
$store="$PWD/output/mod-profiles"
$slots="$PWD/output/campaigns"
$null=New-Item -ItemType Directory -Force -Path $store,$slots
$window=[Windows.Markup.XamlReader]::Parse((Get-Content "$PSScriptRoot/play.xaml" -Raw))
$ui=@{}
foreach($key in 'New','Continue','Load','Multi','Mods','Quit','Scene','Crest','Sheet','Choices','Title','Details','Back','Accept','Hint'){
    $ui[$key]=$window.FindName($key)
}
$state=@{page=''}
function Invoke-GameJson($Program,[string[]]$Parameters){
    # Rust emits UTF-8 even when Explorer starts the launcher under CP936.
    $start=[Diagnostics.ProcessStartInfo]::new($Program)
    $start.WorkingDirectory=$PWD.Path
    $start.UseShellExecute=$false
    $start.CreateNoWindow=$true
    $start.RedirectStandardOutput=$start.RedirectStandardError=$true
    $start.StandardOutputEncoding=$start.StandardErrorEncoding=[Text.Encoding]::UTF8
    foreach($arg in $Parameters){$start.ArgumentList.Add($arg)}
    $process=[Diagnostics.Process]::Start($start)
    try {
        $stdout=$process.StandardOutput.ReadToEndAsync()
        $stderr=$process.StandardError.ReadToEndAsync()
        $process.WaitForExit()
        if($process.ExitCode){throw ($stderr.Result + $stdout.Result).Trim()}
        $stdout.Result | ConvertFrom-Json -AsHashtable -Depth 80
    } finally {$process.Dispose()}
}
function Get-MenuBitmap($Path){
    $bitmap=[Windows.Media.Imaging.BitmapImage]::new()
    $bitmap.BeginInit()
    $bitmap.CacheOption='OnLoad'
    $bitmap.CreateOptions='IgnoreImageCache'
    $bitmap.UriSource=[uri](Resolve-Path -LiteralPath "$root/art/$Path").Path
    $bitmap.EndInit()
    $bitmap.Freeze()
    $bitmap
}
# Keep metal fittings at a fixed scale on wide and tall panels.
function Get-FrameBrush($Image,$Width,$Height){
    $drawing=[Windows.Media.DrawingGroup]::new()
    $dc=$drawing.Open()
    $sx=@(0,30,($Image.PixelWidth-30),$Image.PixelWidth)
    $sy=@(0,30,($Image.PixelHeight-30),$Image.PixelHeight)
    $dx=@(0,14,($Width-14),$Width)
    $dy=@(0,14,($Height-14),$Height)
    try{
        foreach($i in 0..2){
            foreach($j in 0..2){
                $crop=[Windows.Int32Rect]::new($sx[$i],$sy[$j],($sx[$i+1]-$sx[$i]),($sy[$j+1]-$sy[$j]))
                $dest=[Windows.Rect]::new($dx[$i],$dy[$j],($dx[$i+1]-$dx[$i]),($dy[$j+1]-$dy[$j]))
                $dc.DrawImage([Windows.Media.Imaging.CroppedBitmap]::new($Image,$crop),$dest)
            }
        }
    }finally{$dc.Close()}
    $drawing.Freeze()
    [Windows.Media.DrawingBrush]::new($drawing)
}
function Set-MenuArt($Target){
    $plate=Get-MenuBitmap 'round29/art.ui/resource_bar.png'
    $Target.Resources['TopFrame']=Get-FrameBrush $plate 1280 59
    $Target.Resources['PanelFrame']=Get-FrameBrush $plate 444 567
    $Target.Resources['FileFrame']=Get-FrameBrush $plate 707 567
    $Target.Resources['LobbyFrame']=Get-FrameBrush $plate 1194 603
    $Target.Resources['Wordmark']=Get-MenuBitmap 'round28/packs/art.core/wordmark_en.png'
    foreach($name in 'list_row','list_row_hover','list_row_selected','action_button','action_button_hover','action_button_pressed','action_button_disabled'){
        $brush=[Windows.Media.ImageBrush]::new((Get-MenuBitmap "round29/art.ui/$name.png"))
        $brush.Freeze()
        $Target.Resources[$name]=$brush
    }
}
Set-MenuArt $window
function Set-MenuScene($Name){
    if($state.scene -eq $Name){return}
    $ui.Scene.Background=$null
    $state.scene=$null
    [GC]::Collect()
    if($Name){
        $ui.Scene.Background=[Windows.Media.ImageBrush]::new((Get-MenuBitmap "round28/packs/$Name/$Name.png"))
        $state.scene=$Name
    }
}
$ui.Crest.Source=Get-MenuBitmap 'round28/packs/art.core/crest.png'
$buttonBrush=[Windows.Media.ImageBrush]::new((Get-MenuBitmap 'round29/art.ui/menu_item.png'))
foreach($key in 'New','Continue','Load','Multi','Mods','Quit','Accept','Back'){$ui[$key].Background=$buttonBrush}
foreach($pair in @(@('New','new_game'),@('Continue','continue_game'),@('Load','load'),@('Multi','dispatch_log'),@('Mods','mod'),@('Quit','close'))){
    $button=$ui[$pair[0]]
    $row=[Windows.Controls.StackPanel]::new()
    $row.Orientation='Horizontal'
    $icon=[Windows.Controls.Image]::new()
    $icon.Width=34
    $icon.Source=Get-MenuBitmap "round30/art.actions/$($pair[1]).png"
    $label=[Windows.Controls.TextBlock]::new()
    $label.Text=$button.Content
    $label.Width=145
    $label.Margin='45,0,0,0'
    $label.VerticalAlignment='Center'
    $null=$row.Children.Add($icon)
    $null=$row.Children.Add($label)
    $button.Content=$row
}
function Show-MenuPage($Page,$Title,$Accept,$Scene){
    $state.page=$Page
    $ui.Sheet.Visibility='Visible'
    $ui.Title.Text=$Title
    $ui.Accept.Content=$Accept
    $ui.Accept.IsEnabled=$false
    $ui.Choices.Items.Clear()
    $ui.Details.Text=''
    Set-MenuScene $Scene
}
function Add-MenuItem($Text,$Data){
    $item=[Windows.Controls.ListBoxItem]::new()
    $item.Content=$Text
    $item.Tag=$Data
    $null=$ui.Choices.Items.Add($item)
}
function Get-CampaignList {
    Get-ChildItem -LiteralPath $slots -Directory | Where-Object { $_.Name -cmatch '^[a-f0-9]{32}$' -and (Test-Path -LiteralPath "$($_.FullName)/entry.json") } |
        Sort-Object { (Get-Item -LiteralPath "$($_.FullName)/world.json" -ErrorAction SilentlyContinue).LastWriteTimeUtc } -Descending
}
function Show-Home {
    $state.page='home'
    $ui.Sheet.Visibility='Collapsed'
    Set-MenuScene menu_scene
    $count=@(Get-CampaignList).Count
    $ui.Continue.IsEnabled=$ui.Load.IsEnabled=$count -gt 0
    $ui.Hint.Text="本机存档   /   $count"
}
function Show-Scenarios([switch]$Online) {
    $state.online=$Online.IsPresent
    Show-MenuPage scenarios '01    选择剧本或已保存配置' '下一步  ·  选择国家' scenario_scene
    if($Online){$ui.Title.Text='多人大厅    /    选择本地配置或剧本';$ui.Accept.Content='进入多人大厅'}
    $profiles=Invoke-GameJson $cli @('mods','profiles',$store)
    foreach($id in ($profiles.profiles | Sort-Object {$_ -cne $profiles.active}, {$_})){
        if($id -cmatch '^quick\.p[a-f0-9]{16}$' -and $id -cne $profiles.active){continue}
        $prefix=if($id -ceq $profiles.active){'当前配置'}else{'配置'}
        Add-MenuItem "$prefix     $id" @{profile=$id}
    }
    try {$catalog=Invoke-GameJson $cli @('mods','list',$packs)}
    catch {$catalog=@{packs=@();errors=@($_.Exception.Message)}}
    foreach($p in ($catalog.packs | Sort-Object {$_.id -cne 'world.base'}, {!$_.date}, {$_.date}, {$_.id})){
        if($p.kind -ne 'root'){continue}
        $spec="$($p.id)@$($p.version)#$($p.manifest)"
        $label=if($p.id -eq 'world.base'){'世界地图    /    全球测试'}elseif($p.id -in 'base','ember.isles','official.channel','sample.joint','sample.northsea'){"兼容测试    /    $($p.id)"}else{$p.id}
        Add-MenuItem "$label     $($p.date)     $($p.manifest)" @{spec=$spec;pack=$p}
    }
    $ui.Choices.SelectedIndex=0
    if($catalog.errors){$ui.Details.AppendText("`n"+($catalog.errors -join "`n"))}
}
function Get-ProfilePath([string]$Id){
    if($Id.Length -gt 100 -or $Id -cnotmatch '^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)*$'){throw '无效的配置名'}
    "$store/set-$Id"
}
function Get-PackIssues($Profile,$Installed){
    foreach($p in ($Profile.packs+$Profile.appearance)){
        $manifest=$Profile.manifests[$p.id]
        $found=@($Installed | Where-Object { $_.id -ceq $p.id -and $_.manifest -ceq $manifest })
        if(!$found){"缺包  $($p.id)  需要 $($p.version)  $manifest"}
        elseif($found.version -cnotcontains $p.version){"版本不符  $($p.id)  需要 $($p.version)  现有 $($found.version -join ', ')  $manifest"}
    }
}
function Test-MenuProfile($Entry){
    $path=Get-ProfilePath $Entry.profile
    $expected=$Entry.lock
    try {$actual=Invoke-GameJson $cli @('mods','show',$store,$Entry.profile)}
    catch {
        $need=foreach($p in ($expected.packs+$expected.appearance)){"$($p.id)@$($p.version)#$($expected.manifests[$p.id])"}
        throw "配置 $($Entry.profile) 不可用。请恢复原配置目录。需要 $($need -join '、')`n$_"
    }
    if($expected){
        $issues=@(Get-PackIssues $expected @(foreach($p in ($actual.packs+$actual.appearance)){
            @{id=$p.id;version=$p.version;manifest=$actual.manifests[$p.id]}
        }))
        if($issues){throw ($issues -join "`n")}
        if(($expected | ConvertTo-Json -Depth 80 -Compress) -cne ($actual | ConvertTo-Json -Depth 80 -Compress)){
            throw '配置内容或加载顺序已改变，请恢复存档对应的原始快照。'
        }
    }
    $Entry.lock=$actual
    try {
        $installed=(Invoke-GameJson $cli @('mods','list',$packs)).packs
        $warnings=@(Get-PackIssues $actual $installed)
        if(!$warnings){
            $result=& $cli mods verify $packs $store $Entry.profile 2>&1
            if($LASTEXITCODE){$warnings=@($result)}
        }
    } catch {$warnings=@($_.Exception.Message)}
    $state.warning=if($warnings){"本地源包有变化，将使用已校验的离线快照。`n"+($warnings -join "`n")}else{''}
    $path
}
function Show-Countries($Selection){
    if($Selection.spec){
        # Reuse the immutable selection until a file, version or dependency changes.
        $preview=Invoke-GameJson $cli @('mods','check',$packs,$Selection.spec)
        $bytes=[Text.Encoding]::UTF8.GetBytes(($preview | ConvertTo-Json -Depth 80 -Compress))
        $id='quick.p'+[Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).Substring(0,16).ToLowerInvariant()
        if(!(Test-Path -LiteralPath (Get-ProfilePath $id))){
            $null=Invoke-GameJson $cli @('mods','create',$packs,$store,$id,$Selection.spec)
        }
        $Selection.profile=$id
        $Selection.lock=$preview
    }
    $entry=@{profile=$Selection.profile;lock=$Selection.lock}
    $path=Test-MenuProfile $entry
    $info=Invoke-GameJson $client @('campaign-info',$path)
    $state.entry=$entry
    $entry.date=$info.date
    if($state.online){Show-Lobby $path $info;return}
    Show-MenuPage countries "02    选择国家     /     $($info.date)" '建立存档并开局' country_scene
    foreach($country in $info.countries){
        $label=if($info.labels -and $info.labels[$country]){"$($info.labels[$country])    /    $country"}else{$country}
        Add-MenuItem $label @{country=$country}
    }
    $ui.Choices.SelectedIndex=0
}
function Show-Saves {
    Show-MenuPage saves '战局档案    /    最近保存优先' '读取存档' menu_scene
    foreach($dir in Get-CampaignList){
        try {
            $entry=Get-Content -Raw -LiteralPath "$dir/entry.json" | ConvertFrom-Json -AsHashtable -Depth 80
            $entry.slot=$dir.Name
            $time=(Get-Item -LiteralPath "$dir/world.json").LastWriteTime.ToString('yyyy-MM-dd HH:mm:ss')
            $name=if($entry.profile -like 'quick.*'){$entry.lock.order -join ' + '}else{$entry.profile}
            Add-MenuItem "$time    $($entry.country)    $name" $entry
        }catch{Add-MenuItem "档案损坏    $($dir.Name)" @{error=$_.Exception.Message}}
    }
    $ui.Choices.SelectedIndex=0
}
function Update-MenuSelection {
    $ui.Accept.IsEnabled=$false
    $item=$ui.Choices.SelectedItem.Tag
    if(!$item){return}
    if($item.error){throw $item.error}
    switch($state.page){
        scenarios {
            if($item.spec){$ui.Details.Text="剧本    $($item.spec)`n将自动保存剧本配置。要添加玩法或外观包，请进入模组配置。"}
            else{
                $null=Test-MenuProfile $item
                $ui.Details.Text="加载顺序    $($item.lock.order -join '  →  ')`n$($state.warning)"
            }
        }
        countries {
            $ui.Details.Text="配置    $($state.entry.profile)    /    $($state.entry.lock.order -join ' + ')`nF5 保存    F9 读档    关闭游戏窗口返回主菜单`n$($state.warning)"
        }
        saves {
            $path=Test-MenuProfile $item
            $info=Invoke-GameJson $client @('campaign-check',$path,$item.country,$item.slot)
            $kind=if($info.pending -gt 0){"检查点 · 待结算 $($info.pending) 条"}else{"世界档"}
            $ui.Details.Text="$kind    /    开局 $($item.date)    /    已推进 $($info.tick) 小时    /    $($item.lock.order -join ' + ')`n档号    $($item.slot)`n$($state.warning)"
        }
    }
    $ui.Accept.IsEnabled=$true
}
function Start-Campaign($Entry,[switch]$NewGame){
    $path=Test-MenuProfile $Entry
    if($NewGame){
        $Entry.slot=[guid]::NewGuid().ToString('N')
        $null=Invoke-GameJson $client @('campaign-new',$path,$Entry.country,$Entry.slot)
        $Entry | ConvertTo-Json -Depth 80 | Set-Content -LiteralPath "$slots/$($Entry.slot)/entry.json" -Encoding utf8
    }
    $mode=if($Smoke){'campaign-smoke'}else{'campaign-play'}
    $start=[Diagnostics.ProcessStartInfo]::new($client)
    if($Smoke -and $CampaignTest -and $CampaignTest -ne 'base'){$start.Environment['IF_ROUTE_PROBE']="$Route"}
    $start.WorkingDirectory=$PWD.Path
    $start.UseShellExecute=$false
    $start.CreateNoWindow=$true
    $start.RedirectStandardError=$true
    foreach($arg in $mode,$path,$Entry.country,$Entry.slot){$start.ArgumentList.Add($arg)}
    $start.RedirectStandardOutput=$true
    $start.StandardOutputEncoding=$start.StandardErrorEncoding=[Text.Encoding]::UTF8
    Set-MenuScene $null
    try {$state.game=[Diagnostics.Process]::Start($start)}
    catch {Show-Home;throw}
    $state.stderr=$state.game.StandardError.ReadToEndAsync()
    $state.stdout=$state.game.StandardOutput.ReadToEndAsync()
    $state.folder="$slots/$($Entry.slot)"
    $ui.Scene.IsEnabled=$false
    if(!$Smoke){$window.WindowState='Minimized'}
    $timer.Start()
    if($Smoke){
        $state.frame=[Windows.Threading.DispatcherFrame]::new()
        [Windows.Threading.Dispatcher]::PushFrame($state.frame)
        if($state.failure){throw $state.failure}
        $png=if(($state.stdout.Result | ConvertFrom-Json).map){'content-map'}else{'content-desk'}
        Copy-Item -LiteralPath "output/$png.png" -Destination "$($Entry.profile).png"
    }
}
# Keep WPF responsive while the game is running. Only one writer per menu.
$timer=[Windows.Threading.DispatcherTimer]::new()
$timer.Interval=[TimeSpan]::FromMilliseconds(300)
$timer.Add_Tick({
    if(!$state.game.HasExited){return}
    $timer.Stop()
    try {
        $state.stderr.Result | Set-Content -LiteralPath "$($state.folder)/client.err"
        $state.stdout.Result | Set-Content -LiteralPath "$($state.folder)/client.log"
        Show-Home
        if($state.game.ExitCode){throw "客户端异常关闭，详见 $($state.folder)/client.err"}
    }catch{
        $state.failure=$_.Exception.Message
        Show-MenuError $_
    }finally{
        $state.game.Dispose()
        $ui.Scene.IsEnabled=$true
        if($Smoke){$state.frame.Continue=$false}
        else{$window.WindowState='Normal'; $null=$window.Activate()}
    }
})
function Invoke-MenuAction {
    if(!$ui.Accept.IsEnabled){return}
    $item=$ui.Choices.SelectedItem.Tag
    switch($state.page){
        scenarios {Show-Countries $item}
        countries {
            $state.entry.country=$item.country
            Start-Campaign $state.entry -NewGame
        }
        saves {Start-Campaign $item}
    }
}
function Show-MenuError($Issue){
    $ui.Sheet.Visibility='Visible'
    $ui.Accept.IsEnabled=$false
    if($state.page -eq "home"){$ui.Title.Text="战局启动失败"; $ui.Choices.Items.Clear()}
    $ui.Details.Text="无法继续    /    $($Issue.Exception.Message)"
    $ui.Details.ScrollToHome()
}
. "$PSScriptRoot/lobby.ps1"
$ui.Multi.Add_Click({try{Show-Scenarios -Online}catch{Show-MenuError $_}})
$ui.New.Add_Click({try{Show-Scenarios}catch{Show-MenuError $_}})
$ui.Load.Add_Click({try{Show-Saves}catch{Show-MenuError $_}})
$ui.Continue.Add_Click({try{Show-Saves; if(!$state.warning){Invoke-MenuAction}}catch{Show-MenuError $_}})
$ui.Mods.Add_Click({
    try{
        & "$PSScriptRoot/mod-manager.ps1" -Packs $packs -Store $store -FromMenu
        Show-Scenarios
    }catch{Show-MenuError $_}
})
$ui.Choices.Add_SelectionChanged({try{Update-MenuSelection}catch{Show-MenuError $_}})
$ui.Accept.Add_Click({try{Invoke-MenuAction}catch{Show-MenuError $_}})
$ui.Back.Add_Click({try{if($state.page -eq 'countries'){Show-Scenarios}else{Show-Home}}catch{Show-MenuError $_}})
$ui.Quit.Add_Click({$window.Close()})
Show-Home
if(!$Smoke){$null=$window.ShowDialog();return}
if($LobbyTest){. "$PSScriptRoot/test-lobby.ps1"}elseif($CampaignTest){. "$PSScriptRoot/test-campaign.ps1"}else{. "$PSScriptRoot/test-menu.ps1"}
} finally {
    if($Smoke -and $PWD.Path -ne $root){Pop-Location}
    Pop-Location
}



