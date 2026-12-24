# 第 25 轮 · 事件工坊与模组作者指南

> 此页保留第 25 轮的旧模板和测试结果。当前安装包、依赖、触发日和分支结果以[43.7 作者指南](author-guide.md)为准。

## 不安装 Rust，做一条能玩的议案

使用 Windows x64 和 PowerShell 7。将本地工具包 WorkServer-Author25.zip 完整解压到可写目录，双击根目录的 **Start.cmd**。也可在解压目录中运行 `.\scripts\mod-author.ps1`。命令行程序为同目录下的 game-cli.exe，能独立读取模板和模组。工具包自带磨坊、西港的必需内容，不需要游戏源码、编译工具链、网络或运行中的服务器。

1. 选「磨坊」，把模组 ID 改成 `studio.mill`，标题填「冬粮储备计划」。触发日填 2，最低库存填 100，A 填 35，B 填 5000。点击「保存并校验」。开局共 8 天，加载顺序为 base → studio.mill。
2. 点击「预览分支」。第 1 天末库存为 101 箱，满足条件。第 24 小时的日初阶段开出议案，第 25 小时起可以选择。两条路线从同一份存档分别提交命令，第 3 天末结果见下表。
3. 点击「测试开局」。从头运行至第 2 天末，不替玩家选择。核对 48 小时、触发 1 次。点击「打开工作目录」可看到 test.json、report.json 和离线开局 bundle。测试使用正式模拟引擎，在窗口内展示结果，无需图形游戏客户端。
4. 点击「导出本地模组」，再点「打开工作目录」。这次打开的是 export 开头的新目录。它只含 manifest.toml 和 events.json。将整个目录放入本地 packs 下即可用管理器按 ID 选择。若已装有同 ID 同版本副本，请先把旧版移到其他位置保管。没有自动安装、切换或上传。
5. 将最低库存改成 5000 再预览，应看到条件未满足以及实际的 101 箱。把触发日改成 9 再校验，应定位到 `studio.mill/events.json` 的 `studio.mill:supply` 和 `days`。改回 2 和 100 即可继续。

| 选择 | 选择后库存 | 第 3 天日产 | 第 3 天末库存 |
| --- | ---: | ---: | ---: |
| A 立即补 35 箱 | 136 | 100 | 336 |
| B 连续两天增产 50% | 101 | 150 | 401 |

每次改动表单后首次执行操作，会在 `output/author/draft-日期时间-编号/` 下另存一份。project 是可编辑的源包，form.json 记录表单。用「载入表单」重新打开 form.json 可另存下一版。直接编辑过 project 的作者请使用下方命令行，表单不会反向解析手写的 JSON。工作目录可用脚本参数 `-Work` 更改，依赖目录可用 `-Packs` 更改。工具包的使用范围为本地开发和验证，项目许可待定。

## 用命令行复现

在解压目录中用 PowerShell 运行。仓库开发者从项目根目录运行时，把第一行换成 `$cli = '.\target\debug\game-cli.exe'`。每次选一个新输出路径，失败时先看退出码与错误文字。

~~~powershell
$cli = '.\game-cli.exe'
$dir = 'output/example-' + [guid]::NewGuid().ToString('N')
& $cli author new mill studio.mill "$dir/project" 2 100 35 5000 '冬粮储备计划'
& $cli author check packs "$dir/project"
& $cli author test packs "$dir/project" 1 "$dir/test"
& $cli author preview packs "$dir/project" studio.mill:supply 2 "$dir/preview"
& $cli author export packs "$dir/project" "$dir/local"
& $cli content-info packs/base "$dir/local"
(Get-FileHash "$dir/test/test.json").Hash -eq (Get-FileHash "$dir/preview/before.json").Hash
~~~

最后一行应为 True。以原始 UTF-8 源文件运行，开局摘要为 `c2ce78ed566b7e823231e9a5a7b8b57153953d530ee15bbaf1f5b76f0079bd9e`，逻辑锁为 `e0917429466a3b9ec9011139ca1a6e0d608070ae2808585fadbf94c6e0030b2e`。改动文件，包括空格或换行，都会影响文件锁。另存新版本、重新开局，保留原 bundle 续旧档。

| 命令 | 参数及产物 |
| --- | --- |
| author new | 模板名、包 ID、新目录。可再给出完整的触发日、最低库存、库存增减、产量基点和标题。省略整组时默认为第 2 天、0、20、5000 和模板标题。生成后仍须校验 |
| author check | 依赖目录、项目目录。读取项目下的 manifest.toml，检查引用并实际构造初始世界。返回天数、地区和物资键、事件列表、加载顺序、开局摘要与逻辑锁 |
| author test | 依赖目录、项目目录、完整天数、新目录。0 表示只开局。导出并重读 bundle，写入 test.json 和 report.json。诊断包含触发次数、最近检查时刻、原因和条件取值 |
| author preview | 依赖目录、项目目录、事件全键、目标日、新目录。保存前一日末 before.json，逐小时搜索目标日首次新开的待选实例。无需指定席位和实例号。保存 pending.json、每个可行选项的 branch-序号.json、报告和 bundle |
| author export | 依赖目录、项目目录、新目录。只复制项目自身参与内容锁的文件，再从副本复编、核对锁和开局。依赖仍须单独安装。不会复制旁边的草稿、未引用的备注、测试档或房间文件。所有写目录的命令都拒绝已存在的目标 |

模板 `mill` 依赖 `base@^0.1`，用 base:mill 的 base:grain。模板 `harbor` 依赖 `sample.balance@^1`，使用 90 天地图上 demo:west 的 demo:food。两者均可省略全部表单参数。用下面的命令试第二套内容。

~~~powershell
& $cli author new harbor studio.harbor "$dir/port"
& $cli author preview packs "$dir/port" studio.harbor:supply 2 "$dir/routes"
$report = Get-Content -Raw "$dir/routes/report.json" | ConvertFrom-Json -AsHashtable -Depth 100
$report.preview.branches | ForEach-Object {
    "$($_.option.key)  $($_.result.daily.flows.'demo:food'.produced)"
}
~~~

默认选项的西港日产分别为 6 和 9。每个选项的 option 含可用性、原因、展开效果及适用时的来源。immediate 为选择并推进一小时后的结果，result 为次日末或剧本结束时的结果，industry.stock 指主物资库存。延迟事件可能发生得更晚，使用 `resume` 继续模拟。不会强开议案、跳过余额检查，或替玩家答复后续事件。不可用选项只列 skipped。没有新待选项时查看 day.json、diagnostic 与 records，自动事件和通知不会生成选择档。测试与预览在本机同步运行，大图和较晚日期需要更多时间与空间。

## 字段速查

清单 TOML 使用 `format = 3`、`api_version = 1`。模板的 `version` 为 1.0.0，`depends` 是必需依赖数组，`extensions = "events.json"` 指向含 rules 的 JSON。清单里的独立 rules 路径用于旧产量表。相对文件须位于包内。模组 ID 长度上限 100，每段用小写字母开头，后接小写字母、数字或下划线，段间用点。对象全键为 `包名:局部名`，总长不超过 128，局部名只用一段。格式 3 拒绝重复 JSON 键，未知字段也会报错。

| JSON 字段 | 填写方式 |
| --- | --- |
| rules.events、variables、library | 事件数组、包内整数初值表、可选规则库。库支持 conditions、effects、region_state。事件和库的定义键使用自己的包名前缀 |
| narrative_limit、narrative_gap_days | 议案次数预算和最小间隔天数。合并的规则包须一致。模板为 5 和 10，上限分别为 10000、36500 |
| id、root、title、region | 唯一事件键、同组议案根键、1～512 个 UTF-8 字节的标题、剧本地区全键。同政府同根已有待选项时不再开出 |
| hook、kind | day_start 日初、delivery 交割、day_end 日末。agenda 议案、crisis 危机需要选择。automatic 自动执行事件效果，notice 通知，alert 提醒 |
| days、every_days、cooldown_days | 首尾均含的日期区间，从 1 开始且不得超过剧本天数。检查间隔为正整数，冷却按上次触发后经过的天数计算 |
| max_fires、priority、lifetime_days、scheduled_only | 次数 1～10000，优先级 0～65535 且大者先执行，待选有效期 1～36500 天。scheduled_only 默认 false，设为 true 时依赖排期 |
| when、valid_while | 触发条件、持续有效条件。后者默认 always。可用 compare 配合 query、op 和整数 value。比较符 eq、ne、lt、le、gt、ge。支持 all、any、not、controller、chance、named |
| options | 议案或危机用 2～8 个选项，每项填 id、title、when、effects。至少两个可行选项的展开效果不同才开出选择。序号从 0 开始，按选项全键排序 |
| effects | resource 用 region、resource 和非零 delta。production 用 region、resource、basis_points（−10000～1000000）、days（1～36500），可选 cap。每组展开最多 64 个实际效果 |

规则库还支持以 named 引用条件、invoke 调用效果组、schedule 排期及按地区持久化状态。需要研究更多条件和效果时，源码仓库中的 docs/mod-round22.md 和 packs/sample.relief 给出了两层调用、延迟复核和效果来源的完整例子。用 `author preview packs packs/sample.relief sample.relief:policy 1 新目录` 可检查手写项目。工坊在出现议案后第一小时做选择，旧指南是在第 24 小时答复，两种选法生效起点不同。

## 定位问题与兼容范围

- 格式错误先看路径、行号和列号。语义错误按事件全键、选项键、字段和展开位置查找。比如把第一项效果的 resource 改成 base:missing，错误中应有 events.json、studio.mill:supply、studio.mill:grant 和 base:missing。用校验成功时列出的物资键修复。
- `conditions not met` 时对照 diagnostic.values 与门槛。`fewer than two feasible options` 时检查两个选项的条件、库存、现金、控制权和展开效果是否相同。没有 last_evaluated 时先查日期窗口、阶段、排期与冷却。
- 依赖目录按管理器规则扫描各一级子目录的 TOML。显式指定的项目仅在这次操作中取代同 ID 的安装版本。其余依赖正常求解。项目不声明剧本根或通向剧本根的依赖时无法开局。检查缺包时用 `game-cli mods list packs`。
- 工坊表单专用于上述两条路线的模板。手写事件、更多选项和其他剧本用命令行。未增加可执行脚本、网络发布、运行中换包或存档迁移。原有内容 API、编译目录、管理器配置、存档和房间协议均保持原样。

