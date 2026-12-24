# 第 21 轮 · 七系统定义与字段补丁

## 接口提案与迁移

第 20 轮能载入一整套系统文件，但替换整份名册或经济表会覆盖别人的内容。逐系统再引入一套文件格式也会重复依赖解析和冲突处理。本轮选择在清单格式 3 沿用 definitions 与 patches，按表注册稳定身份、可写字段和原有 Rust 数据类型，所有系统共用一次最终引用校验。旧清单 1、2 可与新包同用，旧包不必重写。

只在含格式 3 逻辑包的组合中输出编译目录 3，保存定义文件与字段写入链。现有编译目录 2、旧地图、内容 API 1、协议 1、房间 1 和模拟存档沿用原语义。来源不进入模拟摘要，文件原始字节仍入锁。改写清单或追加逻辑包要重开，旧局仍用原文件和原锁。旧程序需要升级后才能读新清单与新目录。

验收包括普通剧本与地图、外部包增改国家、装备、科技和建筑、七系统交叉引用、错误定位、显式覆盖和来源恢复。复跑四端、串并行、房间、旧档、渲染与长局，并核对原有 40 份固定结果。

## 从一条产线看来源

在项目根目录用 PowerShell 7 和本轮程序运行。先看 [sample.foundry](../packs/sample.foundry/definitions.json) 和 [sample.balance](../packs/sample.balance/patches.json)，再读编译结果。命令创建一个新目录，不改动源包。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
$cli = '.\target\debug\game-cli.exe'
$packs = @('packs/sample.joint','packs/sample.joint/population.toml','packs/sample.diplomacy',
           'packs/sample.foundry','packs/sample.balance')
$dir = 'output/foundry-' + [guid]::NewGuid().ToString('N')
& $cli compile $dir @packs
& $cli check $dir
$data = Get-Content -Raw "$dir/content.json" | ConvertFrom-Json -AsHashtable -Depth 100
$data[1].trace.definitions['economy.lines/demo:west_line']
$data[1].trace.changes['economy.lines/demo:west_line/priority'] | Format-Table
& $cli hourly 1 "$dir.day1.json" $dir
& $cli resume "$dir.day1.json" 3 "$dir.day4.json" @packs
& $cli inspect "$dir.day4.json"
~~~

西岸产线由 `sample.joint/joint.json` 提供，原优先级为 10。铸造包改成 12，平衡包再改成 15。第二次补丁必须在清单 `depends` 直接声明上一写入包，并在补丁写 `"replaces":"sample.foundry"`。可选依赖、传递依赖、声明替换原定义包都不够。同包重复写同一字段也会失败。初次修改无需 replaces。冲突时删除一处写入，或者明确依赖并覆盖最后一次补丁。

~~~json
[
  {"table":"economy.lines","id":"demo:west_line","field":"priority","value":15,"replaces":"sample.foundry"}
]
~~~

`check` 的 Profile 中，`sources` 仍给出对象所有者及字段最终写入包，`trace.definitions` 记录定义的包和相对文件，`trace.changes` 按字段记录每次写入的来源、前值和新值。通用库存或线路从唯一变成多物资时，早先的写入链随原对象转至 `@物资` 全键。重新打开目录检查文件哈希、来源文件是否在锁内、前后值衔接、写入次序与最后写入包。编译结果不含原作者文件，文件校验不能证明作者身份。复查作者输入仍须对原包执行 `verify-lock`。

## 如何声明

[清单](../packs/sample.foundry/manifest.toml)使用 `format = 3`、`api_version = 1`。格式 3 JSON 拒绝重复属性名。按原有版本求解和依赖顺序载入，纯外观包不能写逻辑。通用表仍沿用[上一轮的规则](mod-round20.md)。系统名带点，`definitions` 文件为表名到数组的对象，`patches` 为补丁数组。系统底表来自完整地图层、普通扩展或既有初始化。先收集底表，再按各包的顺序在每张表上执行追加和补丁，同包先追加后补丁。每次系统写入都按目标 Rust 类型解码，最后一次性复验完整开局。补丁目标须已存在，跨表引用可在最终组合中补齐。地图底层仍须通过第 20 轮构建器的校验。

- **新对象**有自己的 `id`，用包名前缀。角色、地区、物资、模板或合同等既有对象的附属记录用被引用对象的全键。禁止用数组下标、去掉命名空间的后缀、字段路径或整表替换。
- **列表**按原行格式追加。默认以 `id` 定位，例外见下表。多个身份字段按所示顺序用 `>` 拼接为补丁 id。所有身份字段只读。
- **字典**把字典键写为 `id`，其他字段与原记录相同。下表标 `*` 的字典使用 `{"id":"键","value":值}`，修改时写 `field = "value"`。数组、用料表和工程效果等复合字段按整个字段写入。
- **设置**使用固定 id `opening`，只开放列出的字段。外交允许在有战区而未装外交层时用 `diplomacy.settings` 新建此行。其他设置须已有相应系统。完整参照见[注册代码](../crates/content/src/packs/systems.rs)。

| 系统与前缀 | 列表 | 字典 |
| --- | --- | --- |
| 政治 `politics` | factions、parties、persons、interest_groups、regions 按 region、laws 按 group、appointments 按 country>role | — |
| 经济 `economy` | payments | funds*、budgets、load*、sites |
| 人口 `population` | — | adults*、regions、needs* |
| 陆军 `army` | units、roads 按 from>to | templates、commands、postings、open_crossings* |
| 陆战 `battle` | — | profiles、ground、depots* |
| 联合 `joint` | — | sectors、bases、beaches*、platforms、forces、shipping* |
| 工业 `economy` | recipes、lines | — |
| 工程 `engineering` | projects | budgets、builders*、recipe_groups*、damage* |
| 科技 `technology` | projects、institutes 按 region、agreements | presets、starting_plans*、models、issue* |
| 后勤 `freight` | edges、obligations 按 contract | ports、fleets*、terms |

| 设置表 | 可写字段 |
| --- | --- |
| population.settings | satisfaction_days、adaptation_days、demobilization_days、recovery_days、transport_load_per_worker |
| engineering.settings | refit_days、retained_bp、dismantle_days、install_days、proficiency_start、proficiency_gain、maintenance |
| battle.settings | sides、start_tick、end_tick、delivery_limit、occupation_output_bp |
| technology.settings | ahead_bp_per_day、pilot_days、conversion_days、tooling_cost、tooling_spares、delivery_kmh、delivery_capacity |
| joint.settings | preparation、repair_points、repair_cost、repair_spares |
| diplomacy.settings | opening_goal、require_licenses、require_transit |

## 交叉引用与边界

1. 国家仍以 `countries` 稳定键加入。新国家的开局现金、工业预算、工程预算和施工人力分别按国键注册。样例的商港联盟为第 3 个国家，没有初始领地，原来两个国家保留席序。人物所属党派、国籍、职务和在任期一起校验。地区支持含无党派须合计一百万。有年龄表时，简表成人数若共存，须与相同地区工作年龄人数一致。
2. 电台的物资键也是型号键。载重、独占配方、工程配方组、研究前置、模板和初始库存分别注册。初始库存不授予生产许可。地图原包仍自动生成非零许可付款。外包追加付费许可须同步给出同 ID、首日、双方和金额一致的 `economy.payments`，免费许可不得残留同 ID 扣款。
3. 建筑使用工程项目的 `build` 效果。车间消耗钢材和现金，增加机器、岗位和电力。陆军增编要同时登记名册和编制，有战区要提供模板战斗配置，有科技要明确配发。舰机继续检查平台、基地容量和服役人力。后勤用 `contracts`、`freight.terms` 与运输网络组合，保留货权、托管和连通性检查。
4. 外交开局关系由当前双边战区、目标、许可与通行要求共同定义。补丁不代玩家签字、授权 AI 或制造额外战区。建筑、装备、条款仍使用已有模拟规则。脚本效果和模组持久状态归第 22 轮，本地化与通用显示资源归第 23 轮。

## 验收记录

- [系统表测试](../crates/content/tests/compiled/systems.rs)新增 11 项，覆盖旧普通扩展与新表混合、重名、越界、错误类型、复合键、名册与战斗配置、前置环、未知配发、岗位、成员与许可付款。测试还重新计算编译文件校验值，确认无法掩盖不连贯的写入链。
- [新样例摘要](../output/round21/summary.json)的开局摘要以 `65eabba69adf` 开头，包锁以 `c81b0a60c6b7` 开头。[来源清单](../output/round21/check.json)包含 245 条定义记录，10 个字段共写入 11 次。无指令运行到第 96 小时，联盟持有 750，工业职务为 `sample.balance:minister`，西岸有 15 套电台。车间完成 4 份工作，机器从 8 增至 10、岗位从 1000 增至 1004、电力从 40 增至 43。[四日存档](../output/round21/foundry.day4.json)与直跑逐字节一致。
- [合账测试](../crates/session/tests/integrated.rs)另以相同双席指令比较串行、四线程、单机存档和房间检查点恢复，逐小时比对 96 小时。新样例第 3 国没有玩家席位。[四端脚本](../scripts/verify-content.ps1)对照 11 组原序、反序和编译结果，普通、外观替换、合账和铸造包跨入口续跑至第 48 小时。两套带锁双席 TCP 房间在接单后重启，导出结果与同指令单机档相同。
- [第 20 轮留存目录复查](../output/round21/legacy.log)直接读取当时的 10 份编译目录并核对当时保存的摘要。[完整回归](../output/round21/final.log)通过格式、严格 Clippy、全工作区 313 项测试、构建、16 类原有存档对照、3 个旧档续跑和 14 个图形探针。新增[铸造包地图](../output/round21/foundry.png)探针。本机仍有 Vulkan 验证层缺失和注册表清单警告。
- [发布构建长局](../output/round21/soak.log)沿用[第十八轮负载](engine-round18.md)，包含 8 组全年、S/M/L、固定与增长各 1827 日含恢复、四席 8760 小时。短回归 26 份和长局 14 份固定结果全部匹配。铸造组合另做[无指令 90 天对照](../output/round21/replay90.log)，从源包连续推进，与第 4 天存档在编译目录再推进 86 天的结果一致。此项不含官方战役玩法或异机联机验收。
- [源码 ZIP](../output/round21/WorkServer-round21.zip)和[逐文件 SHA-256](../output/round21/round21.sha256)保存在本机忽略目录。解压到新目录，按[构建说明](../CONTRIBUTING.md)复跑。未新增第三方素材或依赖。
