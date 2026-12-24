# 第 40 轮 · 陆海空军、战斗与后勤界面

2026-12-20 · [启动菜单](../scripts/play.cmd) · [战略地图](client-round38.md) · [内政厅](client-round39.md) · [计划](../PLAN.md)

从战略地图或地区示意图按 **K** 或点击右下「指挥部」。进入后暂停。点击条目查看完整路线和编队，滚轮翻页，Esc 逐层返回。按句点推进一小时，也可点击「到次日」。回到地图后按 F5 存档、F9 读档、C 换席，I 保留原陆军快捷操作，B 进入内政厅。

## 复现一次联合登陆

在「新游戏」选 **sample.joint** 和甲方 **demo:a**。开局按 K，进入「联合指挥」，点开目标 demo:beach 核对路线和出动编队。Esc 返回，点击该行的「登陆」。第 1 小时可见准备中的行动。按八次句点到第 9 小时，「战况战果」列出第 6 小时登陆成功。此时「后勤运输」可查 demo:marines 口粮 47、消耗品 117，demo:passage 从 demo:west 到 demo:haven，经过 demo:sound。可保存并读回核对。

| 分页 | 操作和读数 |
| --- | --- |
| [陆军调度](../output/round40/final/channel-0.png) | 北海选 official.channel 的法国。先锋一队可向 ns:r_bel1 进攻，也可查看己方行军分段、公里数与抵达时刻。可改变姿态、停止行军或改编、撤退。 |
| [海军行动](../output/round40/final/joint-1.png) | 各舰队依舰种选择制海、搜索、截击、封锁、运输或护航。预览航线、油耗、出动和留守数。 |
| [空军行动](../output/round40/final/joint-2.png) | 按机型和空域选择制空、侦察或对沿岸目标轰炸、支援。未通过预览的任务显示原因。 |
| [联合指挥](../output/round40/final/joint-3.png) | 查看阶段、剩余时间、燃料和各编队投入数。可下达登陆或召回命令。 |
| [战况战果](../output/round40/final/joint-4.png) | 读取可见行动记录与接触情报，核对控制权变更、投入、受击、人员与装备损失。 |
| [后勤运输](../output/round40/final/joint-5.png) | 对照军需在途量、补给站、部队三类存量和满足率、累计消耗和中断。运输线显示额定容量，订单另列实发、签收、损失与批次位置。 |
| [编制装备](../output/round40/final/channel-6.png) | 按模板查看编制及携行上限，对照现役型号与库存，查看调拨路径和训练完成时刻。兼容时可补充或整建制换装，舰机列出同类同乘员数的候选型号。 |

## 范围与限制

[指挥部](../crates/client/src/atlas/office/command.rs)复用[内政厅框架](../crates/client/src/atlas/office.rs)，打开时载入第 34 轮七枚军标，退出释放句柄。各项使用当前包定义与席位视图。北海没有海空行动，余烬群岛与基础包没有联合战区，保留[空态](../output/round40/final/isles-2.png)。部分对象沿用剧本键。没有改动剧本、模拟规则或存档格式。

海空单编队任务默认驻留 4 小时，登陆 12 小时，按全强度、零预留请求。登陆自动集合驻地可用的运输舰、驱逐舰、巡洋舰、战斗机和支援机。实际出动由引擎按航程、油量和基地能力裁定。界面尚不能自选联合编队或调整任务时长。[会话命令](../crates/session/src/domestic.rs)在引擎副本上执行，指挥部获准才推进一小时，拒绝不扣时间。跨日沿用自动档。

## 复验

在项目根目录使用 PowerShell 7。先完成构建，再运行图形专项。

~~~powershell
./scripts/verify.ps1
./scripts/verify-command.ps1
./scripts/verify-office.ps1
./scripts/play.ps1 -Smoke ("output/menu-" + [guid]::NewGuid().ToString("N"))
./scripts/verify-soak.ps1
~~~

[完整回归](../output/round40/verify.log)匹配 26 份短基线，[发布长局](../output/round40/long.log)匹配 14 份。撤退按钮与提示调整后复验[客户端 Clippy](../output/round40/clippy.log)、[工作区测试](../output/round40/final-tests.log)、[四剧本开局与继续](../output/round40/final-menu.log)、[指挥部 11 张实拍](../output/round40/final-screens.log)与[内政厅 6 张实拍](../output/round40/office.log)。图形探针使用隔离战局检查分页、点击、明细、军令、另存重载和原档摘要。仍有本机 Vulkan 验证层及注册表警告。未做实体鼠标与人工美术签收。

[源码 ZIP](../output/round40/IF-Engine-round40.zip) · [逐文件校验](../output/round40/round40.sha256) · [归档校验](../output/round40/archives.sha256)。解压到新目录，另行保留战局和配置。
