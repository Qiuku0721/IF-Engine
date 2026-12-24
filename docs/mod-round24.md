# 第 24 轮 · 本地模组管理器

## 设计与兼容提案

单独的逻辑锁可复核存档，但不能表达用户主动选择了哪些包，也无法在源包升级后恢复原来的外观。把偏好写进存档会影响旧档与房间。改用独立的本地配置格式 1，保存直接选择、实际加载次序、清单文件名、精确版本、逻辑和外观文件摘要及开局，随配置保留完整离线编译目录。规则由已有包和清单决定。每次编辑或更新另存新配置，验证通过后由用户切换。失败保留原配置和当前选择。

沿用清单 1～3、内容 API 1、编译目录 2～4、旧地图、现有存档和房间协议。旧程序可直接使用配置下的 bundle。复用已有依赖排序、字段冲突检查和内容编译，先固定逻辑再解析外观。测试普通和地图开局、同版不同日期、依赖回溯与冲突、启停和切换、升级后离线恢复、源包漂移、损坏输入、四端与原有回归。

## 在窗口里开一局

Windows 上准备 PowerShell 7 和[项目工具链](../CONTRIBUTING.md)。双击 [mod-manager.cmd](../scripts/mod-manager.cmd)，缺少程序时会先编译。程序已有但源码更新时请先按 README 重建。也可在项目根目录运行下面的脚本，两个目录都可以换成自己的路径。

~~~powershell
.\scripts\mod-manager.ps1 -Packs packs -Store output/mod-profiles
~~~

1. 勾选 `sample.relief` 和 `sample.dusk`，点击“检查组合”。悬停可看到清单位置、必需和可选依赖。筛选保留隐藏项的勾选。右侧按实际顺序列出 2 个直接选择、6 个依赖。含 6 个逻辑包和 2 个外观包。
2. 输入新配置名 `harbour`，点击“另存为新配置”，再点“切换”。核对顶部当前配置后点击“启动当前配置”。按空格结算一天，西港议案应有两个选项。语言和面板操作见[资源指南](mod-round23.md)。
3. “清空勾选”只改左侧草稿。“复制勾选”从下拉框指定的快照取直接选择，按原版本和清单匹配。检查和另存会读取当前源包，重新解析间接依赖。需保留原锁进行增删时，用下方 `mods edit`。要直接恢复旧版，请在下拉框选中它并切换，无需源包。

[窗口实测](../output/round24/launcher/harbour.png) · [冲突提示](../output/round24/launcher/conflict.png) · [启动后的西港议案](../output/round24/launcher/managed.png)

## 复现、解决冲突和续原档

以下 PowerShell 示例中的第二次编辑会替换包。第一次编辑应失败，保留错误用于核对。两份 [快运补丁](../packs/sample.express/patches.json) 和 [地方运输补丁](../packs/sample.local/patches.json) 各自可用。原剧本磨坊至北港的粮运线路容量为 60，快运改成 90，地方运输改成 40。同时选择会定位到 `lanes/base:mill>base:port/capacity`，并报告两个包、文件和数值。输入顺序不能消除冲突。

~~~powershell
$cli = '.\target\debug\game-cli.exe'
$store = 'output/mods-' + [guid]::NewGuid().ToString('N')
& $cli mods create packs $store express sample.express
& $cli mods switch $store express
& $cli hourly 1 "$store/day1" $store
& $cli mods edit packs $store express both +sample.local
if ($LASTEXITCODE -eq 0 -or (Test-Path "$store/set-both")) { throw '未能拦截冲突' }
& $cli mods profiles $store
& $cli mods edit packs $store express local -sample.express +sample.local
& $cli mods switch $store local
& $cli mods switch $store express
& $cli resume "$store/day1" 1 "$store/day2" $store
& $cli hourly 2 "$store/direct" packs/base packs/sample.express
(Get-FileHash "$store/day2").Hash -eq (Get-FileHash "$store/direct").Hash
~~~

预期最后为 True。冲突时没有生成 both，当前配置仍是 express。local 改了逻辑，不能续 express 的存档。要有意覆盖时，作者须直接依赖上一写入者，并在相应补丁中声明 `"replaces": "sample.express"`，另起版本再验证。两个整套经济定义仍须二选一。详见[字段覆盖](mod-round21.md)和[外观替换](mod-round23.md)。

## 固定版本与加载顺序

[命令行](../crates/cli/src/mods.rs)运行 `game-cli mods help` 可查看全部参数。下例接着使用上方的 $store。

~~~powershell
& $cli mods list packs
& $cli mods check packs sample.freight
& $cli mods create packs $store early 'sample.northsea#manifest.toml'
& $cli mods create packs $store late 'sample.northsea@1.0.0#late.toml' sample.contrast
& $cli mods show $store late
& $cli mods verify packs $store late
& $cli mods create packs $store day sample.relief sample.bulletin
& $cli mods edit packs $store day night +sample.dusk
& $cli mods update packs $store night refreshed
& $cli mods switch $store night
foreach ($program in 'game-cli','game-client','game-server','game-peer') {
    & ".\target\debug\$program.exe" content-info $store
}
~~~

| 操作 | 选择规则 |
| --- | --- |
| list、check | 扫描指定目录下每个一级子目录内的 `*.toml`，无效清单单列在 errors。按包 ID 选择，可带精确版本 `@1.0.0` 和文件名 `#late.toml`。同 ID 同版本有多个候选时必须明确清单，文件名也相同则先移走重复副本。检查会完整编译，不落盘 |
| create | [求解器](../crates/content/src/packs/mods.rs)按待选包 ID 排序，先尝试高版本，依赖不符、声明冲突或成环时回溯。只补必需依赖，已选的可选依赖也约束版本和顺序。最终恰有一个剧本根。内容校验失败直接报告，避免用低版本掩盖补丁错误 |
| 外观 | 先完成逻辑求解，然后添加外观及其外观依赖。外观依赖的逻辑必须已选，不能偷偷引入或降级。只勾暮色时须再选西港事件包。换合法外观仍能读同一逻辑档 |
| edit | `+ID` 加入直接选择，`-ID` 停用。仍有使用者时会给出依赖关系，须一起停用或保留依赖。没有使用者的间接依赖自动移除。保留的包必须与旧锁一致，不能通过编辑悄悄升级 |
| update、verify | update 按原直接选择重新求解，接受新版或改动后的内容并另存，显式指定的精确版本和文件名仍有效。verify 按原锁重建并比较逻辑、外观、文件、顺序和开局。旧 `verify-lock` 继续只验证逻辑 |
| profiles、show、switch | 列出本地配置和当前名称，查看指定或当前配置，或验证并切换。名称使用小写包名规则，每段以小写字母开头，可含数字、下划线，允许用点分段。不能覆盖重名配置。切换不影响运行中的会话 |

## 配置文件和迁移

[存储实现](../crates/content/src/packs/mods/store.rs)在新临时目录写入 `profile.mods`、`bundle/` 和 `snapshot.json`，重新加载验证后发布为 `set-名称/`。格式 1 的 profile.mods 为 JSON，含 requested、order、manifests、packs、appearance 和 scenario。逻辑和外观锁均保留版本、API 及文件 BLAKE3 摘要。日期、种子和内容规则随清单与编译结果固定。没有另设运行时规则开关。snapshot.json 绑定配置和编译索引，用于检测文件损坏，不验证作者身份。

四端共用 [Content::load](../crates/content/src/bundle.rs)。传入配置库目录会读取 `active.mods`，传入 `$store/set-night` 直接指定配置。切换前先验证目标，再以同目录临时文件替换当前名称。首次保存后须切换一次才有当前名称。读取快照无需重新扫描源包。旧程序可用 `$store/set-night/bundle`。与他人共享时仅分发有权分享的编译目录，单独保管存档、房间目录和席位凭据。

窗口依赖 Windows WPF，默认目录在忽略区。每份配置独立保存离线内容，会占用额外磁盘空间。配置检查同步执行，大地图可能需要等待。没有联网下载、运行中换包、自动迁移存档或房间自动建配置。图形主菜单和房间匹配分别在第 27 和 32 轮。

## 2026-12-19 验收

- [完整回归](../output/round24/final.log)通过格式、严格 Clippy、337 项工作区测试、构建、原有 16 类存档、3 个第 17 轮旧档和 19 个客户端图形探针。新增 [9 项管理器测试](../crates/content/tests/compiled/mods.rs) 和 [1 项会话测试](../crates/session/tests/integrated.rs)。[发布长局](../output/round24/soak.log)覆盖全年矩阵、S/M/L、固定与增长 1827 天、四席全年。短回归 26 份、长局 14 份固定结果一致。
- [四端脚本](../scripts/verify-content.ps1)对照 [15 组开局](../output/verify-23d609f1/content/)的源包、反序输入、编译目录、当前配置及指定快照。无外观、日景、暮色的开局摘要均以 a4c2f6f7a98c 开头，逻辑锁以 7e08051853fc 开头。窗口离屏验证筛选、冲突、另存、复制、切换并实际启动隐藏客户端。第 24 小时中文议案截图与上轮逐字节相同。仍有 Vulkan 验证层和注册表警告。
- [启停与更新脚本](../scripts/verify-mods.ps1)验证[运力冲突](../output/verify-23d609f1/content/manager/field.log)、[错误存档](../output/verify-23d609f1/content/manager/wrong-save.log)、外观和逻辑漂移、禁用与恢复。在副本安装丰收包 0.2.0 后仍能复核 0.1.0，另存升级并移走整个源目录后还能切回 0.1.0。[指南实跑](../output/round24/guide.log)的存档比对为 True。
- 三种外观组合在 96 小时内多次恢复，串行、四线程与房间逐小时一致。[本机双席 TCP](../output/verify-23d609f1/content/profile-tcp/)首次试跑发现 PowerShell 将单个配置路径按字符展开，[房间脚本](../scripts/verify-room.ps1)改为显式字符串数组后，全套重跑通过。主机从无外观配置建局，重启后用暮色配置导出的编译目录恢复，第 48 小时与原始包房间和单机存档相同。未测异机与公网。
- [上轮兼容](../output/round24/legacy.log)复核第 23 轮 15 份离线目录、普通剧本第 2 天及西港两个选项第 3 天。[发布版续局](../output/round24/replay90.log)分别从上轮选后档和本轮第 3 天档跨外观恢复至第 90 天，与上轮相同。保留[源码 ZIP](../output/round24/WorkServer-round24.zip)和[逐文件 SHA-256](../output/round24/round24.sha256)。
