# 第十三轮 · 科技研究、装备生产和部队换装

2026-12-17 · [TEC-01 至 TEC-08](seven-system-design.md) · [陆战引擎](battle-round12.md) · [科技配置](../packs/sample.northsea/technology.json)

## 验收入口

本轮以无窗口引擎和命令行为主，沿用第十二轮虚构演练。科技、设备、机构和费用均为合成数据。科研不依赖 Bevy。项目根目录执行以下命令即可重建并复跑从研究到换装后作战的全过程。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','-p','game-cli','--locked')
.\scripts\verify-technology.ps1
~~~

验收脚本会在 output 下创建新目录，保留每一步的存档及同名日志。日志的 technology 行是按席位过滤的科研视图，fiscal 行是国库日报。以下为样例路径。

| 时间 | 操作与结果 |
| --- | --- |
| 第 1–2 日 | 法方按陆军优先预设，每日支付 10 资金，完成班组通信 |
| 第 3–5 日 | 自动转入野战装备，累计投入 50。第 4 日另取得联合研究的材料工序成果 |
| 第 6–7 日 | 按 [pilot.json](../packs/sample.northsea/pilot.json) 在阿拉斯指定产线试点，暂停原生产，每日消耗 3 资金和 2 套备件 |
| 第 8–9 日 | 按 [produce.json](../packs/sample.northsea/produce.json) 批准改造，日成本同试点，改造期间不生产 |
| 第 10 日 | 实际开工 3 批，消耗 30 材料、15 资金，入库 180 套野战乙型。原有 450 套通用甲型留在仓库 |
| 第 240–244 小时 | 按 [equip.json](../packs/sample.northsea/equip.json) 扣除 180 套，装运 2 小时，沿己方陆路运输 2 小时到里尔 |
| 第 244–268 小时 | 训练 24 小时，期间仍持旧型号。完成后旧装备 180 套退到里尔库存，乙型正式入列 |
| 第 288 小时起 | 使用第十二轮相同进攻命令对照战斗。乙型有效火力倍率 131.5%，防护倍率 109%，实际伤害还受规模、装备缺额、地形、补给等影响 |

可用以下 CLI 分步复现。输出目录、存档路径需为新路径。

~~~powershell
$pack='packs/sample.northsea'
$logic='output/tech-demo/logic.json'
.\target\debug\game-cli.exe tech-compile "$pack/map.json" "$pack/battle.json" "$pack/technology.json" 1939-09-01 output/tech-demo
.\target\debug\game-cli.exe tech-run $logic ns:fra 120 output/learned.json
.\target\debug\game-cli.exe tech-run $logic ns:fra 48 output/piloted.json output/learned.json "$pack/pilot.json"
.\target\debug\game-cli.exe tech-run $logic ns:fra 72 output/manufactured.json output/piloted.json "$pack/produce.json"
.\target\debug\game-cli.exe tech-run $logic ns:fra 48 output/equipped.json output/manufactured.json "$pack/equip.json"
.\target\debug\game-cli.exe army-run $logic ns:fra 24 output/engaged.json output/equipped.json "$pack/attack.json"
~~~

`tech-run` 和 `army-run` 均接受逻辑包、席位国家、小时数、新存档、可选旧存档和可选指令。开局带指令时旧存档参数用减号。指令占所推进的第一个小时。零小时可读视图并导出副本。

## 接口和规则

- [内容层](../crates/content/src/technology.rs) 在地图上用 `Compiled::with_technology` 追加工业、国库及科研配置。校验前置依赖、日期、份额、协议、产线配方和型号兼容性。开局装备和制成品库存分别登记，不能将型号用作免费开采物、日常口粮或通用维护备件。
- [模拟层](../crates/sim/src/hourly/technology.rs) 提供 `Engine::step_technology` 与 `technology_view`。[地图会话](../crates/session/src/map_view.rs) 用 `MapHost::research`、`technology` 暴露本席接口。相同请求重放返回原回执，跨命令类型重用编号会冲突。政府换代后旧授权不能下新指令。分裂方仅继承已完成知识，未完成投入和已付费用不复制。产线易主后清除原授权。
- 六方向顺序为工业能源、交通后勤、陆军、海军、航空探测、民生行政。份额合计 10,000 基点，各方向按配置次序或手动队列找首个合法节点。无合法节点时转给指定后备方向，否则不花这份经费。按计划保留小数份额，少量科研人员也能长期支持小份额方向。
- 00 时冻结当日计划、队列、挂起项目和机构清单，日末以仍控制的机构、人员、岗位、国库和预算结算。每实际投入一个研究人日消耗一份岗位和一资金。同日不重复投入。项目首次拨款时锁定超前成本，挂起保留进度。成果次日起可用。最近七个结算日记录开销、完成项目和未开工原因。预计天数采用当前资源与排期，未承诺未来现金、控制权和人员不变。
- `preset` 选预设，`plan` 设置份额、预算、允许超前天数及后备方向。`queue` 指定项目列表，空列表暂停自动排期，null 恢复默认顺序。`pause` 单独挂起或恢复节点。`pilot`、`produce`、`stop` 管理产线，`equip` 发起补充或换装，`leave` 退出预置合作。
- [工业日结](../crates/sim/src/hourly/economy.rs) 统一结算岗位、机器、电力、备件、生产预算和产量。知识改良依配置直接改变某种资源的产量。装备设计采用基础版的预设型号与用途选择。试点和改造占用本地机器日、岗位、电力、备件与资金。缺少任一投入均保留剩余工期并返回阻塞原因。试点完成后须再授权数量，允许按产线原有批次上限选择少量试产或满额生产。
- 生产许可和联合成果按开局协议生效。有效期为左闭右开。提供方先掌握成果，付费许可在国库全额付款后才可用。联合项目共享已取得的成果，未额外重复计费。终止后保留已取得成果和已产装备，是否允许已投产的产线继续生产取决于条款。
- 型号和库存由稳定键标识。同型号可补缺，跨型号以整支单位为批次换装。军令或接战使接收条件不成立时，运输阶段退回发货仓，训练阶段留在接收仓。武器型号倍率按可靠性调整，再交给[陆战公式](../crates/sim/src/hourly/army/combat.rs)。按型号核对开局库存与实装、累计生产、现有库存、运输训练、当前实装及战损，保持数量守恒。

## 本轮边界

六方向是通用规则和示例节点。海空项目目前示范工艺成果，舰队和航空兵使用装备的逻辑属于下一轮。未做逐部件自由设计、正式历史科技树或完整科研界面。技术合作仅执行预先声明的费用、成果与许可条款，在线谈判留给外交系统。装备运送使用地图道路与独立装运额度，尚未与民用货运共用运力。科研机构使用工业岗位，沿用军演人装账，未与人口包同时加载。

## 验证结果

[完整工作区日志](../output/round13-validation.log) 记录格式、Clippy -D warnings、构建、182 项测试、10 类存档对照和 11 个既有图形探针通过。工作区回归使用 `.\scripts\verify.ps1 *> output/round13-recheck.log`。本轮新增测试均为引擎测试。既有 Vulkan 验证层和注册表清单警告仍在。

- [14 个集成场景](../crates/sim/tests/technology.rs) 覆盖手动自动同序、跨日冻结、低份额累计、挂起和超前、机构控制变更、许可续产与终止、合作退出、经费及备件不足、换装中断、缺额补充和实战差异。365 日测试启用均衡预设，中途存读档，七个节点全部完成，未出现未授权的转产与换装。
- [存档校验](../crates/sim/src/hourly/save.rs) 验证修改进度、费用、当日排程、转产、累计生产、路径、数量、时间或回执后，即使重新计算摘要也会拒绝。科技版本为 `rules-v1.0/technology-11`，旧场景不生成新字段。
- 第 240 小时发出装备后连续运行 48 小时，与运输和训练中各保存、恢复一次的终局文件逐字节一致。两个文件的 SHA-256 均为 `EDCE7EF5CE11D7BF69E6C47EEB60CD11E6E09169433AE719BC80798F8871CFAD`。第十二轮原始陆战样例第 360 小时的文件与本轮回归文件也逐字节一致，legacy-v1 世界摘要保持不变。
