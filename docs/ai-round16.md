# 第十六轮 · 国家 AI、任务委托与接管

2026-12-18 · [W05 与 G01–G03](rules-v1.md) · [七系统设计](seven-system-design.md) · [外交与战争状态](diplomacy-round15.md)

## 复跑

在仓库根目录用 PowerShell 执行。专项脚本会创建新的输出目录，保留逻辑包、存档和席位日志。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','-p','game-cli','--locked')
.\scripts\cargo.ps1 -CargoArguments @('test','-p','game-sim','--locked','--test','ai')
.\scripts\verify-ai.ps1
~~~

也可以手动分段运行。命令行参数依次为逻辑包、观察席位、最多推进小时数、新存档、旧存档或短横线、可选控制命令。下例在批准后、执行前存档，随后恢复推进至第 48 小时，再由玩家接管。

~~~powershell
$run='output/ai-demo-'+[guid]::NewGuid().ToString('N').Substring(0,8)
$cli='.\target\debug\game-cli.exe'
& $cli diplomacy-compile packs/sample.joint/map.json packs/sample.joint/joint.json packs/sample.diplomacy/rules.json 1939-09-01 $run
& $cli ai-run "$run/logic.json" demo:a 1 "$run/approved.json" - packs/sample.ai/national.json
& $cli inspect "$run/approved.json"
& $cli ai-run "$run/logic.json" demo:a 47 "$run/day2.json" "$run/approved.json"
& $cli ai-run "$run/logic.json" demo:a 2 "$run/manual.json" "$run/day2.json" packs/sample.ai/manual.json
~~~

首条显式控制命令占一小时。其余时数由自动推进处理。输出的 `ai=` 是本席当前视图，`stop=` 给出停点，`world=` 是主机诊断摘要。遇到待选阵营、带选项的规则事件或需本方签字的提案，自动时钟在选择前返回。签字停点可用原 `diplomacy-run` 继续。阵营和事件分别通过引擎的 `choose_side` 和 `step_event` 处理。切换观察席位不会移交政府。

## 主机接口和时序

- [控制与执行](../crates/sim/src/hourly/ai.rs) 提供 `Engine::step_control`、`ai_view`、`auto_advance`。[地图会话](../crates/session/src/map_view.rs) 对应 `MapHost::control`、`ai`、`auto_advance`。每份授权绑定席位和带代数的政府。国家与党派决策分开，党派危机、政治支持和法律仍按原规则处理。
- [国家模式](../packs/sample.ai/national.json) 执行明确开放的日常管理，并在首次规划及每 168 小时提出外交、长期建设建议。[局部委托](../packs/sample.ai/delegate.json) 仅执行所列权限，不生成周建议。两者都不会签约、拒签、宣战、扩大目标、代选阵营、批准工程、试点、转产或换装。外交建议含提案复核、停火或贸易对象，建设建议给出优先地区。
- 第 t 小时收到授权时，`pending` 记录待生效请求，阶段 9 生成下一小时计划。处理 t+1 时先执行政府过渡和权限更新，再按主机命令阶段的顺序处理已排队及人工命令、各席 AI。AI 按席位、预算、地区编号、研究、任务的顺序调用原校验与执行接口。自动命令和人工命令共用请求编号，已排队编号也参与分配。控制请求重放返回原回执，同号异义或跨模块重号拒绝。
- 玩家直接设置预算、地区维修或研究方案会收回相应委托，涉及同一部队或舰机的直接命令优先。新授权替换原范围。[手动接管](../packs/sample.ai/manual.json) 阻止待执行计划，下一边界清除授权。已执行的预算、科研、路线或在途任务保留，需要另行修改、停令或召回。换代、分裂待选边时清除旧授权和旧视图。
- `active` 和 `pending` 给出授权内容。`plan.tick` 是计划执行时刻，预算和科研为空或维修列表为空表示该项没有新设置。`manual` 标记已收回项目。`recent` 保存本代最近 32 条自动回执，包括失败的任务。申请通过和任务执行有独立回执。

## 规划范围与计算

[规划器](../crates/sim/src/hourly/ai/planning.rs) 从席位视图提取受控地区的库存、需求、设备、上日账目、可见合同、科研候选和外交状态。各席输入冻结后可用 Rayon 独立求值，结果按原席位顺序归并。每日 23 时结算后规划翌日 00 时的设置，首份授权、关键目标失控和新危机可提前重评。科研沿用日初冻结规则，日内调整不会回写已分配的岗位。

| 授权字段 | 含义 |
| --- | --- |
| `reserve` | 从可见现金中先扣除指定储备、未发运货款、到期义务和上一日公共服务及军费估算。近 24 小时到期的赔款按剩余总额保守预留。没有上日账目时该项公共支出估算为零 |
| `production_limit`、`production_target` | 指定生产支出上限，可附资源键和目标数量。统计受控仓库，达标且没有民生缺口和待发货物时把生产预算设为零。实际产量和支出仍由原产线求解决定 |
| `stock_target`、`repair_max_bp` | 主资源储备目标与维修比例上限。库存偏低、民生不足或有待发货物的地区优先生产。其余地区允许目标区使用上限，其他区使用一半 |
| `research_limit` | 从可用经费中分配科研，按供应缺口、危机或常态优先选择后勤、陆军或工业。保留现有手动队列和挂起清单。无可选项目时暂停拨款 |
| `task`、`task_tick` | 一次明确的单支陆军命令或联合出动，省略时刻则在授权生效时尝试。目标、兵力、任务强度、保留量和时长沿用原命令。拒绝后不会自动重试 |
| `until` | 绝对小时上界，不含该小时。省略则保留到撤销、换代或本局结束 |

战略目标以一个受控地区为单位。分数为 1 加主资源缺口、待发数量、不可用机器数，出现缺口或上日未满足需求时额外加 10000。比较同一快照中的现任目标与候选，改善不足 10% 保留原目标，达到 10% 可切换，分数相同按稳定地区顺序。失去目标或进入新危机可立即重选。这些权重用于合成演练。

## 持久化与边界

[版本选择](../crates/sim/src/hourly/save.rs) 在出现控制请求历史时写入 `rules-v1.0/ai-14`，撤销后仍保留去重记录。没有控制记录的旧局沿用原版本和序列化。恢复要求原内容包。[业务校验](../crates/sim/src/hourly/ai/check.rs) 检查授权归属、时序、请求冲突、回执来源、资源额度及引用。完整存档仅供主机使用。

当前按席位明确启用，未分配席位的政府不代签。生产目标控制全政府的生产预算，不能单独停某一条产线。储备是规划约束，不能阻止其他已批准开支。单份授权只含一次军事任务，不自动追加作战。自动推进只观察指定席位。完整图形界面、联网断线计时和重连身份恢复未纳入本轮。

## 2026-12-18 验收记录

[全工作区日志](../output/round16-final.log) 以 `verification finished` 结束。格式、全目标 Clippy 严格检查、构建、257 项测试、14 类存档对照和 11 个既有图形探针均通过。图形探针仍报告本机 Vulkan 验证层缺失和注册表清单警告。新增 [20 项 AI 集成测试](../crates/sim/tests/ai.rs)、目标切换阈值、重算校验和后拒绝非法存档及地图会话切席测试。

| 用例 | 实测结果 |
| --- | --- |
| [授权后存档](../output/verify-2aaf5e5c/ai-pending.json) | 请求 1 批准时尚无自动回执。处理第 1 小时按预算、地区维修、科研、运输顺序执行请求 2 至 5。另一席看不到授权和计划 |
| [经济与履约](../output/verify-2aaf5e5c/ai-direct.log) | 起初为 60 箱货物预留 120。验收后结算 120，托管清零。预算上限为 10，生产 3 批实际支出 6。两日库存达到 180 套，处理第 48 小时将生产上限调至 0 |
| [直跑](../output/verify-2aaf5e5c/ai-direct.json) 与 [恢复](../output/verify-2aaf5e5c/ai-restored.json) | 第 1、168 小时两次恢复并切席，至第 240 小时与直跑字节相同。SHA-256 为 `69D2761E1C005FA51E2E80E5F2B4DCEDA65496E5580052788E8C5DDB88B761F5` |
| 并行与长局 | 双席第 2 至 191 小时逐小时比较串行与 1、2、4、8 线程摘要及最终存档。另用扩展至 365 日的同一地图，串行直跑与第 180 日读档后并行续算至第 8760 小时存档相同 |
| [第十五轮原档](../output/verify-c0a63475/dip-part.json) 与 [本轮续算](../output/verify-2aaf5e5c/legacy90.json) | 以原外交包从第 30 小时恢复至第 2160 小时，未启用 AI。与原 90 日基线 SHA-256 均为 `B72A6805619E637EA19C8960D2FCC54A64824EAAA995A03ACB7BEF0BA956A015` |

输出由 Git 忽略。旧档 90 日对照为专项脚本之外的额外复核。上述小图结果不代表全球地图负载、网络恢复或 AI 对战平衡。
