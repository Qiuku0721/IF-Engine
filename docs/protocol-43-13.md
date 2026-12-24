# 第 43.13 轮 · 会话接口与协议边界

2026-12-24 · [总体计划](../PLAN.md) · [架构复核](architecture-audit-before-44.md) · [43.12 操作和存档](clock-43-12.md)

单机和远程现在使用同一个命令转换入口和同一套战略地图视图。远程客户端等待首帧时只有内容定义和空视图，不创建本地世界，也不预选开局国家。按键、存档格式、房间协议版本和历史剧本规则保持原样。

## 工程边界

| 模块 | 责任 | 直接依赖的工作区模块 |
| --- | --- | --- |
| [game-protocol](../crates/protocol/src/lib.rs) | 内容清单、版本、席位指令、票据、全量与增量帧、视图转换 | content、sim |
| [game-transport](../crates/transport/src/lib.rs) | TCP 连接、消息长度、请求应答与 Peer | content、protocol |
| [game-session](../crates/session/src/room.rs) | 席位授权、命令排队、模拟、过滤和检查点 | content、protocol、sim |
| [game-client](../crates/client/Cargo.toml) | 桌面启动、地图表现、本地会话和远程连接选择 | content、protocol、session、transport |
| [game-server](../crates/server/Cargo.toml) | 监听、房间运行、持久化与连接管理 | content、protocol、session、transport，测试另用 sim |

客户端不再直接引用 game-sim 或链接 game-server。协议仍复用模拟模块公开的命令与可见数据类型，并查询规则版本。桌面端仍通过会话层间接包含单机模拟。此次没有拆分桌面启动器，也没有把全部类型迁出 sim。客户端本地推进和存档仍同步执行，线程与负载工作按计划留给 43.14。

## 命令和视图

1. [本地时钟](../crates/session/src/room/local.rs)和[远程面板](../crates/client/src/atlas/remote/panel.rs)共用 StrategyOrder 与 CommandContext::prepare。政府、下一请求号和结算小时来自可见状态。选择政府仍单独处理，面板导航不进入队列。
2. 权限与可见范围由会话和模拟控制。[房间](../crates/session/src/room/sync.rs)只发送对应席位的记录。远程先核对帧基线及摘要，再检查席位、政府、小时、地块、单位与票据映射。成功后整份替换界面数据。增量无法应用时重新拉取全量，不自动重发命令。
3. [地图投影](../crates/protocol/src/map.rs)由本地和远程共同调用。远程保留已过滤的战斗、编组、驻防、外交、救援与目标，补齐单位排序。旧版远程路径会丢掉战斗和编组字段。面板直接消费类型化的大厅、席位、地图与票据。此轮没有扩大远程可操作部门范围。
4. 房间协议仍为 1。原有 game_session::room 导出保留，既有脚本和房间文件继续使用原字段。[43.12 本地检查点](../output/round43.13/compat/pending.log)读出第 0 小时的 3 条待结算命令。[43.12 房间重放](../output/round43.13/compat/replay.log)导出结果与原存档一致。没有测试不同版本程序同时连接。

## 验收与复验

- [依赖及无图形构建](../output/round43.13/boundary.log)检查工作区直接依赖，扫描服务器和底层模块的常规依赖树，独立构建 game-server 和 game-peer，再构建桌面端。新增[协议测试](../crates/session/tests/room.rs)对比完整视图、增量、回执和冷启动，验证异常记录与席位隔离，以及远程入口没有可写世界。
- [存档复验](../output/round43.13/final-clock.log)覆盖暂停连发、换席、读档和备份恢复。[回执截图](../output/round43.13/final-clock/resume.png)
- [本机双端](../output/round43.13/final-remote-map.log)使用两个隐藏 Bevy 窗口、独立服务器、本机回环和调试构建。第 8 小时南岸断线重连，第 168 小时主机冷启动，至第 336 小时双方各投入 18000 点，签收 640。四组席位可见性检查通过。联机导出和[单机共建](../output/round43.13/final-remote-map/local.log)的世界档 SHA-256 同为 `73423A318FFA524588E072752087E03B0C2CE4C7463289981B4B247791DF8229`。[北湾](../output/round43.13/final-remote-map/north-336.png) · [南岸](../output/round43.13/final-remote-map/south-336.png)。异机、弱网、公网与多人长局未测。

- [工作区 393 项测试](../output/round43.13/workspace.log)、[全目标 Clippy](../output/round43.13/clippy.log)与格式检查通过。[五套大厅](../output/round43.13/lobby.log)分别验证全球、群岛、北海、联合作战和基础剧本的双席加入、准备、开局、掉线、重连与主机恢复。

在项目根目录使用 PowerShell 7。专项脚本默认生成独立目录，保留旧档。

```powershell
./scripts/verify-protocol.ps1
./scripts/verify-clock.ps1
./scripts/verify-remote-map.ps1
./scripts/play.ps1 -Smoke ("output/lobby-"+[guid]::NewGuid().ToString('N')) -LobbyTest
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```
