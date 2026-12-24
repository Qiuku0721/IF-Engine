# 第 43.12 轮 · 单机与联机命令、时钟和回执

[运行入口](../scripts/play.cmd) → 新游戏 → world.relief → 北湾联盟。来自菜单的战略地图及示意地图已使用 [MapHost 的本地时钟](../crates/session/src/map_view.rs)。远程客户端仍通过服务器连接房间。独立演示命令行保留旧接口。

## 操作与存档

- 暂停时在 B、K、D 面板下令，军队和维修快捷键同样入队。按英文句点结算一小时，地图空格推进到次日。T 轮换暂停、1、2、4 倍速。遇到事件、政府选择或条约待决时，检查各可玩席位，C 换席。选政府直接执行。定位、查看和切换席位均不推进。
- 队列按提交顺序结算。要先看到草案再提案，应在两条命令之间单步。B → 修正来源列出当前席位的请求号、小时和结果。一次批量提交的多条命令可能有不同结果。
- 地图 F5 保存主档，F9 重载，F6 读跨日自动档，F8 读上次覆盖前的备份。有未结算命令时，主档写入本地检查点，菜单显示待结算数量。检查点可恢复全部席位队列与会话回执。结算完毕继续写兼容世界档，保留世界状态和模拟记录，重新打开普通档后会话票据列表从空开始。读档保持暂停。只在存档验证通过后替换当前运行状态。
- 当前仍在本地同步执行结算与检查点回放。大规模长局耗时留给第 43.14 轮实测。

## 已接入会话层

[LocalClock](../crates/session/src/room/local.rs)在进程内使用 [Room](../crates/session/src/room.rs) 的队列、暂停、单步、调速、回执和日志回放。支持一个或多个本地人类席位，允许换席共享时钟。网络房间仍要求 2～4 个邀请。两种路径共享[部门命令转换](../crates/session/src/domestic.rs)。

1. 准备命令后提交，保留原命令做重试。入队票据不表示生效。暂停时下令不会推进时间。
2. 过期小时、请求冲突等在入队时拒绝。普通规则拒绝随同一小时的其他命令一起结算，保留拒绝回执。单步结算一次，运行时由单调毫秒时钟驱动。
3. 检查点包含待执行命令，恢复时指定当前席位，时钟暂停。网络格式 1 与本地格式 2 分开校验。可从普通世界档开局，有待执行命令时禁止只导出世界档。

## 验证记录

- [会话测试](../crates/session/tests/room.rs)覆盖两席暂停连发、无效比例、重复及冲突请求、换席、结算前后恢复、四倍速与世界档对照。另验单席导入、网络人数限制及两类检查点互斥。
- [北堤按钮逻辑测试](../crates/client/src/atlas/office/relief.rs)用原地图按钮构造 8 条共建命令，新路径显式单步，旧路径沿用即时推进。逐次操作和日末比较当前席位视图，第 168 小时恢复，第 336 小时签收 640，终局世界档逐字节相同。
- [工作区回归](../output/round43.12/regression.log)通过 390 项，含[损坏检查点与备份保护](../crates/session/tests/campaign.rs)。[全工程 Clippy](../output/round43.12/check.log)和格式检查通过。
- [菜单战役回归](../output/round43.12/campaign3.log)覆盖群岛双分支 720 小时、北海双分支 2160 小时和基础剧本重载。四条战役终局与历史基线一致，群岛两条另经联机对照。

```powershell
cargo test --locked -p game-session --test room local_clock
cargo test --locked -p game-client --bin game-client local_clock
cargo test --workspace --locked
cargo clippy --locked -p game-session --all-targets -- -D warnings
cargo fmt --all -- --check
```

## 图形与存档验收

[存档脚本](../scripts/verify-clock.ps1)用两个独立图形进程从离线包开局和恢复，再以源包检查。北湾在第 0 小时连续点击两种维修比例，并通过同一提交函数注入 10001 bp 越界值。南岸看不到北湾回执。重开后 3 条仍待结算，单步后两条成功，一条 InvalidRatio，生效比例 60%。第二小时没有重复执行。用客户端的 F5、F9、F6、F8 处理函数依次验证主档、24 小时自动档和第 0 小时队列备份。从备份再推进两小时，席位视图与原第 2 小时一致。脚本校对两次备份文件内容。[待结算截图](../output/round43.12/clock3/queue.png) · [回执截图](../output/round43.12/clock3/resume.png) · [读档日志](../output/round43.12/clock3.log) · [回执日志](../output/round43.12/clock3/resume.log)

[双端脚本](../scripts/verify-remote-map.ps1)在本机回环启动独立服务器和两个隐藏 Bevy 客户端。南岸第 8 小时断线重连，第 168 小时重启主机并恢复房间，推进到第 336 小时。北湾 5 条、南岸 3 条回执，四段席位可见性检查通过。双方各出 18000 点，累计签收 640。导出世界档与本地新时钟同路线 SHA-256 一致，均为 `73423A318FFA524588E072752087E03B0C2CE4C7463289981B4B247791DF8229`。[双端测量](../output/round43.12/remote-map3.log) · [本地对照](../output/round43.12/remote-map3/local.log) · [北湾终局](../output/round43.12/remote-map3/north-336.png) · [南岸终局](../output/round43.12/remote-map3/south-336.png)

本机调试构建、脚本驱动实际图形程序。双端从命令行进入战略地图，未测异机、弱网、公网或多人长期负载。席位文件和房间检查点留在本机。

## 回归与复验

群岛在第 1 小时遇到事件。修正原先直接跳到第 24 小时的图形验收脚本，先断言停表，再提交事件选择、继续推进。自动选择仅用于演练。[内政](../output/round43.12/office2.log) · [指挥部](../output/round43.12/command2.log) · [政务院](../output/round43.12/council3.log) · [独建与共建](../output/round43.12/relief-road.log)

```powershell
cargo build --locked --workspace
./scripts/verify-clock.ps1
./scripts/verify-remote-map.ps1
./scripts/verify-relief-road.ps1
./scripts/verify-office.ps1
./scripts/verify-command.ps1
./scripts/verify-council.ps1
./scripts/verify-campaign.ps1
```
