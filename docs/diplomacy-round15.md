# 第十五轮 · 外交与战争状态引擎

2026-12-18 · [小时与战争规则](rules-v1.md) · [外交设计 DIP-01 至 DIP-09](seven-system-design.md) · [联合任务前置](joint-round14.md)

## 复现

在项目根目录用 PowerShell 运行。专项脚本创建独立输出目录，自动从草案读取本局摘要，再由对方签署。每步保留命令、观察日志和完整存档。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','-p','game-cli','--locked')
.\scripts\cargo.ps1 -CargoArguments @('test','-p','game-sim','--test','diplomacy','--locked')
.\scripts\verify-diplomacy.ps1
~~~

手动开局使用未占用的输出路径。先编译 [联合演练](../packs/sample.joint/) 和 [外交配置](../packs/sample.diplomacy/rules.json)，再发出 [宣战命令](../packs/sample.diplomacy/declare.json)。

~~~powershell
$j='packs/sample.joint'
$p='packs/sample.diplomacy'
$cli='.\target\debug\game-cli.exe'
& $cli diplomacy-compile "$j/map.json" "$j/joint.json" "$p/rules.json" 1939-09-01 output/dip-demo
$logic='output/dip-demo/logic.json'
& $cli diplomacy-run $logic demo:a 1 output/dip-declared.json - "$p/declare.json"
& $cli joint-run $logic demo:a 13 output/dip-landing.json output/dip-declared.json "$j/landing.json"
& $cli diplomacy-run $logic demo:a 1 output/dip-draft.json output/dip-landing.json "$p/truce.json"
& $cli inspect output/dip-draft.json
~~~

参数顺序为逻辑包、观察席位、小时数、新存档、可选旧存档和可选指令。首条命令占一个小时。日志首行 `diplomacy=` 后为本席视图。修订号和政府槽位仅在本局内有意义。地区编号按逻辑包排序，可用 `inspect` 复核。样例中东滩为 0，东港为 1，避风港为 2，西港为 3。

## 状态与接口

- [内容层](../crates/content/src/diplomacy.rs) 的 `Compiled::with_diplomacy` 或 `Validated::with_diplomacy` 在已有陆战剧本上启用。开局目标为空时处于和平，非空时由陆战包两方在第 0 小时开战。启用后不再用预置交战时段判定敌我。未启用时不序列化外交状态，原有摘要和版本选择保持原样。
- [模拟接口](../crates/sim/src/hourly/diplomacy.rs) 提供 `preview_diplomacy`、`step_diplomacy`、`step_diplomacy_batch` 和 `diplomacy_view`。[地图会话](../crates/session/src/map_view.rs) 对应 `preview_diplomacy`、`negotiate`、`diplomacy`。预览用工作副本执行即将到来的边界。批量接口按主机接收顺序处理同小时还价。单条同请求重放返回原回执且不推进时间，同号异义或跨模块重号拒绝。
- 政府代数和席位校验沿用现有权限。未提案的草稿只给作者，包括已过期的草稿。私人协议只给当事政府。债务、付款明细和撤军单位按席位过滤。完整 JSON 存档属于主机，不能当作局部视图分发。
- [结算](../crates/sim/src/hourly/diplomacy/settlement.rs) 位于政府变更之后、军令之前。先处理到期和已批准协议，再按主机顺序重验宣战、参战、投降与退约，最后执行到期付款和撤军检查。主机回执 Applied 表示已接收，单方决定的最终结果见 `decisions[].applied`。同小时竞争失败时为 false。军令、到货和战斗读取新权限。

| 操作 | 规则 |
| --- | --- |
| draft、propose | 草案列明带代数的所有政府、公开性、签字截止时刻、可选终止时刻和条款。提案人提交 revision 和 digest 并签第一票。截止和终止都采用半开区间 |
| revise、approve、reject | 还价产生新修订和新摘要，签字重新收集。旧版提案作废。持续授权的改约在全部签字并生效之前保留原约。已发生的领土或资金交割不能靠改约撤销 |
| declare、join | 必须有政治目标。参战还需同盟或定向保障，经济关系不能直接触发。遇禁止条款需显式提交 breach，否则拒绝。违约记录保留责任方 |
| exit | 撤销一般合作权。中立、不侵犯、停火、赔款或和平义务需显式违约。已交付财物和欠款继续留账 |
| surrender | 交战政府明确投降后停止该场战争的敌对行动，投降方暂停军事指挥，保留余部、伤亡和库存。正式和平仍须各方批准 |

### 授权与实物

- 关系记录承认、同盟、保障、禁止条款、违约和参战阵营。通行指定控制方、使用方和地区。基地许可用于任务出动、返航与备降。联合指挥按单支部队授权，允许行军、进攻、驻防、停令和撤退，不能转走编制与装备。撤权时重新检查在执行的行动。
- 科技许可绑定已配置的研究或生产协议。开启 `require_licenses` 后，许可费和权利都要有有效条约。仍需满足原有知识、期限和支付条件。已产装备与已得知识保留。停约后续产按型号协议处理。
- 货运继续由原账本计量。禁运阻止新发货。开启 `require_transit` 时第三方中转点需显式通行权。冻结与恢复不改货权和托管，到达时收货方已失去控制则扣留。收缴由原货运结算一次，并退还对应托管款。
- 继任保留同槽义务及历史签名。未签完的旧代提案失效。分裂暂停已有联合指挥，原合同、在途和托管不复制。转约需原合同相关方及新承担方共同签字。当前每国仅一个席位，选边后不能替未获席位的一方签字。无人代表时保留原约或按现有货运争议流程冻结。

### 从停火到战后

[停火示例](../packs/sample.diplomacy/truce.json) 的 areas 为空表示全部战区，也可填写陆区或海区稳定键。海区覆盖对应空域。区域停火不消除其他地区的交战权限。边上遭遇检查两端。停火清除覆盖区的接触，不再追加伤害。出航任务按航程、燃料和基地条件返航，非敌对运输仍按合同处理。

[和平示例](../packs/sample.diplomacy/peace.json) 将地区预期控制方、正式归属、实际管理、人员与装备返还、现金赔付分别列出。生效前再次核验整份协议。目标易手时整份失效。当地设施和库存原地保留，控制方接手生产，合法归属用于占领折减。地图原有行政区划和外部主张不变。

部队沿合法陆路逐段撤回，默认期限 168 小时。无路可走时保留番号和人装，超时扣留。俘虏按单位转回人员池，死亡与伤病不重复结算。有型号账时归还装备从退出使用账转入接收政府首个受控地区的库存，无科技包时保留单位归还记录。赔款首期在生效时支付，之后按小时周期结算，最多付到国库可用额，欠款滚入下一期。

## 边界

本轮限定一个同时活动的战区、两方阵营，可加入额外政府。停火与和平须所有参战政府同意。多场独立战争、联盟内部单独媾和、跨海自动撤军、未分配席位的代理签字、完整共同工程和租借谈判、正式图形外交界面均未覆盖。国家 AI 和独立服务器分别按第十六、十七轮安排。

[存档校验](../crates/sim/src/hourly/diplomacy/check.rs) 配合 [版本与校验和](../crates/sim/src/hourly/save.rs) 使用。外交档为 `rules-v1.0/diplomacy-13`，需要相同逻辑包。检查签名、请求历史、战争授权、法定归属、付款与撤军记录。校验和用于检测损坏，不提供数字签名。

## 2026-12-18 验收记录

[完整日志](../output/round15-validation.log) 最后一行为 `verification finished`。格式、Clippy 全目标严格检查、工作区构建、234 项测试、13 类存档字节对照及 11 个既有图形探针通过。新增 [30 项外交集成测试](../crates/sim/tests/diplomacy.rs) 和 1 项重算校验和后的异常存档测试。图形探针仍有既有 Vulkan 验证层及注册表清单警告。

| 复核项 | 结果 |
| --- | --- |
| 宣战与批准 | 处理第 0 小时发出宣战，第 1 小时边界生效后接受登陆。第 17 小时停火，第 20 小时交还东滩。签字后目标在战斗中易手的独立用例拒绝了整份和平协议，未扣款 |
| 赔款和撤离 | 第 20、44、68 小时各支付 200。第 96 小时已付 600，甲方登陆部队尚未撤离。第 188 小时转扣留，人员和装备保留。战争状态仍为 Peace |
| 同小时交割与到货 | 另一用例在第 31 小时改变收货地区控制方。60 箱到达后扣留，120 托管仍在。再签收缴条款后只入库一次，托管退清，运输损失为零 |
| 串并行 | 批准后读档，串行和 Rayon 并行逐小时核对 96 小时状态摘要并比对最终存档 |
| [96 小时直跑](../output/verify-c0a63475/dip-direct.json) 与 [中途恢复](../output/verify-c0a63475/dip-restored.json) | 从第 20 小时签字档推进至第 96 小时，与第 30 小时换席读档路径相同。SHA-256 为 `9212E2E9C6A6E86093DE945B7F66323A9D9EBDDA4473BB38D9C91E1B32F5244B` |
| [90 日演练](../output/verify-c0a63475/peace90.json) 与 [恢复路径](../output/verify-c0a63475/peace90-restored.json) | 分别从第 20 和 30 小时恢复至第 2,160 小时。SHA-256 均为 `B72A6805619E637EA19C8960D2FCC54A64824EAAA995A03ACB7BEF0BA956A015` |
| [第十四轮原档](../output/verify-ce290c1c/joint-return.json) 与 [本轮续算](../output/verify-c0a63475/legacy90.json) | 原逻辑包返航档从第 13 小时推进 2,147 小时，与上轮 90 日基线相同，SHA-256 为 `B95788D2EBCD2576E55761ECBA15A07AED7A95D9FA8C7F5B3E0DB861CF44460C` |

本机输出位于 [回归目录](../output/verify-c0a63475/)，由 Git 忽略。长局对照在专项脚本之后另行执行，限固定内容包和上述输入。
