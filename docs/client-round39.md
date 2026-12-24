# 第 39 轮 · 政治、经济、工业与科技界面

2026-12-20 · [启动菜单](../scripts/play.cmd) · [战略地图](client-round38.md) · [开发计划](../PLAN.md)

在战略地图或普通剧本示意图按 **B**，也可以点击底部的「内政厅」。打开后暂停计时。点击行内按钮执行命令，点击行标题查看完整明细。滚轮或底部按钮翻页，Esc 逐层返回。返回地图后可按 C 换席、F5 存档、F9 读取。返回地图时保持暂停。

| 分页 | 看什么、怎么操作 |
| --- | --- |
| [政治与议案](../output/round39/screens/isles-0.png) | 查看支持率、法律、任职、利益集团及通报。按剧本提供的选项处理议案，查看可用状态、效果与处理记录。有政府分裂时可选择归属。法律和任命通过剧本选项触发。 |
| [财政预算](../output/round39/screens/channel-1.png) | 调整生产限额和研究优先顺序。日结后对照期初、期末、带正负号的净变动、支出与欠款。 |
| 人口就业 | 查年龄结构、就业和需求缺口，轮换行业顺序，有适用单位时可征募或复员。 |
| [工业生产](../output/round39/screens/isles-3.png) | 调节地区修复比例，启停设施。查库存、配方、熟练度、实际批次与生产瓶颈。[普通剧本示意图入口](../output/round39/screens/base-3.png)也可使用。 |
| 建筑工程 | 调整工程预算和优先顺序，依队列状态开工、暂停、继续、提级、备料或取消。费用和备料按引擎的百分之一单位核算。 |
| [科技研究](../output/round39/screens/channel-5.png) | 查看领域分配、前置项目、研究所、预计天数和阻塞原因。可应用方案、入队、出队、暂停或恢复。移除最后一项后回到自动安排。 |
| [修正来源](../output/round39/screens/isles-6.png) | 100 bp 等于 1%。查看剧本修正、地区来源、已完成科技、事件实例和选项、调用路径与生效区间。有生产日账时可按实例与效果编号核对封顶前后产量。 |

## 复现雾港供水

选择余烬群岛的极光同盟，按句点推进一小时。进入政治页，采纳清洗凝露网选项。修正来源会列出雾港淡水 +10000 bp，点开可查到 ember.isles:clean_nets。推进到第 48 小时，雾港淡水应为 34。切换到黑岩国席位后不应再看到本项修正。

## 实现与边界

[内政厅](../crates/client/src/atlas/office.rs)按当前包和席位视图生成条目。没有定义或当前无权查看时保留空态。余烬群岛主测议案，北海用 sample.northsea/channel.toml 验证研究。人口和工程用 sample.population 与 sample.engineering 扩展组合验证，三个菜单剧本均未覆盖所有系统。

[会话命令](../crates/session/src/domestic.rs)复用当前 MapHost、政府和请求序号。命令在引擎副本结算，只有接受时才替换战局并推进一小时。选择政府不推进时间。跨日沿用自动档。资源、时机等限制最终由模拟裁决，拒绝时显示回执。内政厅只在打开时加载七枚第 31 轮系统图标，退出释放句柄，沿用战略地图资源，不叠加新背景。未改模拟规则、包格式或存档版本。部分对象名和诊断保留原始键或引擎代号。实体鼠标和美术尚未人工签收。

## 复验

~~~powershell
./scripts/verify.ps1
./scripts/verify-office.ps1
./scripts/play.ps1 -Smoke ("output/menu-" + [guid]::NewGuid().ToString("N"))
./scripts/verify-soak.ps1
~~~

[完整回归](../output/round39/verify.log)包含 26 份短基线与 23 个常规图形探针。[长局](../output/round39/long.log)另有 14 份基线。界面文字和备料操作调整后另跑[客户端 Clippy](../output/round39/clippy.log)、[工作区测试](../output/round39/final-tests.log)、[菜单](../output/round39/menu.log)与[六张实机截图](../output/round39/screens.log)。隐藏窗口检查七页、明细返回、可用时调整修复、跨日、重载以及原存档摘要。图形日志仍有本机 Vulkan 验证层与注册表警告。

[源码 ZIP](../output/round39/IF-Engine-round39.zip) · [逐文件 SHA-256](../output/round39/round39.sha256) · [归档 SHA-256](../output/round39/archives.sha256)。解压到新目录，战局与配置另行保留。
