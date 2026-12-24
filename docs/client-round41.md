# 第 41 轮 · 政务院

从 [启动菜单](../scripts/play.cmd) 开局，在战略地图或普通剧本的示意图按 **D**，也可点底栏「政务院」。打开时暂停。点击条目阅读完整内容，滚轮翻页，Esc 逐层返回。回到地图按 C 换席、F5 保存、F9 读档。B 内政厅、K 指挥部、I 军令和 F3 外观面板保留。

## 在余烬群岛处理旱季供水

选择 ember.isles 的极光同盟 ember.isles:aurora。开局按 D 进入「待决事件」，点击「到次日」，会在第 1 小时停下。[雾港议案](../output/round41/final/isles-3.png)有两个选项。第一项消耗 4 份水清洗凝露网，接下来 6 天集水量翻倍。第二项开窖补充 10 份水。读完明细按 Esc，在对应行点击「采纳」。到[事件记录](../output/round41/final/isles-4.png)核对来源与结算效果。换席后看不到该国的议案。北海选择 official.channel 的法国可复验[里尔粮站](../output/round41/final/channel-3.png)。

政务院的「到次日」调用引擎的自动推进，遇到本席位须选政府、处理事件或答复条约时暂停。句点可以主动推进一小时。逐次下令也会消耗时间，请留意截止时刻。获准的命令推进一小时，选政府除外。拒绝执行时不提交模拟副本。跨日沿用自动保存。

## 启用外交与内阁示例

四个基准开局没有启用外交规则。可在根目录用 PowerShell 7 创建以下两个本地配置，各执行一次。配置名已存在时可直接从菜单选择。依赖由工坊解析，保存配置后再打开新游戏。

~~~powershell
./target/debug/game-cli.exe mods create packs output/mod-profiles council.talk sample.diplomacy
./target/debug/game-cli.exe mods create packs output/mod-profiles council.cabinet sample.cabinet
./scripts/play.cmd
~~~

- **council.talk** 使用 sample.joint 和 sample.diplomacy。选择 demo:a，在[外交关系](../output/round41/final/talk-1.png)点「互不侵犯」，到「条约谈判」点「提案」。草案仅起草方可见。回到地图按 C 切到 demo:b，按 D 打开[待签条约](../output/round41/final/talk-2.png)，可签署、拒绝或改为中立。改稿后原签名不能沿用，需回到甲方确认新版。双方签署后可查看[请求号和签字摘要](../output/round41/final/talk-6.png)，再按句点核实生效。
- **council.cabinet** 使用 base 和 sample.cabinet。选择 base:alder，打开[内阁职务](../output/round41/final/minister-0.png)，经济工业一职由 Alder Reformer 担任。政府协调、外交、军事显示空缺。职务和人物取自本席位，空缺与未启用名册分开显示。任命沿用剧本事件规则。
- **AI 委托** 在[委托页](../output/round41/final/isles-5.png)点「委托」或「授权」，核对下小时指令，按一次句点检查当前控制和计划。点「接管」再按一次句点，检查已恢复人工，查看[控制权回执](../output/round41/final/base-6.png)。回执页读取同席位、同代政府最近 32 条控制命令，另列 AI 行动、外交执行与签字记录。接管不会撤销已执行的命令。

## 范围与复验

[界面](../crates/client/src/atlas/office/council.rs)按场景加载第 31 轮七枚图标和第 29 轮通用人物剪影，关闭时释放句柄。外交按钮经席位预览筛选。起草限非公开双边互不侵犯、中立或同盟，签署期限最长 72 小时。没有多边条款编辑器。AI 提供地区修复和国家统筹预设，库存目标 20，修复上限 10%。国家统筹在可用时另设生产限额 100 和研究限额 10。没有自定义数值编辑器。部分地区、事件和扩展条款保留剧本键或引擎标识。没有修改剧本、模拟结算规则或存档格式。

~~~powershell
./scripts/verify.ps1
./scripts/verify-council.ps1
./scripts/verify-command.ps1
./scripts/verify-office.ps1
./scripts/play.ps1 -Smoke ("output/menu-" + [guid]::NewGuid().ToString("N"))
./scripts/verify-soak.ps1
~~~

[5 项专项测试](../output/round41/tests.log)覆盖权限、修订、拒绝、事件、名册与接管。[12 张实拍](../output/round41/final.log)使用独立战局，经过分页点击、明细、另存重载和原档摘要核对。工作区 366 项测试通过，26 份短基线和 14 份长局基线匹配。四剧本开局和继续、指挥部 11 张及内政厅 6 张实拍通过。另见[工作区回归](../output/round41/verify.log)、[发布长局](../output/round41/soak.log)、[四剧本菜单](../output/round41/menu.log)、[指挥部](../output/round41/command.log)和[内政厅](../output/round41/office.log)。本机 Vulkan 验证层缺失与注册表警告仍在。未做实体鼠标验收或人工美术签收。

[源码 ZIP](../output/round41/IF-Engine-round41.zip) · [逐文件校验](../output/round41/round41.sha256) · [归档校验](../output/round41/archives.sha256)。请解压到新目录，另行保留配置和战局。
