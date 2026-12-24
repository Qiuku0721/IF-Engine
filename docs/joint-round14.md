# 第十四轮 · 海军、空军与联合任务引擎

2026-12-17 · [M06 与 W02](rules-v1.md) · [MIL-07 至 MIL-09](seven-system-design.md) · [科技与装备前置](technology-round13.md)

## 复现

本轮继续采用无窗口引擎验证。独立的 [20×8 合成地图](../packs/sample.joint/map.json) 包含甲乙双方、四个陆区、三个相邻海区、三个对应空域、三个基地和一处可登陆海滩。[场景包](../packs/sample.joint/joint.json) 把陆军、工业、科技、工程、合同运输和海空军放到同一局。开局 1939-09-01，90 天，种子 42，均为虚构验收参数。

~~~powershell
# 在仓库根目录运行
.\scripts\cargo.ps1 -CargoArguments @('build','-p','game-cli','--locked')
.\scripts\verify-joint.ps1
.\scripts\cargo.ps1 -CargoArguments @('test','-p','game-sim','--test','joint','--locked')
~~~

[专项脚本](../scripts/verify-joint.ps1) 自动创建输出目录，每步保存 JSON 和同名日志。手动重现可使用下列命令，使用新目录和新存档名。

~~~powershell
$pack='packs/sample.joint'
$logic='output/joint-demo/logic.json'
.\target\debug\game-cli.exe joint-compile "$pack/map.json" "$pack/joint.json" 1939-09-01 output/joint-demo
.\target\debug\game-cli.exe joint-run $logic demo:a 4 output/j4.json - "$pack/landing.json"
.\target\debug\game-cli.exe inspect output/j4.json
.\target\debug\game-cli.exe joint-run $logic demo:a 3 output/j7.json output/j4.json
.\target\debug\game-cli.exe joint-run $logic demo:b 17 output/j24.json output/j7.json
~~~

`joint-run` 使用编译后的逻辑包、观察席位、推进小时数、新存档、可选旧存档和可选命令。初始档用减号。第一条命令占推进的第一个小时。只看当前视图时可推进零小时，不附命令。日志的 `joint`、`freight`、`facility`、`technology`、`fiscal` 和陆战记录便于对账。更换观察席位不会重置世界。

## 操作接口

[内容模型](../crates/content/src/joint.rs) 定义基地与海岸、空域、天气窗口、舰机型号、军力编成和受保护航线。通过 `Compiled::with_joint` 装载。可用 [海空主机接口](../crates/sim/src/hourly/joint.rs) 的 `Engine::preview_joint`、`step_joint`、`joint_view` 或 [地图会话](../crates/session/src/map_view.rs) 的 `preview_joint`、`operate`、`joint`。预览不改变状态。主机校验席位、政府代数、请求号、型号、目标类型、基地、航程和授权。预览拒绝原因包括 Capacity、NoRoute、NotTogether、MissingSupport、Busy、TooLate 等。

| 命令 | 对象与效果 |
| --- | --- |
| launch | 指定同一基地的单位稳定键、任务、在站小时、出动强度基点和每支单位的最低保留数量 |
| recall | 给本席任务编号发返航命令。准备中取消退还燃料，承运途中拒绝主动撤销运输 |
| refit | 以库存中的同类、同乘员编制新型号整支换装。先扣库，训练结束再换装并返还原型号。途中失去基地则中止 |

| 任务 | 目标键 | 示例 |
| --- | --- | --- |
| control、search、intercept、blockade | 海区 | [拦截](../packs/sample.joint/raid.json) |
| transport、escort | 已绑定的货运边 | [运输](../packs/sample.joint/convoy.json)、[护航](../packs/sample.joint/escort.json) |
| superiority、recon | 空域 | [制空](../packs/sample.joint/patrol.json)、[侦察](../packs/sample.joint/recon.json) |
| support、strike | 有海空覆盖关系的敌控陆区 | [设施打击](../packs/sample.joint/strike.json) |
| landing | 现有陆军编号与敌方港口或海滩 | [两栖演练](../packs/sample.joint/landing.json) |

## 小时结算与守恒

1. **边界与派遣**。读取双边演练的敌对时间窗。继任时更新主体并中止旧代持续授权。基地分裂或易手后重验控制。任务预留真实燃料，范围由航程和往返时间共同限制，分队不能同时承担两个任务。可用出动量受保有数、出动比例、跑道、地勤、燃料和天气限制。
2. **移动与返航**。沿地图水域邻接表按稳定顺序寻路，出发、各海区和回收按小时推进。无效任务或停火触发返航。原基地失去控制时按航程、控制与泊位寻找备降场或替代港口。没有可用基地时保持滞留，人员、货权和剩余燃料继续入档。未出动的留守装备不会随备降部队转移。
3. **发现与接触**。按海区汇集快照，双方独立探测，概率按覆盖与隐蔽计算，上限 9,500 基点。跟踪记录自发现起有效 6 小时，离区或丢失覆盖即失效。随机键包含版本、种子、小时、区域、方向、目标和抽取类型。区域可并行求值，按稳定顺序提交。同一地点同一小时的护航和拦截共同结算。只向本席提供本方精确数据、已发现目标及最近 168 小时的事件。
4. **战损与维修**。按型号火力、防护、经验和有效参与数计算伤害，按舰机耐久结算损失和残损。毁损装备按型号退出实装，乘员按获救率进入伤病或死亡账。受损编组回到可维修基地后，日末按实际工业岗位、机器、电力、备件和国库执行维修。飞机打击只以通过拦截后的出动数结算，损坏写入工程 Combat 账，由已有 Repair 工程修复。
5. **海运**。运输任务提供的可用载量与原航线、港口、机组约束同时生效。护航先承受已发现的攻击，封锁可阻止新发货。运输损失按该航线本次实际损失的运输能力占比作用于移动批次，由 [货运模块](../crates/sim/src/hourly/freight.rs) 统一扣在途、记损失、退对应托管款。没有第二次海区随机扣货。
6. **联合任务**。准备结束后重验陆军身份、驻地和权限。部队登船期间保留单位编号，从陆地作战与驻区计数移出。运输船、护航及空中支援按普通任务规则参与，损失可能减少卸载能力；运力不足时按剩余载量核对人装。目标合法且实际支援和运力到位才登陆。之后由陆战模块处理接战、撤退和占领。空中支援仅在真实接战时增加有效火力。

## 实现边界

本轮使用离散海区与对应空域、每段一小时、配置天气覆盖和聚合编组。非历史航程模型。基地失守后的滞留、被扣留的留守人员装备及获救伤病保留在账，后续还需救援、归还和人员补充流程。海运任务绑定指定货运边，未接管全部陆路运输。科技样例提供驱逐舰与战斗机后继型号，未制作完整历史舰机目录。战争与停火时段仍由演练预置。玩家外交谈判、国家 AI、网络同步、正式界面和历史内容按后续计划处理。

## 2026-12-17 验收结果

[完整工作区日志](../output/round14-validation.log) 记录格式、Clippy 全目标严格检查、构建、203 项测试、12 类存档对照和 11 个既有图形探针全部通过。新增 [20 项集成测试](../crates/sim/tests/joint.rs) 和 [1 项重算校验和后的异常存档测试](../crates/sim/src/hourly/save.rs)。本轮没有新增图形探针。原有 Vulkan 验证层和注册表清单警告仍在。

| 场景 | 实测结果 |
| --- | --- |
| 两栖作战 | 第 4 小时已登船，第 7 小时登陆东滩，第 12 小时控制转移。第 13 小时返航中存档，续跑至第 24 小时与直跑文件一致 |
| 空地联动 | 相同目标、时刻、种子下，有支援的一局第 12 小时已夺取东滩，移除支援机组的一局仍由乙方控制。只比较同一作战时间段 |
| 海运与护航 | 60 箱货，托管 120。第 24 小时开始同一拦截命令。[无护航](../output/round14-bare-observe.log) 在第 28 小时已损失 60 箱，[有护航](../output/round14-joint-cargo-observe.log) 同时刻仍有 60 箱在途。持续拦截后护航组也损失全部货物，托管退清。结果只用于验证时序和单次入账 |
| 并行与恢复 | 多区域同时接触按串行与 1、2、4、8 线程逐小时比对。覆盖发现到期前、承运途中、返航途中、基地失守和备降。第 26 小时接触档续算与直跑至第 48 小时完全一致 |
| 换装和工业 | 舰艇在有船坞、备件与工业能力时修复。设施遭打击后由工程队列修复。驱逐舰新型号经研究、试点、生产、训练后实装，旧型号回库 |
| 长局与兼容 | [连续推进](../output/joint90.log) 与 [返航读档恢复](../output/joint90-resume.log) 均跑满 2,160 小时，终局 SHA-256 均为 `B95788D2EBCD2576E55761ECBA15A07AED7A95D9FA8C7F5B3E0DB861CF44460C`。只在开局发出一次登陆命令。第十三轮原训练中档续算 40 小时与原始基线一致 |

新规则标识为 `rules-v1.0/joint-12`。实现分为 [任务运行时](../crates/sim/src/hourly/joint.rs)、[区域接触与效果](../crates/sim/src/hourly/joint/encounter.rs)、[业务校验](../crates/sim/src/hourly/joint/check.rs)。本机回归目录为 `output/verify-ce290c1c`。

