# 第 43.9 轮 · 国家目标、结算、第三国 AI 和战局消息

## 玩一局《共同走廊》

运行 [play.cmd](../scripts/play.cmd)，在新游戏中选 `world.corridor`。北湾联盟和南岸联邦可选，西岬共和国由电脑管理。开局日为 2048-03-01，时限 30 天。示例使用 earth-v1，三个虚构国家均无历史含义。

- 按 **G** 或点击地图下方的目标按钮可暂停并查阅进度。按 G 或 Esc 返回，手动恢复时间。滚轮、Page Up / Page Down 或翻页按钮查看较早消息。
- 按 **M** 切换消息偏好。推荐显示达标变化、与目标相关的本席维修调整、期限预警、达成或失败、周报和终局。仅关键消息保留预警、目标结果和终局。周报模式在关键消息之外保留每七天的汇总。偏好在本次地图会话内生效，重新启动后使用剧本默认值。
- 在北湾联盟选灯塔岛，用 **R** 逐次提高维修比例。库存和维修存在取舍。保持默认生产可在第 28 天达成储粮目标。第一天调到 90% 并保持，储粮会在第 25 天进入最后补救期，第 26 天因剩余天数不足而失败。预警按剩余日数计算，不保证当前产能足够补救。
- 第 30 天自动打开结算。个人和共同目标各自全部达成才算该组胜利。无目标的组显示「无目标」。胜负可提前确定，模拟仍持续到剧本最后一小时。

[第 12 天](../output/round43.9/accepted/checkpoint.png) · [默认终局](../output/round43.9/accepted/direct.png) · [电脑优先储备时的终局](../output/round43.9/accepted/reserve.png)

## 作者接口

参见[清单](../packs/world.corridor/manifest.toml)、[开局](../packs/world.corridor/opening.json)和[战役定义](../packs/world.corridor/campaign.json)。format 3 在清单顶层用 extensions 引用包含 campaign 的 JSON 文件。一个配置仅允许一个战役定义。未声明的旧剧本沿用原有玩法和存档版本。

| 字段 | 规则 |
| --- | --- |
| goals | 1～256 项，时限最多 3660 天。id 是提供包命名空间下的唯一键，title 为界面标题 |
| country | 国家键指定个人目标。省略或 null 表示共同目标。共同目标的指标值会对参与方公开，勿放入需要保密的库存 |
| region、metric | 指定区域。stock 为主资源库存下限，repair_points 为累计维修点下限，control 为实际控制国键。控制满足时取 1，否则取 0 |
| required_days、deadline | 从第 1 天至截止日（含）累计日末达标天数，不要求连续。到期后显示截止时的数值。累计天数加剩余日数小于要求时判负 |
| opponents | 国家键映射到 stock_target 和 repair_max_bp。电脑按现有国家 AI 的库存、需求和受损情况调整维修，10000 基点等于 100%。至少保留一个玩家席位 |
| messages | recommended、focus 或 weekly，默认 recommended |

电脑在首小时获得国家授权，不占用玩家邀请。玩家不能换入电脑席位或代其提交命令。独立电脑与断线代管、玩家主动委托分别处理。此轮验证了生产与维修策略。外交草案、完整军事战略和远程图形席位仍有后续工作。

## 复验与边界

战役存档使用 campaign-17，保留每项目标截至当前日或截止日的日末样本。进度、消息和个人及共同结果由样本及本席命令记录生成。读取报告不会写入战局，也不发放重复奖励。房间只投影本席个人目标与共同目标，模组源文件中的规则本身可见。

在根目录用 PowerShell 7 构建工作区后运行 `./scripts/verify-goals.ps1`。脚本复制独立包，对照第 12 天恢复与连续 30 天，随后只把电脑的库存目标从 400 调为 10000，复跑并截取结算。两局共用原始开局和引擎。[专项日志](../output/round43.9/accepted.log) · [381 项工作区测试](../output/round43.9/regression.log) · [Clippy](../output/round43.9/check.log) · [四端摘要和离线恢复](../output/round43.9/distribution/results.log)

- [内容测试](../crates/content/tests/compiled.rs)覆盖无效引用、重复目标、期限、电脑策略和离线重载。
- [模拟测试](../crates/sim/tests/campaign.rs)覆盖玩家维修取舍、串并行一致、结算前后恢复、消息过滤及电脑权限。
- [会话测试](../crates/session/tests/campaign.rs)核对本地换席、房间邀请及两个席位收到的目标。此项为本机房间数据测试，未做异机弱网实战。
