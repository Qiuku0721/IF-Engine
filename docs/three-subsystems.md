# 模组、存档与政府管理验收

2026-12-14 · 本轮交付记录 · 内容 API 1 · 小时规则 rules-v1.0/government-2

本页记录第三轮状态。第四轮追加多资源工业与预算，见 [最新验收](industry-v07.md)。

## 交付状态

| 子系统 | 本轮完成的运行流程 | 验收 |
| --- | --- | --- |
| 模组加载 | 版本选择、依赖排序、可选依赖、冲突、定义追加、字段覆盖、文件锁定、声明式事件 | 自动测试和 CLI |
| 存档 | 完整状态、稳定映射、内容清单、旧档迁移、检查、自动保存、命名槽、备份与恢复 | 中途重开后八日存档逐字节相同 |
| 政府管理 | 继任、多地区分裂、资源账、单位忠诚、合同继承、一次选方、视图过滤、自主危机 | 自动测试和客户端选方探针 |

这些能力适用于现有单资源工业推演。新增多资源经济、战斗、条约结算及正式历史内容仍按总计划实施。此记录不宣布七系统游戏已经完成。

## 1. 模组加载器

### 包清单

外部包通过 manifest.toml 提供入口。文件均须位于包目录内部，不执行原生代码或脚本。

```toml
id = "sample.cabinet"
version = "1.0.0"
api_version = 1
depends = ["base@^0.1"]
optional = ["sample.harvest@^0.1"]
patches = "patches.json"
definitions = "definitions.json"
extensions = "government.json"
```

depends 不带 @ 时表示任意版本。optional 仅在包存在时约束版本并建立顺序。conflicts 使用相同版本语法。基础场景首先加载。其余依赖按拓扑顺序处理，同级按包 ID。

同一 ID 可传入多个不同版本的目录。解析器按包 ID 排序，优先选择较高版本，在约束失败时回溯。传入的每个不同包 ID 都视为已启用。依赖包须由调用方传入，不联网下载。锁文件固定选择、API、加载顺序及实际使用文件的 BLAKE3 摘要。同版本文件内容变化也会拒绝读档。

### 定义与字段补丁

definitions.json 按表追加对象，支持 countries、resources、regions、cells、lanes、contracts、events、modifiers。基础模拟目前仅接受一个资源，未来多资源求解不会通过加载器自动获得。新增具名对象必须属于当前包命名空间，cells 使用地区键，lanes 使用 from>to 键。

patches.json 通过 table、id、field 和 value 修改已有字段。禁止改对象主键。结果统一重新执行引用、范围、日期和命令校验。

```json
[
  {"table":"cells","id":"base:mill","field":"base_output","value":120}
]
```

两个补丁改同一字段时阻止加载，错误给出字段、旧包、旧值、新包与新值。确需顺序覆盖时，后者必须依赖前者，并写入 replaces 为前者包 ID。当前解析器没有对象删除和任意 JSON Pointer 操作。

game-cli check 输出来源表。对象使用 表名/对象键，已改字段使用 表名/对象键/字段。不会执行某包未声明的其他文件。

### 声明式事件

extensions 文件提供 funds、adults、units、obligations、parties 和 triggers。完整可运行例子在 packs/sample.cabinet。

事件包含唯一 ID、指定游戏日、地区、可选最低库存 min_stock、可选控制国家 controller 和可选前置事件 after。前置事件必须是同包更早一天已成功应用的事件。未满足条件也记录原因，原日期过去后不重复尝试。

每日日初用固定输入计算条件。可用效果如下。

| type | 参数和语义 |
| --- | --- |
| transfer | to 和 amount，向同政府地区转移库存，同来源竞争用比例加最大余数 |
| production | basis_points、days 和可选 cap，作用于该地区的限时产出 |
| succession | 当日日末排定当前控制政府的合法继任 |
| split | regions 和 units，日末排定分裂，次小时执行 |

地区修正先与现有修正相加，产量一次取整后再套最小上限。同阶段收到的物资不能再次作为来源。失败和实际执行量进入主持端日志，客户端只显示其有权查看的产量修正。定时事件按日和稳定 ID 排序，状态随存档保留。

多个国家可在同一天变更政府。同一政府同日收到相互竞争的变更时，模拟报错并回滚小时，要求内容作者修正冲突。此行为不会静默丢弃其中一个决定。

当前仅开放上述条件和效果，以及按事件记录和限时效果管理的状态。图形编辑器、在线目录、热更新、通用脚本虚拟机及任意自定义模拟阶段留待后续。

## 2. 存档

### 保存的内容

新档包含格式 2、规则版本、内容摘要、精确包清单、种子、绝对小时、国家与地区及单位等稳定映射、政府代数、席位、请求回执、未来命令、政府变更、现金、单位归属、合同托管和在途数量、事件结果、限时修正、危机准备与冷却。

完整负载校验和覆盖头部及状态。读档先验证格式与校验和，再检查包版本、顺序和文件摘要，最后验证身份、资金守恒及未来命令。错误指出缺包、版本、文件或结构问题。校验和用于发现损坏，不提供抗恶意修改认证。

### 迁移与兼容

industry-1 可以在原内容相同的条件下恢复到 government-2。旧档没有资金和单位数据，因此迁移只建立零余额管理账，不允许顺带启用新扩展生成资产。下一次保存写入新格式，文件存储层保留 .v1.json 原文件。

legacy-v1 继续使用自身存档格式和回归，与小时引擎分别加载。两种世界语义不同，当前没有自动转换。未知未来格式直接拒绝，未来新增格式需要显式迁移器。

### 文件写入和恢复

会话先生成固定快照，写同目录唯一临时文件并同步文件，然后发布替换。不会先删除当前存档。覆盖前保留上一份完整备份。损坏旧档保留为 .damaged.json，不覆盖已有正常备份。非 UTF-8 原始字节同样保留。磁盘满、权限错误等返回失败，运行中的世界不被坏档替换。

当前采用一份滚动备份，不提供无限历史。文件已同步，尚未做断电、目录元数据持久化和多进程并发写入测试。每个存档槽应由一个会话持有。

客户端使用 F5 保存、F9 读取、F6 读取自动存档、F8 读取上一份备份。日结算及进入选方时自动保存。--slot=名称 选择独立槽，允许 1 至 32 个英文字母、数字或下划线。未指定名称时沿用默认存档位置。

CLI inspect 可以离线查看完整新档清单，不执行模组。resume 按档内清单选择版本，再校验内容后恢复。CLI 输出文件用 create_new 创建，原文件存在则拒绝覆盖。

## 3. 政府管理

国家历史身份、地区法定归属、实际控制政府分别记录。政府使用槽号和代数，继任递增代数，旧 ID 失效。分裂追加同国新政府。

### 交接规则

- 合法继任接收原控制区、资金、单位、合同权利和托管记录。旧命令保留历史回执，未来命令在新权限下重新校验。
- 分裂在一个小时事务中处理多个地区和整建制单位。库存、人口和设施原地保留。单位按已记录的忠诚转移，中立单位停止接受双方命令。
- 可用资金按双方控制成年人口分配，使用最大余数，精确平局归较早创建政府。若全部人口权重为零，钱保留在原政府。
- 托管资金和在途数量不参加分账。外部合同保留原政府，继任更新句柄，分裂不复制义务。当前仅验证这些持有记录在交接中的守恒，不运行新的物流和付款流程。
- 1001 资金配 3∶2 人口得到 601 和 400。主持端 audit 可同时核对现金、托管、人口、人员、装备、中立单位、库存与在途数量。
- 玩家可一次性确认留在原政府或转入有实际控制区的新政府，不能占用其他席位，选择后无法用旧选项来回查看隐藏数据。客户端选方期间停止推进，保存和恢复仍可用。

合法继任或分裂在前一小时日末排定，下一小时边界生效，再执行队列和新输入。整小时任何内部错误回滚，不输出半成品回执。

### 自主危机

party 定义提供不满、组织、武装支持、实际关联单位和地区。日末依 rules-v1 的戒备、准备和行动概率评估，随机由种子、小时、政治组织和抽取类型决定。抽样使用拒绝尾区的固定算法。秘密准备数值不会写入席位视图，玩家只收到组织动向提示。

实际首都关联单位与行政地区在行动方、且无有效反制时执行继任。双方有实际控制区和关联单位时形成分裂。没有实际力量时记政治行动失败，冷却后再评估。成功后该来源不重复创建同一场危机。危机准备、结果与冷却随存档恢复。

这部分仍没有历史人物、内阁与法律、支持饼图、武装战斗、战区占领或流亡政府。它们依赖其他政治、军事、外交工作，不能由本轮政府交接验收推断为完成。

## 4. 本机验收与复现

可运行 scripts/verify.ps1 复跑整体验收，脚本使用唯一输出目录并保留已有文件。全工作区 30 项自动测试通过，格式和 Clippy 零警告。旧八日摘要保持不变。新的八日推演在第一日保存后重开，与连续运行的终档逐字节一致。图形探针覆盖最小渲染、工业分配与政府选方。

```powershell
.scriptscargo.ps1 -CargoArguments @('test','--workspace','--locked')
.scriptscargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--locked','--','-D','warnings')
.scriptscargo.ps1 -CargoArguments @('run','-p','game-client','--locked','--','--cabinet','--slot=trial')
.scriptscargo.ps1 -CargoArguments @('run','-p','game-client','--locked','--','--cabinet-smoke')
.scriptscargo.ps1 -CargoArguments @('run','-p','game-cli','--locked','--','check','packs/base','packs/sample.cabinet')
```

自动探针使用独立 smoke_test 槽，避免覆盖默认手动存档。--pack=路径 可为客户端追加内容包，当前地图界面仍要求三区基础地图，通用剧本通过 CLI 运行。

```powershell
# 输出文件必须尚不存在，便于保留原始存档和锁文件。
.	argetdebuggame-cli.exe lock outputexample.lock.json packsase packssample.cabinet
.	argetdebuggame-cli.exe verify-lock outputexample.lock.json packsase packssample.cabinet
.	argetdebuggame-cli.exe hourly 1 outputexample-day1.json packsase packssample.cabinet
.	argetdebuggame-cli.exe inspect outputexample-day1.json
.	argetdebuggame-cli.exe resume outputexample-day1.json 7 outputexample-day8.json packsase packssample.cabinet
```

验证日志位于 output/third-validation.log，测试新增结果在 output/third-tests-final.log。目录受 Git 忽略，可由命令重建。三个图形探针成功退出码为 0。本机仍有 Vulkan 验证层与注册表清单警告，未测试其他机器和实际鼠标键盘事件延迟。
