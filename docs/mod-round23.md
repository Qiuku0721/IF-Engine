# 第 23 轮 · 资源、本地化与界面扩展

## 接口提案与兼容策略

内嵌文字属于原逻辑文件，直接替换会改变文件锁，也会改变历史记录。沿用独立外观清单，将翻译、静态图片、图标和只读面板作为可选的 resources 包。先固定逻辑版本，再求解外观依赖。外观不兼容时报告冲突，不能借外观约束改变开局。沿用清单 3、内容 API 1。只有启用 resources 的组合升级至编译目录 4，按外观锁封装原始资源并离线复验。无资源时保持目录 2、3 和旧地图入口。

语言仅在本地显示时选择。稳定对象键、原始事件标题、命令、存档、席位权限、协议与房间格式不变。旧程序可移除资源清单后按原锁开局或续档。验证源包和离线目录、回退与覆盖、错误输入、四端摘要、替换前后同令存档、串并行、房间恢复、旧档及图形。

## 先试一局

使用 [README 的启动命令](../README.md)。[港务日报](../packs/sample.bulletin/)可随普通剧本或地图启用。[暮色西港](../packs/sample.dusk/)另依赖港务日报和[西港事件](../packs/sample.relief/)，替换原面板、锚形图标和港口日景，添加事件翻译。地图上的日景与暮色都使用同一组地图颜色和锚点。

1. 在西港样例中按空格结算第一天。甲方应有可用资金 10002、待办 1 项，正文下方出现“西港粮食应急预算”。按 C 切换席位时重新读取可见数据。
2. 按 F2 切换词表。已打开的议案亦采用新译文。按 F3 依次显示按稳定键排序的面板，最后回到原界面。普通桌面另开右侧栏，地图复用现有侧栏。地图按 L 仍可显示当地地名。
3. 面板只读。要实际选择加班或保留资金，使用[事件分支命令](mod-round22.md#用同一份存档试两个选项)。下列示例在无外观包时开局，选择时使用日景，恢复时改用暮色。请从根目录在 PowerShell 7 运行。

~~~powershell
$cli = '.\target\debug\game-cli.exe'
$logic = @('packs/sample.joint','packs/sample.joint/population.toml','packs/sample.diplomacy',
           'packs/sample.foundry','packs/sample.balance','packs/sample.relief')
$day = $logic + 'packs/sample.bulletin'
$night = $day + 'packs/sample.dusk'
$dir = 'output/ui-' + [guid]::NewGuid().ToString('N')
& $cli compile $dir @night
& $cli lock "$dir.lock" @logic
& $cli verify-lock "$dir.lock" $dir
& $cli ui-info en-GB $dir
& $cli hourly 1 "$dir.pending" @logic
& $cli event-choose "$dir.pending" demo:a 1 sample.relief:boost "$dir.chosen" @day
& $cli resume "$dir.chosen" 2 "$dir.night" $dir
& $cli resume "$dir.chosen" 2 "$dir.plain" @logic
(Get-FileHash "$dir.night").Hash -eq (Get-FileHash "$dir.plain").Hash
~~~

最后应为 True。存档不记录语言和面板页码。客户端启动参数 --locale=en-GB 可设置初始语言，默认 zh。带资源时使用一个 --content=编译目录，或为每个源包重复 --content=路径。旧 --atlas 和 --pack 演示入口不负责安装新侧栏。

## 给自己的包添加显示内容

把[清单](../packs/sample.bulletin/manifest.toml)、[资源目录](../packs/sample.bulletin/resources.json)与[中文词表](../packs/sample.bulletin/zh.json)复制到新目录，改为自己的包名与稳定键。只加翻译时 resources.json 只需保留 locales。所有路径相对清单所在目录，沿用包内路径校验。JSON 采用 UTF-8，拒绝重复属性与未知结构字段。

| 输入 | 约定 |
| --- | --- |
| manifest.toml | format = 3、api_version = 1、id、version 和 resources = "resources.json"。可声明 depends、optional、conflicts。与 style、剧本根、逻辑层分开。逻辑包不能依赖外观包，同名包的各版本不能混合两种身份 |
| locales | 语言标签到词表文件。词表为稳定键到非空纯文本的对象。标签使用短横线，首段为 2～8 个英文字母，后续每段 1～8 个字母或数字，总长至多 32。忽略大小写。每条文本至多 4096 字节，不接受控制字符 |
| images 与 icons | 稳定键到静态 PNG 路径。每通道最多 8 位，图片每边至多 2048，图标每边至多 256。按比例适配 288×120 和 40×40 的显示框。整组资源读取量上限 32 MiB，解码为 RGBA 后累计上限 64 MiB，单包最多 512 份资源文件 |
| panels | 面板键到定义。title 是必填文本键，body 是可选正文键。image、icon 引用各自表中的键。rows 至多四行，每行都有 label 文本键和 value，可加 unit 单位文本键。引用在合并后检查 |
| rows 的 value | hour 为开局后经过的小时，treasury 为当前席位可用资金，regions 为视图地区数，pending 为本席待办数。inbox = true 时显示第一条待办、可容纳的选项和可用状态。正文至多三行，长标题与选项会缩小或省略 |
| replaces | 仅列实际覆盖的条目。以 images/完整键、icons/完整键、panels/完整键或 locales/小写标签/完整键为路径，值为上一写入者的包名。清单还要直接 depends 该包。示例见[三项替换](../packs/sample.dusk/resources.json) |

按键逐项查找，依次尝试完整标签、逐段去掉尾部的父标签、zh、已有标题或原键。例如 en-GB 可读 en，未翻译的事件保留原题。地图地点用 Place.id，国家、地区、事件和选项沿用原稳定键。面板可使用自己的键。ui:map、ui:desk、ui:owner、ui:control、ui:stock、ui:routes 等是已有显示位置，完整示例见[英文词表](../packs/sample.bulletin/en.json)。本轮翻译覆盖示例面板、对象和部分界面，旧演示页仍有内嵌中文。没有引入脚本、热更新、任意状态读取或可下达命令的面板。

## 核对来源和版本

- [加载器](../crates/content/src/packs/resources.rs)将资源文件和清单写入 Profile.appearance。resource_manifests 记录资源清单文件名。ui-info 输出解析后的文本、面板、尺寸和各条目的最终来源。content-info 的 appearance 表示包级外观，map.appearance 只比较地图自身样式与地名。单改侧栏时后者可以相同。
- [编译目录](../crates/content/src/bundle.rs)中 ui- 后跟 BLAKE3 摘要的文件保留原始字节，按内容去重。重新加载先验目录索引，再按外观锁读取和复验目录、图片及引用。分发要复制完整目录。逻辑锁只包含 Profile.packs。verify-lock 允许更换合法外观，保留旧版外观须另存对应源包或整个编译目录。
- [客户端](../crates/client/src/panels.rs)使用当前席位视图。切换语言不会发出模拟命令。旧事件内嵌标题和回执保留原文，改写逻辑包内的 events.json 仍会破坏旧锁。
- 两份 1.0.0 样例包内的中英文文案、港口几何插画和锚形、麦穗图标由本轮为 WorkServer 编写和绘制，英文事件说明取自项目西港样例。没有新增外部素材或第三方依赖。项目许可和对外署名仍按[待决事项](open-source.md)处理。

## 2026-12-19 验收

- [工作区完整日志](../output/round23/final.log)通过格式、严格 Clippy、327 项测试、构建、原有 16 类存档、3 个第 17 轮旧档与 18 个图形探针。新增[普通桌面](../output/round23/deskUi.png)、[地图日景](../output/round23/bulletin.png)和[第 24 小时英文议案](../output/round23/dusk.png)。同一开局的[中文议案](../output/round23/zh.png)也显示 10002 资金、1 个待办和两个选项。仍有 Vulkan 验证层与注册表警告。
- [四端脚本](../scripts/verify-content.ps1)对照 [15 组输入](../output/verify-606a7883/content/)的源包、反序和编译目录。无外观、日景、暮色均为开局 a4c2f6f7a98c、逻辑锁 7e08051853fc。两种语言从源和离线目录解析结果一致。上方[示例实跑](../output/round23/guide.log)逐字节匹配。
- [加载测试](../crates/content/tests/compiled/resources.rs)覆盖回退、覆盖、越界路径、非法图片、错误引用、冲突与改过校验和的损坏文件。外观包不能强制逻辑包降级。[客户端测试](../crates/client/src/panels.rs)验证 F2、F3 与换行。
- [串并行与房间](../crates/session/tests/integrated.rs)在 96 小时内多次切换外观并恢复，串行、四线程和房间每小时存档相同。[本机双席 TCP](../output/verify-606a7883/content/dusk-tcp/)使用原包建局，收到选择后重启，改用暮色目录恢复。两席使用不同外观，重发、可见性和复核无差异，第 48 小时导出与原房间及单机档相同。未做异机验证。
- [兼容复验](../output/round23/legacy.log)读取上轮 12 份编译目录。只改副本 en.json 后外观文件摘要变化，逻辑锁不变。普通剧本第 2 天和西港两条分支第 3 天与上轮存档相同。[发布版续跑](../output/round23/replay90.log)从上轮选择后和本轮第 3 天分别恢复至第 90 天，两条路线都与上轮直跑相同。
- [原有长局](../output/round23/soak.log)覆盖 8 组全年、S/M/L、固定和增长 1827 日及四席全年。短回归 26 份、长局 14 份固定结果全部相同。长局仅衡量原有模拟场景，未测试大规模贴图渲染。另存[源码 ZIP](../output/round23/WorkServer-round23.zip)和[逐文件校验清单](../output/round23/round23.sha256)。
