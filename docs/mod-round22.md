# 第 22 轮 · 条件、效果、修正与事件接口

## 接口提案与兼容策略

第 8 轮支持内联条件、单个效果和全包变量。多个事件共用一组支出和生产修正时容易写出不同版本，同一计数也无法区分地区。采用清单 3 的 extensions.rules.library 声明命名条件、效果组和按地区的整数状态。沿用已有阶段快照、权限、费用预留和候选世界事务。调用展开有硬上限，不引入可执行脚本或第二套结算器。

只有带 library 的组合采用 rules-v1.0/mod-16 和存档格式 16，房间沿用协议 1 和检查点格式 1，通过规则能力和内容锁区分。新字段缺省时省略，既有格式和包字节不改。旧程序须升级才能读新内容，旧局用原包和原锁继续，增加规则库需重开。编译目录仍为 3，内容 API 仍为 1。

验收用外部包做同档两选、状态回读、来源解释、恢复重发、延迟效果与到期上限，另测非法引用、越权、预算和篡改存档。四端同锁、串并行、房间、旧档、图形和长局沿用既有回归。

## 用同一份存档试两个选项

在项目根目录用 PowerShell 7 运行。[新包清单](../packs/sample.relief/manifest.toml)只需直接依赖平衡包，依赖链上的包仍须全部传入。已有本轮 CLI 时可以跳过构建。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','-p','game-cli','--locked')
$cli = '.\target\debug\game-cli.exe'
$packs = @('packs/sample.joint','packs/sample.joint/population.toml','packs/sample.diplomacy',
           'packs/sample.foundry','packs/sample.balance','packs/sample.relief')
$dir = 'output/relief-' + [guid]::NewGuid().ToString('N')
& $cli compile $dir @packs
& $cli hourly 1 "$dir.pending" $dir
foreach ($choice in 'boost','save') {
    & $cli event-choose "$dir.pending" demo:a 1 "sample.relief:$choice" "$dir.$choice" @packs
    & $cli resume "$dir.$choice" 2 "$dir.$choice.day3" $dir
    $game = Get-Content -Raw "$dir.$choice.day3" | ConvertFrom-Json -AsHashtable -Depth 100
    $i = [array]::IndexOf($game.info.regions, 'demo:west')
    $game.state.accounts.sites[$i].last.flows.'demo:food' | ConvertTo-Json -Depth 8
    $game.state.rules.region_state | ConvertTo-Json
}
~~~

单机按日推进可让议案等到次日。第 1 天结束时的 inbox 列出待选实例、完整选项键、可行性、原因和展开效果。此处用实例 1，其他剧本以实际输出为准。命令按“输入档、席位国家键、实例号、选项键、新档、内容输入”接收参数，按原锁读档，选中后推进一个小时。旧档保留，不覆盖已有输出。房间会等到玩家答复，样例的双席测试在第 1 小时就做选择。

| 第 24 小时选择 | 当场现金变化 | 西港第 2、3 天日产 | 第 4 天日产 | route | reviews |
| --- | ---: | ---: | ---: | ---: | ---: |
| sample.relief:boost | −40 | 10 | 6 | 1 | 1 |
| sample.relief:save | 0 | 6 | 6 | 2 | 1 |

加班从第 24 小时起，到第 72 小时前有效。原始产量 6，加 10000 基点得到 12，上限取 10。两条路线都安排 24 小时后的日末复核。第 48 小时达到期限，下一次日末是第 71 小时，复核读取第 3 天实际产量，只增加一次计数。未答复时议案过期，维持原状，不安排复核。

## 写一条规则

完整输入见 [events.json](../packs/sample.relief/events.json)，字段对应 [RuleBook](../crates/content/src/rules.rs)。清单的 extensions 指向包含 rules 的 JSON。清单自身的 rules 文件仍用于早期产量表。多个包沿用同一组 narrative_limit 和 narrative_gap_days，按清单包名前缀隔离定义和状态。可把旧事件包和新规则库合并加载。

- library.conditions 将稳定键映射到条件。在 when、valid_while、选项条件或其他命名条件内用 `{"type":"named","key":"sample.relief:funded"}` 引用。支持 all、any、not、compare、controller、chance、always。每个条件按展开后的树校验，深度至多 16，节点至多 128。随机数取决于种子、时刻、调用事件或选项和遍历位置。增加命名层会改变节点位置。
- library.effects 将稳定键映射到非空效果数组。`{"type":"invoke","key":"sample.relief:extra_shift"}` 在原位置按顺序展开。每次结算最多 16 层调用、128 个节点、64 个实际效果，拒绝循环和不存在的组。即使没有调用也检查定义。预览、可行性、执行与存档复验都展开相同的数组。选项按稳定键排序，至少两个可行且展开结果有差别才会开出选择。
- library.region_state 是“包内键 → 地区全键 → 初始有符号 64 位整数”。必须逐地区预声明。用 region_state 查询，set_state 写 value，add_state 累加 delta。0 和 1 可用来表示标记，整数也可保存截止小时。地区状态跟随地区，只有当前控制政府能查询或修改，席位只收到控制区内的值。全局 variables 仍为原来的包内计数。合并后的库最多 10000 个定义和 100000 个地区值。
- compare 增加 law_level（group 为本政府法律组）、produced（region 和 resource 对应最近一期工业日报，尚无日报时为 0，不能读取其他政府的日报）和 production_bp（同一地区物资当前生效的事件加成基点之和）。production_bp 不含科技、普通产量表、行政和占领调整。地区查询要求控制权。条件读取阶段快照，自动事件按优先级降序、事件键升序结算。同阶段新发的物资或资金不能抵扣另一项自动事件的预留成本。
- production 使用 region、resource、basis_points、days 和可选 cap。有效区间含起点、不含终点。基点相加，上限取最小值，日末结算后的效果不会倒改当天产量。合并效果复用现金、库存、工程、法律、支持度、任命与 schedule 等类型。支持度转移沿用原有批处理规则。条件、余额、控制权、状态溢出或延迟排期检查失败时整组不写入。事件增减的装备另计进型号总账，不计作工厂生产。

## 追查一项效果

在 [小时规则实现](../crates/sim/src/hourly/rules.rs)中，选项和事件记录的 source 含包名、扩展文件和稳定选项键。paths 与效果数组按下标一一对应，外层调用在前，空数组表示内联。记录还保留时刻、政府、事件、实例和比较值。示例的第 4 项效果来自 extra_shift → review。活动修正见席位 events.production。完整历史在本机存档 state.rules.records，席位只显示最近 12 条可见记录。

工业日报的 flows[物资].rule_output 只在有事件修正时出现。sources 每项是实例号与从 0 开始的展开效果位置。按实例找 applied 或 selected 记录，再读 effects 和 source.paths 同一位置。raw 和 manufactured 分别为原料基础产出和产线产出，repair_bp 只作用于前者。再看 other_bp、event_bp、uncapped、event_cap 和最终 produced。行政上限和占领折减也可能影响最终值。到期后活动列表移除该项，上一期日报仍保留当时来源。

[存档恢复](../crates/sim/src/hourly/save.rs)核对内容、包锁、事件身份与时序，重算状态、修正、选择回执和生产来源。单条选择以席位和请求号去重，相同请求重发返回原回执，不推进时间，同号不同内容冲突。主动提交下一小时批次仍推进时钟。后续事件遵守触发阶段、窗口、冷却与次数限制。

本轮只提供地区级持久整数和现有政府权限下的查询。没有通用脚本、任意对象写入、自动签约或授权。图形分支编辑器和完整国家胜利条件不在本轮验收范围内。

## 2026-12-19 验收

- [完整回归](../output/round22/final.log)通过格式、严格 Clippy、全工作区 320 项测试、构建、原有 16 类存档、3 个第 17 轮旧档和 15 个图形探针。新增[应急预算地图](../output/round22/relief.png)开局探针。本机仍有 Vulkan 验证层和注册表清单警告。图形探针只检查开局渲染，事件分支通过 CLI、会话和房间验证。
- [四端对照](../output/verify-e2e832b6/content/)覆盖 12 组输入的原序、反序与编译目录。[西港组合](../output/verify-e2e832b6/content/relief.summary.json)摘要前缀 a4c2f6f7a98c，逻辑锁前缀 7e08051853fc。[加班档](../output/verify-e2e832b6/content/relief.boost.day3)和[保留档](../output/verify-e2e832b6/content/relief.save.day3)在第 3 天末分别有 9968、10008 现金，西港结余 505、497 箱。按贡献指南把副本上限降至 9，[旧锁](../output/round22/old-lock.log)准确拒绝该文件，重开后日产分别为 9、6。
- [内容测试](../crates/content/tests/compiled/systems.rs)验证多包隔离、版本、无效引用和展开上限。[事件测试](../crates/sim/tests/events.rs)覆盖同档两选、越权、溢出、库存和装备账、上限、到期与恢复重试。[重算校验和测试](../crates/sim/src/hourly/save.rs)检查伪造地区计数、来源、回执、排期、重复或遗漏修正和日报数据。
- [房间测试](../crates/session/tests/integrated.rs)在选择入队及延迟复核前后恢复，串行、四线程、双席房间连续 96 小时逐小时对照。[本机 TCP 双席](../output/verify-e2e832b6/content/relief-tcp/)在收到选择后强制重启，检查重新提交、席位可见性和复核次数，第 48 小时导出与单机逐字节相同。未做异机测试。
- [兼容检查](../output/round22/legacy.log)复核第 21 轮的 11 份编译目录及旧事件、铸造存档。[发布版两条路线](../output/round22/replay90.log)均从选择后直跑到第 90 天，与第 3 天改用编译目录恢复的结果一致。[原有长局](../output/round22/soak.log)覆盖 8 组全年、S/M/L、固定及增长 1827 日和四席全年。短回归 26 份、长局 14 份固定结果均匹配。长局不衡量高密度规则库的开销。
- [源码 ZIP](../output/round22/WorkServer-round22.zip)和[逐文件 SHA-256](../output/round22/round22.sha256)位于本机忽略目录。未新增第三方依赖或素材。
