#requires -Version 7.0
param([string]$Packs='packs',[string]$Work='output/author',[string]$Smoke,
      [ValidateSet('mill','harbor')][string]$SmokeTemplate='mill')
$ErrorActionPreference='Stop'
Push-Location -LiteralPath (Split-Path $PSScriptRoot -Parent)
try {
    Add-Type -AssemblyName PresentationFramework
    $cli=if (Test-Path -LiteralPath 'game-cli.exe') {'.\game-cli.exe'} else {'.\target\debug\game-cli.exe'}
    if (!(Test-Path -LiteralPath $cli)) {throw '缺少 game-cli.exe。请解压完整的事件工坊工具包。'}
    $cli=(Resolve-Path -LiteralPath $cli).Path
    if ($Smoke) {$Work=(New-Item -ItemType Directory -Path $Smoke).FullName}
    $Work=[IO.Path]::GetFullPath($Work,$PWD.Path)
    $null=[IO.Directory]::CreateDirectory($Work)
    $window=[Windows.Markup.XamlReader]::Parse((Get-Content -Raw -LiteralPath "$PSScriptRoot/mod-author.xaml"))
    $ui=@{}
    $fields='Pack','Heading','Day','Minimum','Grant','Rate'
    foreach ($key in $fields+@('Kind','Check','Test','Preview','Export','Open','Load','Status','Summary','Details',
                                'Cards','NameA','ResultA','NameB','ResultB','Canvas')) {
        $ui[$key]=$window.FindName($key)
    }
    $state=@{folder=$null;output=$Work}
    $jsonOptions=@{}
    if ($PSVersionTable.PSVersion -ge [version]'7.5') {$jsonOptions.DateKind='String'}
    function Invoke-AuthorTool([string[]]$Parameters) {
        # The CLI always emits UTF-8, including on a Chinese CP936 desktop.
        $start=[Diagnostics.ProcessStartInfo]::new($cli)
        $start.WorkingDirectory=$PWD.Path
        $start.UseShellExecute=$false
        $start.CreateNoWindow=$true
        $start.RedirectStandardOutput=$start.RedirectStandardError=$true
        $start.StandardOutputEncoding=$start.StandardErrorEncoding=[Text.Encoding]::UTF8
        $start.ArgumentList.Add('author')
        foreach($arg in $Parameters){$start.ArgumentList.Add($arg)}
        $proc=[Diagnostics.Process]::Start($start)
        try {
            $stdout=$proc.StandardOutput.ReadToEndAsync()
            $stderr=$proc.StandardError.ReadToEndAsync()
            $proc.WaitForExit()
            if ($proc.ExitCode) {throw ($stderr.Result + $stdout.Result).Trim()}
            $stdout.Result | ConvertFrom-Json -AsHashtable -Depth 100 @jsonOptions
        } finally {$proc.Dispose()}
    }
    function Set-AuthorReport($Title,$Text,$Detail,[switch]$Problem) {
        $ui.Cards.Visibility='Collapsed'
        $ui.Status.Foreground=if ($Problem) {'#A23828'} else {'#0B7068'}
        $ui.Status.Text=$Title
        $ui.Summary.Text=$Text
        $ui.Details.Text=$Detail
        $ui.Details.ScrollToHome()
    }
    function Reset-AuthorForm {
        $state.folder=$null
        $state.output=$Work
        Set-AuthorReport '等待校验' '选择模板，填写标题、触发条件和两条路线的效果。' @"
保存并校验
生成 manifest.toml 和 events.json，检查依赖与事件字段。

预览分支
从触发前一天的末档开始，比较同一份议案的两个选项。

测试开局
从零开始推进到触发日结束，查看议案是否出现。

导出本地模组
只导出模组源文件。测试存档和作者表单保留在工作目录。
"@
    }
    function Save-AuthorForm {
        if ($state.folder) {return}
        $form=[ordered]@{Kind=$ui.Kind.SelectedItem.Tag}
        foreach ($field in $fields) {$form[$field]=$ui[$field].Text.Trim()}
        $folder=Join-Path $Work ("draft-"+(Get-Date -Format 'yyyyMMdd-HHmmss')+'-'+[guid]::NewGuid().ToString('N').Substring(0,6))
        $draft=Invoke-AuthorTool @('new',$form.Kind,$form.Pack,"$folder/project",$form.Day,$form.Minimum,$form.Grant,$form.Rate,$form.Heading)
        $form | ConvertTo-Json | Set-Content -LiteralPath "$folder/form.json" -Encoding utf8NoBOM
        $state.folder=$folder
        $state.output=$folder
        $state.event=$draft.event
    }
    function Import-AuthorForm([string]$File) {
        $form=Get-Content -LiteralPath $File -Raw | ConvertFrom-Json -AsHashtable @jsonOptions
        if ($form.Kind -cnotin 'mill','harbor') {throw '请选择工坊保存的 form.json。'}
        foreach ($key in $fields) {
            if ($form[$key] -isnot [string]) {throw "缺少表单字段 $key"}
        }
        $ui.Kind.SelectedIndex=if ($form.Kind -ceq 'mill') {0} else {1}
        foreach ($key in $fields) {$ui[$key].Text=$form[$key]}
        Reset-AuthorForm
    }
    function Show-AuthorPreview($Preview,$OutDir) {
        $diag=$Preview.diagnostic
        $stock=if ($diag['values'].Count) {$diag['values'][0].value} else {'未知'}
        if (!$Preview.branches.Count) {
            Set-AuthorReport '当日没有新议案' "检查触发条件、剩余库存和效果费用。实际库存 $stock 箱，最低要求 $($ui.Minimum.Text) 箱。" "$($diag.reason)`n`n$OutDir" -Problem
            return
        }
        $first=$Preview.initial
        Set-AuthorReport $Preview.title "第 $($ui.Day.Text) 天  ·  $($Preview.region)  ·  库存 $stock 箱`n第 $($first.tick) 小时从同一份存档作出选择。" "选项结算至次日末，遇剧本结束则提前停止。`n存档和详细报告保存在`n$OutDir"
        foreach ($index in 0,1) {
            $letter=@('A','B')[$index]
            $branch=$Preview.branches[$index]
            $ui["Name$letter"].Text="$letter    $($branch.option.title)"
            $result=$branch.result
            $ui["Result$letter"].Text=if ($branch.skipped) {$branch.skipped} else {
                "第 $($result.tick / 24) 天末    库存 $($result.industry.stock) 箱    日产 $($result.industry.last_output) 箱"
            }
        }
        $ui.Cards.Visibility='Visible'
    }
    function Invoke-AuthorAction([string]$Action) {
        try {
            Save-AuthorForm
            $project="$($state.folder)/project"
            $outDir=Join-Path $state.folder ($Action.ToLowerInvariant()+'-'+[guid]::NewGuid().ToString('N').Substring(0,8))
            $day=$ui.Day.Text.Trim()
            switch ($Action) {
                'Check' {
                    $info=Invoke-AuthorTool @('check',$Packs,$project)
                    $outDir=$state.folder
                    $opening="开局  $($info.map.date)  ·  $($info.map.version)  ·  $($info.map.regions) 个陆区`n归属或控制变更  $($info.map.changes.Count) 个陆区"
                    Set-AuthorReport '校验通过' "事件 $($state.event)  ·  剧本共 $($info.days) 天" "$opening`n`n加载顺序`n$($info.order -join ' → ')`n`n逻辑锁`n$($info.lock)`n`n项目`n$project"
                }
                'Preview' {
                    $info=Invoke-AuthorTool @('preview',$Packs,$project,$state.event,$day,$outDir)
                    Show-AuthorPreview $info.preview $outDir
                }
                'Test' {
                    $info=Invoke-AuthorTool @('test',$Packs,$project,$day,$outDir)
                    $diag=$info.diagnostics | Where-Object key -CEQ $state.event
                    Set-AuthorReport '测试开局完成' "已推进 $($info.tick) 小时，触发 $($diag.fires) 次。选择「预览分支」比较效果。" "事件状态  $($diag.reason)`n`n世界摘要`n$($info.world)`n`n测试存档 test.json 和离线目录 bundle 保存在`n$outDir"
                }
                'Export' {
                    $info=Invoke-AuthorTool @('export',$Packs,$project,$outDir)
                    Set-AuthorReport '本地导出完成' '重读源文件并核对内容锁通过。可把整个导出文件夹放入模组目录。' "导出目录`n$outDir`n`n加载顺序`n$($info.order -join ' → ')`n`n逻辑锁`n$($info.lock)"
                }
            }
            $state.output=$outDir
        } catch {
            Set-AuthorReport '操作未完成' '请检查模组 ID、触发日和效果数值。修改表单后再试。' $_.Exception.Message -Problem
        }
    }

    foreach ($field in $fields) {$ui[$field].Add_TextChanged({Reset-AuthorForm})}
    $ui.Kind.Add_SelectionChanged({Reset-AuthorForm})
    foreach ($action in 'Check','Preview','Test','Export') {
        $ui[$action].Add_Click({param($sender,$eventArgs) Invoke-AuthorAction $sender.Name})
    }
    $ui.Open.Add_Click({Invoke-Item -LiteralPath $state.output})
    $ui.Load.Add_Click({
        $picker=[Microsoft.Win32.OpenFileDialog]::new()
        $picker.InitialDirectory=$Work
        $picker.Filter='工坊表单|form.json'
        try {if ($picker.ShowDialog()) {Import-AuthorForm $picker.FileName}}
        catch {Set-AuthorReport '载入失败' '请选择工坊保存的 form.json。' $_.Exception.Message -Problem}
    })
    Reset-AuthorForm
    if (!$Smoke) {[void]$window.ShowDialog();return}

    function Invoke-AuthorClick([string]$Key) {
        $ui[$Key].RaiseEvent([Windows.RoutedEventArgs]::new([Windows.Controls.Button]::ClickEvent))
    }
    $ui.Kind.SelectedIndex=if ($SmokeTemplate -eq 'mill') {0} else {1}
    $ui.Day.Text='91'
    Invoke-AuthorClick Check
    if ($ui.Details.Text -notmatch 'events.json.*days=') {throw $ui.Details.Text}
    $ui.Day.Text='2'
    $ui.Minimum.Text='5000'
    Invoke-AuthorClick Preview
    if ($ui.Details.Text -notmatch 'conditions not met') {throw $ui.Details.Text}
    $ui.Minimum.Text='100'
    $ui.Grant.Text='35'
    $ui.Heading.Text='冬粮储备计划'
    Invoke-AuthorClick Check
    if ($ui.Status.Text -ne '校验通过' -or $ui.Details.Text -notmatch 'earth-v1' -or $ui.Details.Text -notmatch 'world.base') {throw $ui.Details.Text}
    $original=$state.folder
    $encoding=[Console]::OutputEncoding
    try {
        [Console]::OutputEncoding=[Text.Encoding]::GetEncoding(936)
        Invoke-AuthorClick Preview
    } finally {[Console]::OutputEncoding=$encoding}
    $region=if ($SmokeTemplate -eq 'mill') {'earth:r_fra'} else {'earth:r_gbr'}
    if ($ui.Status.Text -cne $ui.Heading.Text -or !$ui.Summary.Text.Contains($region) -or
        $ui.Cards.Visibility -ne 'Visible' -or $ui.ResultA.Text -notmatch '436 箱' -or $ui.ResultB.Text -notmatch '501 箱') {throw $ui.Details.Text}
    $panel=$ui.Canvas
    $panel.Measure([Windows.Size]::new(1040,694))
    $panel.Arrange([Windows.Rect]::new(0,0,1040,694))
    $panel.UpdateLayout()
    $bitmap=[Windows.Media.Imaging.RenderTargetBitmap]::new(1040,694,96,96,[Windows.Media.PixelFormats]::Pbgra32)
    $bitmap.Render($panel)
    $png=[Windows.Media.Imaging.PngBitmapEncoder]::new()
    $png.Frames.Add([Windows.Media.Imaging.BitmapFrame]::Create($bitmap))
    $stream=[IO.File]::Create("$Work/preview.png")
    try {$png.Save($stream)} finally {$stream.Dispose()}
    Invoke-AuthorClick Test
    if (!(Test-Path -LiteralPath "$($state.output)/test.json")) {throw $ui.Details.Text}
    $ui.Kind.SelectedIndex=1-$ui.Kind.SelectedIndex
    Import-AuthorForm "$original/form.json"
    Invoke-AuthorClick Export
    if ($original -eq $state.folder -or !(Test-Path -LiteralPath "$($state.output)/events.json")) {throw $ui.Details.Text}
    foreach ($file in 'manifest.toml','events.json') {
        if ((Get-FileHash "$original/project/$file").Hash -ne (Get-FileHash "$($state.output)/$file").Hash) {throw "form roundtrip $file"}
    }
    Write-Output 'author window validation, condition, branches, test, reload and export passed'
} finally {Pop-Location}
