# 第 26 轮 · 北海样例与余烬群岛

两套独立剧本共用清单、命令行工坊、管理器、模拟和服务器。北海使用已有的地图、战区与科技，余烬群岛只用自己的三份文件。每次选择一个剧本根。两个包都没有外部依赖。

## 免编译复验

在 Windows x64 上将 official.channel.zip 或 ember.isles.zip 解压到可写的新目录。在该目录用 PowerShell 7 执行下面的命令。两个压缩包各自带齐源包、命令行程序、独立服务器、双席客户端与示例房间配置。无需 Rust、源码仓库或图形客户端。

~~~powershell
.\play-scenario.ps1
~~~

脚本会显示议案的两条路线、库存和终局文件校验值。它会启动本机回环房间，在命令已入队、尚未执行时强制结束本次启动的三个进程，再恢复、重连、重发和对照。每次运行创建单独的 run-* 目录。preview/report.json 记录两个分支，tcp/room-restored.json 是重启后导出的第 48 小时世界。不要分享 tcp/network 下的席位凭据和房间检查点。工具包只供本机测试，未对外发布。

## 两套开局

| 项目 | 北海 · 里尔粮站 | 余烬群岛 · 雾港供水 |
| --- | --- | --- |
| 包 ID 与版本 | official.channel 1.0.0 | ember.isles 1.0.0 |
| 仓库中的源入口 | packs/sample.northsea/channel.toml | packs/ember.isles/manifest.toml |
| 工具包中的源入口 | packs/official.channel/channel.toml | packs/ember.isles/manifest.toml |
| 地图版本、尺寸 | northsea-1，957 × 637 | embers-1，240 × 156 |
| 国家、陆区 | 5 国、50 陆区 | 3 国、5 陆区、3 座岛 |
| 日期、时长、种子 | 1939-09-01，90 天，42 | 1887-04-01，30 天，731 |
| 房主、第二席 | ns:fra、ns:bel | ember.isles:aurora、ember.isles:coral |
| 议案键 | official.channel:stores | ember.isles:drought |
| 第 1 小时选择 | 调入 12 箱或磨坊增开夜班 | 清洗凝露网或开封应急水窖 |
| 初始 → 选择后 → 第 2 天末 | 调拨 84 → 96 → 92，夜班 84 → 84 → 88 | 清洗 22 → 18 → 34，开窖 22 → 32 → 40 |
| 双席复验选项 | official.channel:mill（序号 1） | ember.isles:condense（序号 0） |

工具链为 Rust 1.91.1 x86_64-pc-windows-gnu，清单格式 3，内容 API 1，地图源格式 1。两套内容均使用命名效果、存档格式 16 和 rules-v1.0/mod-16。下表为 game-cli content-info 返回的剧本与逻辑锁，以及双席选择后第 48 小时的世界摘要。源文件换行或清单改名也会影响锁。存档文件的 SHA-256 与这些摘要含义不同。

| 摘要 | 北海 | 群岛 |
| --- | --- | --- |
| scenario | c971eb25e81f992c62e5af30ac9dc89a1a8796ae8efc9d9a280840e78221e8a3 | b9d31421fafc688f013164a964f6c85c4d8142f7d5b11a21c6920919bcdb0fe4 |
| lock | 82fdfd78d14431c99e6118a0851ce897898c6f5be7c3b09ecdfaa5110d3593e4 | 95ad893ad233ebcb0ec0857d310f5e76339ee55f225e170191fb78b201d0790f |
| world | 9b13b40e865828542287d8fa21e5f910a1ef670e65115af3a6e16706c8a0727c | 2fb102a5802963486a21248c690c4dd06e520f164c46ae3279153481c7067d2f |

## 从仓库复现隔离安装

在项目根目录执行。脚本使用新的输出路径，保留原 packs 及已有存档。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
.\scripts\verify-scenarios.ps1
.\scripts\package-scenarios.ps1
~~~

1. verify-scenarios 在空的 live/packs 下导出北海。导出只复制清单和实际参与编译的文件，重读校验锁。用 mods list 确认只有一个根。比较源清单、测试编译目录、预览编译目录和配置在 game-cli、game-client、game-server、game-peer 四端的摘要。图形探针从配置进图并推进一天。
2. 不答复议案，比较直达第 2 天末和第 1 天末存读档。另在第 0 小时日初开出议案，第 1 小时答复。房间从源码开局，重启后读编译目录，两个席位分别使用源码和编译目录。检查重发只结算一次、效果来源和对方不可见。比较第 48 小时房间、单机和工坊分支的存档，再用本地配置续到第 3 天。
3. 进程退出后，将整个 live 目录更名为 channel，连同编译缓存、配置和存档一起移出运行目录。重新建立空 live，仅导出群岛，重复上述流程，最后归档为 isles。用群岛配置读取北海档和房间均应报告缺少 official.channel。两个目录下的 summary.json 含精确版本、文件摘要和地图签名。
4. package-scenarios 生成两个独立免编译包。play-scenario 额外对每个选项从第 2 小时和第 48 小时分别续到终局，核对文件。服务器对照到第 48 小时，终局由单机模拟。均未测试异机、弱网或公网。

## 制作自己的根包

从群岛的副本入手。先改 manifest.toml 的 id，再统一替换地图、议案内的对象前缀以及本机房间中的国家键。地图的 features、geometry、history、places、cells、lanes、units 互相引用。向量坐标为像素的千分之一，地名锚点用整像素。用 style.labels 给地区、国家及主物资命名。议案在 cistern.json 中用库存条件和命名效果，按完整键排序选项。可先改开局库存观察门槛，雾港达到 25 时不再触发。修改后请重新编译并开新局。

下面在源码仓库中用一套命令操作两个原始项目。可将项目路径换成自己的工作副本。author check 会列出国家、地区、资源、日期、事件和实际清单。仅用工坊的命令行处理完整地图，窗口表单仍用于磨坊和西港两个扩展模板。

~~~powershell
$cli='.\target\debug\game-cli.exe'
$out='output/my-scenarios-'+[guid]::NewGuid().ToString('N')
foreach ($project in 'packs/sample.northsea/channel.toml','packs/ember.isles') {
    $c=& $cli author check packs $project | ConvertFrom-Json
    $dir="$out/$($c.order[0])"
    & $cli author export packs $project "$dir/source"
    & $cli author test packs $project 1 "$dir/test"
    & $cli author preview packs $project $c.events[0].id 1 "$dir/preview"
    & $cli resume "$dir/test/test.json" 1 "$dir/day2.json" "$dir/test/bundle"
    & $cli content-info "$dir/test/bundle"
}
~~~

用管理器单选 official.channel 或 ember.isles。也可以在项目根目录运行以下任一行。

~~~powershell
.\target\debug\game-client.exe --content=packs/sample.northsea/channel.toml
.\target\debug\game-client.exe --content=packs/ember.isles
~~~

## 迁移与兼容

旧北海开局需分别选择 manifest.toml、battle.toml 和 technology.toml。新 channel.toml 直接声明日期、种子、名册替换、战区和科技，保留旧地图及全部原有对象键，新增 ration.json。迁移测试逐项对照原剧本、地理、名册、战区和科技。原始文件共用一份，导出后只需五个文件。旧档继续使用原清单组合。不能把同目录的默认 manifest.toml 当成 channel.toml，也不要同时勾选两个根。

独立剧本无需 base、北海或联合演练。国家、地名、单位、物资、两条运输线和议案全部在自身包内。房间设置独立保存在 docs/examples 下，席位邀请只在运行时生成。样例快捷方式和旧工坊模板仍引用原内容。显式地图入口使用当前剧本的席位、地名与主物资。主菜单、通用事件交互和多人大厅属于后续客户端轮次。北海沿用原型资料，群岛为架空地图，来源保留 checked 状态，未通过正式地图发布审校。
