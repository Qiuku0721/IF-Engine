# 第十九轮 · 开源基线与模组架构审计

2026-12-18 · [开发记录](development-log.md) · [现行路线](../PLAN.md#现行开发路线) · [构建和贡献](../CONTRIBUTING.md) · [许可清单](open-source.md)

**第 19 轮完成。第 20 轮先统一内容来源与锁。** 两条入口都能生成 `Validated`，现有小时引擎、账本、席位和存档校验可以复用。普通包保留输入文件锁，地图编译只记录输出文件校验和。直接把两条路径都改成读 `logic.json` 会丢失普通包的版本和来源。

本轮未改生产逻辑、内容文件、内容 API 1、协议 1、房间格式 1 或存档格式 1～15。以下前四节记录现状和实测，第五、六节列出后续交付。

## 1. 可恢复基线

| 证据 | 结果 |
| --- | --- |
| [修改前源码](../output/round19/round18.zip)和[逐文件 SHA-256](../output/round19/round18.sha256) | 201 个文件，包括隐藏的 Cargo 配置、锁、六个 crate、测试、三个旧档、包、地图、文档和脚本。排除 IDE、Git 元数据、构建目录、工具缓存和运行输出 |
| [原始副本从零构建](../output/round19/restored18.log) | 逐个文件校验后从空 target 运行，使用本机 Rust 和依赖缓存。288 项测试、16 类存档、3 个旧档、11 个图形探针通过，重建的 26 个固定文件全部匹配 |
| [本轮完整回归](../output/round19/verify.log) | 格式、严格 Clippy、全工作区构建和 290 项测试通过，16 类存档、3 个旧档、11 个图形探针通过。新增两项服务器入口测试，见第 3 节 |
| [独立长局](../output/round19/soak.log) | [8 组全年对照](../output/round19/soak/matrix.log)、S/M/L、M 档固定及增长各 1,827 日与恢复、四席 8,760 小时均通过。规模和负载口径沿用[第十八轮](engine-round18.md) |
| [固定短回归](../scripts/baseline/regression.sha256)与[固定长局](../scripts/baseline/soak.sha256) | 分别取自第 18 轮 `verify-8ee7c29f` 和 `round18-soak`。短回归固定 16 份末档、1 份包锁、9 份编译逻辑。长局固定 5 个不同场景与种子组合、2 个五年局的逐日摘要和末档。相同种子跨线程另行比较。共 40 项匹配。用空对象替换临时副本的首份末档，校验器报告文件与预期、实得哈希并中止 |

[校验器](../scripts/verify-baseline.ps1)已接入两个验收脚本。清单随源码保存，不依赖旧 output 目录。既查同一次运行的连续与恢复路径，也查与第 18 轮输出的差异。耗时、截图像素、房间凭据和进程日志不作跨机固定值。更改规则时先解释差异，保留旧样例和旧验收口径。

### 从本地快照恢复

接手时 main 无提交和远程。为保留原工作区，另建了独立快照仓库并导出[自包含 Git bundle](../output/round19/WorkServer-round19.bundle)，含 `round18`、`round19` 两个标签和 `codex/round19` 分支。快照使用专用本地身份，不代表原作者署名。原仓库的分支、索引和远程保持原状。bundle 与原始 ZIP 在本机忽略目录，需另存到独立介质才能防范整盘丢失。恢复源码不包含工具链、依赖缓存、私人存档、席位文件或本地日志。

在原项目根目录执行，或将第一行换成保存的 bundle 的绝对路径。使用新目录，不覆盖工作树。恢复第 18 轮时另取新目录，把 `--branch codex/round19` 改为 `--branch round18`，保留 `core.autocrlf=false`，当时尚无属性文件。

~~~powershell
$bundle = (Resolve-Path -LiteralPath 'output/round19/WorkServer-round19.bundle').Path
git bundle list-heads $bundle
$copy = Join-Path $env:TEMP ("WorkServer-" + [guid]::NewGuid().ToString('N'))
git clone -c core.autocrlf=false --branch codex/round19 $bundle $copy
if ($LASTEXITCODE) { throw 'clone failed' }
Push-Location -LiteralPath $copy
try {
    git fsck --full
    if ($LASTEXITCODE) { throw 'object check failed' }
    git status --short
    .\scripts\verify.ps1
    .\scripts\verify-soak.ps1
} finally { Pop-Location }
~~~

从源码树复跑直接执行最后两个脚本即可。建立正式仓库后，可在已审阅的提交上用 `git bundle create 新文件名.bundle --all` 单独归档，随后在新目录试克隆。Git bundle 只包含引用可达的已提交内容。

## 2. 两条内容路径

### A. 目录清单与普通模组

1. [packs.rs](../crates/content/src/packs.rs) 的 `load_packs → load_locked → Pack::open` 读取显式给定目录。`manifest.toml` 接受 `id/version/api_version`、`depends/optional/conflicts` 以及 `scenario/definitions/rules/patches/extensions`。只接受 API 1。逐个核对包内相对路径与规范化位置，按原始 UTF-8 文件字节计算 BLAKE3。未引用文件不入锁。
2. 同 ID 的不同版本按高版本优先回溯，同 ID 同版本重复时报错。只选一个带 scenario 的根包，其他包隐式依赖它。已选的可选依赖参与版本和顺序校验。先依赖后使用者，同级按包 ID 稳定取序。加载锁时限定版本并复查完整清单。不会联网补包。
3. 根剧本、追加定义、产量修正、字段补丁、扩展依次合并。通用表为 `countries/resources/regions/cells/lanes/contracts/events/modifiers`。新增对象通常须有本包前缀。库存与线路按地区或端点加物资区分，歧义时用 `@resource`。补丁只能改已有非键字段。覆盖前一补丁须显式依赖并声明 `replaces`。`Profile.sources` 记录对象及字段的写入包，未记录完整变更链。
4. `extend` 按类型合并，[Extensions](../crates/content/src/extensions.rs) 与剧本规范化、检查后产生 [Validated](../crates/content/src/lib.rs)。[CLI](../crates/cli/src/main.rs) 的 `check/lock/verify-lock` 查看、固定与复核配置，`hourly/resume` 启动或读档。`fixture/packs` 使用 legacy-v1 模拟，仅作独立回归。
5. 当前八份清单为 [base](../packs/base/)、[丰收](../packs/sample.harvest/)、[内阁](../packs/sample.cabinet/)、[工厂](../packs/sample.factory/)、[货运](../packs/sample.freight/)、[人口](../packs/sample.population/)、[工程](../packs/sample.engineering/)和[事件](../packs/sample.events/)。货运和人口依赖工厂，事件依赖工程。工厂与工程都定义完整经济，不能把全部目录一次性加入。

### B. 地图源文件与预编译剧本

1. [Source::compile](../crates/content/src/map/mod.rs) 校验来源及历史，按日期选择管辖关系。[栅格编译](../crates/content/src/map/raster.rs)读取几何或同目录 PNG，生成拾取、邻接、海岸及通道。开局固定 seed 42，合同、事件、修正初始为空，可附单位。`mapc` 支持块大小与样式，`map-release` 另查审校状态。
2. [CLI 编译分支](../crates/cli/src/main.rs)按位置接收独立 JSON 文件。下表中的组合由代码指定，`manifest.toml` 尚不能表达。每个最终组合更新剧本摘要与图集、报告签名。

| 命令 | 现行装配顺序与隐含写入 |
| --- | --- |
| `army-compile` | [with_army](../crates/content/src/army.rs) 排序道路，用传入名册替换源图的 units |
| `battle-compile` | [with_battle](../crates/content/src/battle.rs) 先装内嵌陆军名册，再装战区规则 |
| `tech-compile` | 战区 → [with_technology](../crates/content/src/technology.rs)。要求单一主资源且无现成经济，补默认站点与许可付款，改写资源、资金和经济并追加库存 |
| `joint-compile` | [with_joint_population](../crates/content/src/joint.rs) 依次装战区、可选人口、联合规则、工程、货运、合同，再装工业科技。此命令不传人口 |
| `diplomacy-compile` | 联合链可带人口，再经 [with_diplomacy](../crates/content/src/diplomacy.rs) 追加外交。当前 CLI 限定联合链，底层外交校验要求战区 |

3. [Compiled::export/load](../crates/content/src/map/mod.rs) 的 `manifest.json` 只列出 `logic.json`、`atlas.json`、`report.json` 的字节校验和。整包加载复核三文件、图集尺寸和索引、签名一致性、剧本与地理摘要。[地图客户端](../crates/client/src/atlas.rs)可读整目录，或按源图各日期现场编译并选配军队或战斗。`map-run` 与各军令、科技、联合、外交、AI 运行入口直接反序列化逻辑并重新校验，不读图集与报告。
4. [北海](../packs/sample.northsea/)和[联合](../packs/sample.joint/)是地图源目录。[外交](../packs/sample.diplomacy/)同时含规则和玩家命令。[AI](../packs/sample.ai/)是运行时授权，[房间](../packs/sample.room/)是主机设置。五个目录均无普通清单。区分开局数据、演练指令、主机设置与私人凭据，后两类不应打进共享剧本。

## 3. 锁、摘要与恢复边界

| 比较项 | 精确含义 | 迁移注意事项 |
| --- | --- | --- |
| `Profile.packs` | 有序包 ID、精确版本、API、清单和引用文件摘要 | 普通包中换行也会改变锁。[Git 属性](../.gitattributes)保留 packs 与旧档原始字节 |
| `Validated::digest` | 对已验证内容的 JSON 序列化结果计算 BLAKE3，`profile` 标为 `serde(skip)` | 同逻辑可以有不同锁。单独序列化 Validated 后不能从中重建包清单或来源 |
| 地图 `Signature` | logic 为 Geography。interaction 包括投影、尺寸、包边、要素序列、像素与锚点。appearance 为样式与地名数据。scenario 为整个开局摘要 | `map-compare` 核对版本、logic、interaction、scenario，允许外观不同。锚点兼有交互意义。仅比较地理不足以判断剧本一致 |
| [普通存档](../crates/sim/src/hourly/save.rs) | 世界摘要含规则版本、内容摘要、包锁及状态。恢复复核校验和、锁、稳定对象表、种子、时刻与内容摘要 | 原有地图档的 packs 为空。第 17 轮格式 12、13、14 必须用原逻辑续跑，合账使用 15。不得静默注入新锁或新对象 |
| [服务器](../crates/server/src/lib.rs)与[命令行客户端](../crates/server/src/bin/game-peer.rs) | 共用 `content`。单个文件须为带地理的逻辑，其他参数走普通包。编译目录不能直接当作普通包。`new/resume/export` 都使用相同入口 | [房间清单](../crates/session/src/room.rs)核对协议、游戏、规则能力、API、包锁和内容摘要。[检查点](../crates/session/src/room/checkpoint.rs)还会核对起始状态与日志。规则能力为 ai-14 或 integrated-15，与具体存档格式分别判断 |

[两项新增测试](../crates/server/src/lib.rs)固定了关键差异。`same_scenario_does_not_substitute_for_the_original_pack_lock` 给丰收规则多加一个换行，逻辑摘要相同，房间指明变更文件，读档拒绝。`legacy_map_bundle_and_server_logic_agree_without_a_pack_lock` 对比整包加载与主机单文件加载，确认旧包锁为空，改变种子而保留地理会被房间拒绝。

复核点取自同一轮回归。普通包 `base + sample.harvest + sample.cabinet` 的内容摘要为 `7f9a93416bb983f6522d78ab3865171f3a6b876eb9ddd110b3487d4007e12d77`。北海 1940-07-01 的 late 与 contrast 均为 `d0c013a35b72a5524b8425e213fa3c4d55e1009474aaf821136c3f847fd73ba5`。联合、外交、军民合账三个开局分别以 `60ac413a`、`eeac3854`、`9194da09` 开头。文件 SHA-256 另见基线清单。

## 4. 样例硬编码清单

先把演示默认值移到明确选择的演示配置。通用路径在没有样例目录时也须正常启动。下表使用函数名定位，便于改动行号后查找。

| 位置 | 当前依赖和可观察影响 | 迁移目标 |
| --- | --- | --- |
| [main::main](../crates/client/src/main.rs)、[desk::setup](../crates/client/src/desk.rs) | 开关决定桌面或地图，窗口固定“北海沿岸”“共同走廊”。按 `packs/base/manifest.toml` 探测根目录，失败时回退编译机源码路径。`--pack=` 只追加目录。cabinet、factory、freight、population、engineering、events 由开关拼装，事件隐含工程，普通货运和人口隐含工厂 | 20 统一配置入口，24、27 选择剧本与存档槽，演示快捷方式显式传配置 |
| [LocalSession::with_mods/start](../crates/session/src/lib.rs) | 强制加 base 和可选 sample.harvest，固定 `SeatId(0)`，要求控制 `base:mill` 并先执行 2000 基点修复。新局已消耗一小时。默认槽按包 ID 组合命名，未区分版本 | 20 让会话接收已解析内容，演示首令单独保留。27 让玩家选席，按配置区分槽 |
| [map::pick/texture](../crates/client/src/map.rs)、desk::setup/input | 断言 `base:mill/port/vale` 三地且顺序固定，坐标、颜色、中文名和 1～3 快捷键写死。征募和复员取首个单位，每次 10 人 | 23、28～29 读取地区列表、地图和可操作单位，空列表与第四个地区也需测试 |
| desk::factory_name/project_name/draw | 去掉命名空间后解释 grain、food、equipment、a、b、food_line 等键，按 p01_build 至 p06_cross_refit 后缀命名项目，默认“谷物库存”。不同包同名会误标 | 21、23 按完整稳定键注册显示名和单位，缺翻译时保留全键 |
| desk::draw_freight | 只画磨坊区→北港→河谷。按 `sample.freight:rail_in/sea_out`、`base:port/vale` 推断阶段，写死每日 23 时、铁路海运各 24 小时、10 吨，最多画两单及每单两批。按 `:equipment` 切换“套” | 21、29～30 从可见路线、订单与物资定义取数，支持分页和不同运输段 |
| [atlas::opening](../crates/client/src/atlas.rs) | 默认 `packs/sample.northsea/{map,army,battle}.json`。源图遍历日期，作战包按日期过滤，战区优先于独立名册。默认 `ns:gbr` 或战区首方，切席错误被忽略。存档名取日期和摘要前 12 位 | 20 统一编译与装载，27 显式选日期、席位并反馈失败 |
| atlas::setup/draw、[Board::reset_army/setup_army/setup_battle](../crates/client/src/atlas/army.rs) | 默认选 `ns:r_calais`、`ns:r_dover` 或 `ns:r_bel1`，优先 `ns:unit_22`。缺地点时索引为 0，仍可能提示已选目标。标题按 `northsea-` 前缀，地名限 zh/local，字体读本机 msyh.ttc | 23、28、30 用剧本显示元数据、合法对象和空选择状态，缺省时不猜攻击目标 |
| [命令行](../crates/cli/src/main.rs)、[地图编译](../crates/content/src/map/mod.rs)、[地图会话](../crates/session/src/map_view.rs) | 固定编译组合和地图种子。小时汇报与地图初始席位取第 0 席，军令入口按国家键选席。地图会话已有科技、联合、外交和 AI 命令，桌面会话另有经济、人口、工程、事件动作 | 20 显式记录开局参数，27～32 共用席位、视图和命令边界。主机继续复核权限 |

**保留的对照数据。** `desk::exercise_*` 的 food_line、sample.factory:food、equipment、base:grain、订单及项目下标，地图探针中的加来、伦敦、多佛、比利时与法国控制权，以及 scripts/play-*.cmd、专项脚本、测试、规模生成器均为样例或验证入口。将断言留在显式演练路径，避免普通启动依赖这些键。抽查服务器正式入口和小时引擎，未发现固定北海包路径或国家键。服务器的限制在输入分流和锁传递。

## 5. 作者公共接口缺口

作者依赖版本化的数据、命令与效果语义。Rust 公开结构体仍会演进。[早期提案](mod-api-and-parallelism.md)中的能力需逐项验证。

| 系统 | 现有定义或能力 | 需要补齐的外部组合与验收 |
| --- | --- | --- |
| 政治 | 国家为字符串键，党派与触发器可追加，详细 politics 只接收一份，人物和党派局部键可补前缀 | 跨包追加人物、国家属性、任职和地区支持。核对引用、份额与政府换代 |
| 经济 | 物资、库存、合同可追加，资金、成人数按键排重，population 和 economy 各一份 | 按地区修改人口、岗位、需求和预算。多人力来源冲突须指出对象和原包 |
| 军事 | 简单单位可追加，地图 ArmyPack 会重设名册，战区和联合编组通过专用构建器接入 | 按键增补模板、部队、战区、舰机和基地。防止重复占用人员装备及静默覆盖 |
| 工业 | 配方、产线、站点和支付放在 economy 内，engineering 为单一工程集 | 外包新增建筑、配方、工地或修改一条产线，追踪材料与岗位，拒绝重复键 |
| 科技 | 地图科技包含研究计划、型号、许可、工业与库存，有默认注入 | 将科技树、型号、配方和初值分开引用。检出前置环、未知装备与重复付款 |
| 外交 | DiplomacyBook 有开局目标及许可、通行开关，条款和签字由引擎执行 | 让作者声明开局关系、条款参数和目标。运行时签字、政府代数和权限仍由主机验证 |
| 后勤 | 基础线路可按端点和物资区分，freight 只接收一张网络，联合链还会写入合同 | 让多个包扩展运输边、舰队、港口和订单。核对容量、连通性、货权与托管 |

横向缺口也影响两套内容能否共用工具。

- **规则、状态和目标。** [RuleBook](../crates/content/src/rules.rs)已有日初、交割、日末钩子，条件组合、查询、变量、限时生产修正、工程及政治效果和后续事件。多包叙事预算须一致。补充跨系统查询与命名效果、对象级状态、来源解释、胜利条件和分支预览。验证读档后只触发一次。AI 的 [Mandate](../crates/sim/src/hourly/ai.rs) 是席位命令，需要另设可引用的策略偏好，不能由内容自动替玩家授权。
- **表现与资源。** 当前有地图样式、地名和事件内嵌标题。还缺通用资源目录、语言回退、单位、图标、面板与冲突策略。视觉替换不改变逻辑锁。改变拾取或锚点须另验交互兼容。
- **配置与工具。** TOML 严格拒绝未知字段。缺少全套版本化 Schema、作者和许可元数据、配置发现、字段级来源链、冲突处理界面、模板与统一导出。错误应给包、相对文件、对象、字段、前值、新值与修复建议，保留 CLI 无图形入口。

## 6. 迁移顺序和验收

### 第 20 轮先做什么

1. **固定旧入口。** 保留这轮的普通包、地图编译和旧档对照。为清单扩展明确版本与兼容策略。旧 `manifest.toml`、预编译目录和裸逻辑分别用适配入口读取，不从空锁推断当前目录的包。
2. **解析一次。** 在 game-content 内把普通剧本或地图开局作为唯一根。统一选择依赖、日期和规则配置，声明源图、外部 PNG、各系统输入和样式。区分逻辑输入、交互、外观、玩家命令与主机设置。缺依赖、双根、循环或冲突要在建局前失败。
3. **编译一次。** 复用现有几何和各系统校验。名册替换、默认站点、科技许可付款、资源改写和合同追加须有明确次序与冲突诊断。最终生成经过复核的开局、来源记录、精确包锁和可选图集。纯外观文件采用独立校验。
4. **把锁带到各端。** 为新编译结果显式保存并复核输入锁和输出摘要。避免直接改变旧 Validated 的序列化。CLI、桌面、地图、服务器和 game-peer 都从同一解析结果创建会话，存档及房间恢复按原档类型处理。若版本或校验语义变化，先提供迁移说明、正反例与上一版读取测试。
5. **逐端核对。** 同一组输入在 CLI、客户端和服务器分别输出加载顺序、锁与开局摘要。换目录顺序应一致。普通包用 base、丰收和内阁，地图用北海两日期及外观替换，再用联合和合账验证。换种子、逻辑文件或依赖版本应可定位差异。用相同席位与命令复测单机、房间、续档和串并行，保留 40 个旧结果。

### 后续依赖

| 轮次 | 下一项可验证成果 |
| --- | --- |
| 21 | 七系统对象与补丁注册。外部包新增国家、装备、科技、建筑并演练冲突和来源追踪 |
| 22 | 条件、效果、修正、事件与状态扩展，检查分支后果和恢复去重 |
| 23 | 替换语言、图标、面板和地图外观，复核相同命令下的世界摘要 |
| 24 | 模组管理器切换配置、固定旧版本、解释冲突并恢复原组合 |
| 25 | 同一校验器提供模板、定位、预览、开局和导出，作者不装 Rust 可操作 |
| 26 | 官方样例与全新键空间的架空剧本共用工具。移除官方二战目录后，独立剧本仍可单机及开房、存读档并复核结果 |

通用产品界面按第 27～32 轮继续。当前尚未验收移除全部官方内容后的完整游戏流程，也未发布开源版本。
