# Windows desktop front-end. All package decisions are made by game-cli mods.
param([string]$Packs='packs',[string]$Store='output/mod-profiles',[string]$Smoke,[switch]$FromMenu)
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    if ($Smoke) {
        $Store=(New-Item -ItemType Directory -Path $Smoke).FullName
    }
    Add-Type -AssemblyName PresentationFramework
    $cli='.\target\debug\game-cli.exe'
    $client='.\target\debug\game-client.exe'
    if (!(Test-Path -LiteralPath $cli)) {throw '请先按 README 构建 game-cli 和 game-client。'}
    $window=[Windows.Markup.XamlReader]::Parse((Get-Content -Raw -LiteralPath "$PSScriptRoot/mod-manager.xaml"))
    $ui=@{}
    foreach ($key in 'Installed','Packages','Filter','Hint','Reset','NewName','Preview','Report','Status','Save',
                    'Active','Play','Profiles','Switch','Copy','Canvas') {$ui[$key]=$window.FindName($key)}

    function Invoke-Manager([string[]]$Parameters) {
        $response=& $cli mods @Parameters 2>&1
        if ($LASTEXITCODE) {throw ($response -join "`n")}
        ($response -join "`n") | ConvertFrom-Json -AsHashtable -Depth 64
    }
    function Set-ManagerMessage([string]$Title,[string]$Body,[switch]$Problem) {
        $ui.Status.Text=$Title
        $ui.Status.Foreground=if ($Problem) {'#AB3F2A'} else {'#0C655F'}
        $ui.Report.Text=$Body
        $ui.Report.ScrollToHome()
    }
    function Show-ManagerProfile($Profile,[string]$Title) {
        $lines=foreach ($id in $Profile.order) {
            $pack=($Profile.packs+$Profile.appearance) | Where-Object id -CEQ $id
            $origin=if ($Profile.requested.Contains($id)) {'勾选'} else {'依赖'}
            "$origin    $id    $($pack.version)    $($Profile.manifests[$id])"
        }
        Set-ManagerMessage "$Title  ·  $($Profile.packs.Count) 个逻辑包，$($Profile.appearance.Count) 个外观包" ($lines -join "`r`n")
    }
    function Update-ManagerProfiles([string]$Selected) {
        $ui.Profiles.Items.Clear()
        $current=$null
        if (Test-Path -LiteralPath $Store) {
            $info=Invoke-Manager @('profiles',$Store)
            $current=$info.active
            foreach ($id in $info.profiles) {[void]$ui.Profiles.Items.Add($id)}
        }
        $ui.Active.Text=if ($current) {"当前配置   $current"} else {'尚未切换配置'}
        $ui.Play.IsEnabled=[bool]$current
        $ui.Switch.IsEnabled=$ui.Copy.IsEnabled=$ui.Profiles.Items.Count -gt 0
        if ($Selected) {$ui.Profiles.SelectedItem=$Selected}
        elseif ($current) {$ui.Profiles.SelectedItem=$current}
        else {$ui.Profiles.SelectedIndex=0}
    }
    function Test-ManagerSelection([switch]$Save) {
        [string[]]$ids=foreach ($box in $ui.Packages.Children) {
            if ($box.IsChecked) {$box.Tag}
        }
        if (!$ids) {throw '请先勾选剧本或带剧本依赖的模组。'}
        if ($Save) {
            $id=$ui.NewName.Text.Trim()
            if (!$id) {throw '请输入新配置名，例如 harbour。'}
            $preview=Invoke-Manager (@('create',$Packs,$Store,$id)+$ids)
            Update-ManagerProfiles $id
            Show-ManagerProfile $preview "已保存 $id"
        } else {
            Show-ManagerProfile (Invoke-Manager (@('check',$Packs)+$ids)) '检查通过'
        }
    }
    function Clear-ManagerSelection {
        $ui.Filter.Clear()
        foreach ($box in $ui.Packages.Children) {$box.IsChecked=$false}
        Set-ManagerMessage '等待检查' '新地图模组统一使用 world.base 全球底图。北海、联合演练和余烬群岛仅供兼容测试。'
    }
    function Show-ManagerError($Issue) {
        Set-ManagerMessage '操作未完成' $Issue.Exception.Message -Problem
    }

    try {$catalog=Invoke-Manager @('list',$Packs)}
    catch {
        # Installed files may have been moved since a snapshot was saved.
        $catalog=@{packs=@();errors=@($_.Exception.Message)}
    }
    $ui.Installed.Text="本地清单  ·  $($catalog.packs.Count)"
    foreach ($p in ($catalog.packs | Sort-Object {$_.id -cne 'world.base'}, {$_.id})) {
        $box=[Windows.Controls.CheckBox]::new()
        $kind=@{root='剧本';logic='玩法';appearance='外观'}[$p.kind]
        $box.Tag="$($p.id)@$($p.version)#$($p.manifest)"
        $suffix=if ($p.date) {"  $($p.date)"} elseif ($p.manifest -ne 'manifest.toml') {"  $($p.manifest)"} else {''}
        $box.Margin='0,3,0,3'
        $row=[Windows.Controls.StackPanel]::new()
        $row.Orientation='Horizontal'
        $caption=[Windows.Controls.TextBlock]::new()
        $caption.Text=$kind
        $caption.Width=44
        $caption.Foreground=@{root='#965826';logic='#49626B';appearance='#0C706B'}[$p.kind]
        $label=[Windows.Controls.TextBlock]::new()
        $label.Text=if($p.id -ceq 'world.base'){'world.base  ·  全球'}else{$p.id}
        $label.Width=185
        $label.TextTrimming='CharacterEllipsis'
        $version=[Windows.Controls.TextBlock]::new()
        $version.Text=$p.version+$suffix
        $version.Foreground='#49626B'
        $version.FontSize=12
        foreach ($part in $caption,$label,$version) {[void]$row.Children.Add($part)}
        $box.Content=$row
        $box.DataContext="$kind $($p.date) $($box.Tag)"
        $box.ToolTip=@($box.Tag
            "$($p.directory)/$($p.manifest)"
            if ($p.depends) {"必需    $($p.depends -join ', ')"}
            if ($p.optional) {"可选    $($p.optional -join ', ')"}
            if ($p.conflicts) {"冲突    $($p.conflicts -join ', ')"}
        ) -join "`n"
        $box.Add_Click({Set-ManagerMessage '勾选已变化' '点击“检查组合”查看新的加载顺序。'})
        [void]$ui.Packages.Children.Add($box)
    }
    $ui.Filter.Add_TextChanged({
        $query=$ui.Filter.Text.Trim()
        foreach ($box in $ui.Packages.Children) {
            $box.Visibility=if ($box.DataContext.Contains($query,[StringComparison]::OrdinalIgnoreCase)) {'Visible'} else {'Collapsed'}
        }
        $ui.Hint.Text=if ($query) {'筛选不改变已勾选项'} else {'按包名、日期或清单文件筛选'}
    })
    $ui.Reset.Add_Click({Clear-ManagerSelection})
    $ui.Preview.Add_Click({try {Test-ManagerSelection} catch {Show-ManagerError $_}})
    $ui.Save.Add_Click({try {Test-ManagerSelection -Save} catch {Show-ManagerError $_}})
    $ui.Switch.Add_Click({
        try {
            $id=$ui.Profiles.SelectedItem
            $null=Invoke-Manager @('switch',$Store,$id)
            Update-ManagerProfiles $id
            Set-ManagerMessage "已切换到 $id" '点击“启动当前配置”开局。左侧勾选只用于创建新组合。'
        } catch {Show-ManagerError $_}
    })
    $ui.Copy.Add_Click({
        try {
            $profile=Invoke-Manager @('show',$Store,$ui.Profiles.SelectedItem)
            Clear-ManagerSelection
            foreach ($id in $profile.requested.Keys) {
                $pack=($profile.packs+$profile.appearance) | Where-Object id -CEQ $id
                $key="$id@$($pack.version)#$($profile.manifests[$id])"
                $matchesFound=@($ui.Packages.Children | Where-Object Tag -CEQ $key)
                if ($matchesFound.Count -ne 1) {Clear-ManagerSelection;throw "无法唯一定位 $key。旧配置仍可直接切换。"}
                $matchesFound[0].IsChecked=$true
            }
            Set-ManagerMessage '已复制直接选择' '检查或另存时会从当前源包重新解析依赖。要使用完整的原版本，请直接切换已保存的配置。'
        } catch {Show-ManagerError $_}
    })
    if ($FromMenu) {$ui.Play.Content="返回选国"}
    $ui.Play.Add_Click({
        if ($FromMenu) {$window.Close();return}
        try {
            if (!(Test-Path -LiteralPath $client)) {throw '请先构建 game-client。'}
            $current=(Invoke-Manager @('profiles',$Store)).active
            $null=Invoke-Manager @('show',$Store,$current)
            $start=[Diagnostics.ProcessStartInfo]::new((Resolve-Path -LiteralPath $client).Path)
            $start.WorkingDirectory=$PWD.Path
            $start.UseShellExecute=$false
            $start.CreateNoWindow=$true
            $start.ArgumentList.Add("--content=$Store/set-$current")
            if ($Smoke) {
                foreach ($arg in '--content-smoke','--locale=zh-CN','--smoke-day') {$start.ArgumentList.Add($arg)}
                $start.RedirectStandardOutput=$true
                $start.RedirectStandardError=$true
            }
            $game=[Diagnostics.Process]::Start($start)
            try {
                if ($Smoke) {
                    $stdout=$game.StandardOutput.ReadToEndAsync()
                    $stderr=$game.StandardError.ReadToEndAsync()
                    if (!$game.WaitForExit(90000)) {$game.Kill();throw '启动超时'}
                    $stdout.Result | Set-Content -LiteralPath "$Store/client.log"
                    $stderr.Result | Set-Content -LiteralPath "$Store/client.err"
                    if ($game.ExitCode) {throw "启动失败，见 $Store/client.err"}
                    Copy-Item -LiteralPath output/content-map.png -Destination "$Store/managed.png"
                }
            } finally {$game.Dispose()}
        } catch {Show-ManagerError $_}
    })
    Clear-ManagerSelection
    Update-ManagerProfiles
    if ($catalog.errors) {Set-ManagerMessage '已跳过无效清单' ($catalog.errors -join "`n") -Problem}
    if (!$Smoke) {[void]$window.ShowDialog();return}

    # Exercise real controls off-screen in a new, isolated profile store.
    function Invoke-ManagerClick([string]$Key) {
        $ui[$Key].RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
    }
    function Save-ManagerPreview([string]$File) {
        $panel=$ui.Canvas
        $panel.Measure([Windows.Size]::new(1024,688))
        $panel.Arrange([Windows.Rect]::new(0,0,1024,688))
        $panel.UpdateLayout()
        $bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new(1024,688,96,96,[Windows.Media.PixelFormats]::Pbgra32)
        $bitmap.Render($panel)
        $png=[Windows.Media.Imaging.PngBitmapEncoder]::new()
        $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
        $stream=[IO.File]::Create("$Store/$File.png")
        try {$png.Save($stream)} finally {$stream.Dispose()}
    }
    $ui.Filter.Text='sample.express'
    if (@($ui.Packages.Children | Where-Object Visibility -EQ 'Visible').Count -ne 1) {throw 'filter failed'}
    $ui.Filter.Clear()
    foreach ($box in $ui.Packages.Children) {$box.IsChecked=$box.Tag -match '^sample\.(express|local)@'}
    Invoke-ManagerClick Preview
    if ($ui.Report.Text -notmatch 'capacity') {throw $ui.Report.Text}
    Save-ManagerPreview conflict
    foreach ($box in $ui.Packages.Children) {if ($box.Tag -like 'sample.local@*') {$box.IsChecked=$false}}
    $ui.NewName.Text='express'
    Invoke-ManagerClick Save
    Invoke-ManagerClick Switch
    if ($ui.Active.Text -notmatch 'express') {throw $ui.Report.Text}
    Invoke-ManagerClick Reset
    Invoke-ManagerClick Copy
    Invoke-ManagerClick Preview
    if ($ui.Report.Text -notmatch 'sample.express') {throw $ui.Report.Text}
    foreach ($box in $ui.Packages.Children) {$box.IsChecked=$box.Tag -match '^sample\.(relief|dusk)@'}
    $ui.NewName.Text='harbour'
    Invoke-ManagerClick Preview
    if ($ui.Report.Text -notmatch 'sample.service') {throw $ui.Report.Text}
    Save-ManagerPreview harbour
    Invoke-ManagerClick Save
    Invoke-ManagerClick Switch
    if ($ui.Active.Text -notmatch 'harbour') {throw $ui.Report.Text}
    Invoke-ManagerClick Play
    if (!(Test-Path -LiteralPath "$Store/managed.png")) {throw $ui.Report.Text}
    Write-Output 'manager window conflict, save, copy, switch and launch passed'
} finally {Pop-Location}

