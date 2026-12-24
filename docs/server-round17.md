# 第十七轮 · 独立服务器、房间与恢复

2026-12-18 · [总体计划](../PLAN.md#联机与存档) · [国家 AI](ai-round16.md) · [开发记录](development-log.md)

[game-server](../crates/server/src/main.rs) 在一个独立进程内托管一个房间，支持 2 至 4 个预分配国家。只需要逻辑内容，无需 Bevy、图集、窗口或账号服务。[game-peer](../crates/server/src/bin/game-peer.rs) 是逐行读写 JSON 的直连客户端。房主也使用客户端。图形演示继续使用本地会话。

## 复跑

在项目根目录用 PowerShell 7 运行。专项脚本使用自动分配的本机端口，退出时收回自己启动的进程。每次使用新的输出目录。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','-p','game-cli','-p','game-server','--locked')
.\scripts\cargo.ps1 -CargoArguments @('test','-p','game-session','--test','room','--locked')
.\scripts\cargo.ps1 -CargoArguments @('test','-p','game-server','--lib','--locked')
.\scripts\verify-room.ps1
~~~

[双席脚本](../scripts/verify-room.ps1) 会编译联合演练与外交规则，启动服务器和两个客户端，在收到授权但尚未结算时强制结束服务器。续局后处理首小时，在授权待生效时断开甲方，再接回并重发请求 1。应返回原回执，乙方看不到甲方的计划和回执。至第 4 小时共有四条 AI 回执，下一个请求号为 6。与单机直跑比对成功后打印 `room saves match`。

## 手动开房

在第一个终端执行以下命令。示例目录应尚未占用。新的房间目录和逻辑包是两个独立目录。若使用普通模组，把最后的逻辑包路径换成包目录列表，并在配置里填写该剧本的国家键。

~~~powershell
New-Item -ItemType Directory -Force output | Out-Null
.\target\debug\game-cli.exe diplomacy-compile packs/sample.joint/map.json packs/sample.joint/joint.json packs/sample.diplomacy/rules.json 1939-09-01 output/net-content
.\target\debug\game-server.exe new 127.0.0.1:0 output/net-room packs/sample.room/room.json output/net-content/logic.json
~~~

服务器打印的 `地址:端口#房间码` 用于找到本次启动的房间。每次启动生成新码。先在另一个终端用下面第一条命令查看人数、国家、规则、包锁、内容摘要和准备状态。将示例地址替换为实际输出并保留引号。随后分别在两个终端运行第二、第三条命令，两条命令都保持运行。

~~~powershell
.\target\debug\game-peer.exe '127.0.0.1:端口#房间码'
.\target\debug\game-peer.exe '127.0.0.1:端口#房间码' output/net-room/seat-0.json output/net-content/logic.json
.\target\debug\game-peer.exe '127.0.0.1:端口#房间码' output/net-room/seat-1.json output/net-content/logic.json
~~~

只给每位玩家自己的席位文件。房主是配置中的第一席。房间码不能替代席位文件。开局、读档、重连都按同一国家键和独立随机凭据确认身份。协议采用明文 TCP，仅用于本机或可信网络。跨机时需要指定实际可达的监听地址并自行准备相同的内容。不要把席位文件、完整房间目录或主机存档公开。

每行输入一条命令，输出中的 view 是合并后的本席状态。空行或 poll 刷新，full 请求完整替换，quit 断开。命令行空闲时每两秒轮询一次。各席先轮询再准备，房主看到全员准备后开局。若返回版本过旧，先核对刷新后的视图。房主可以在暂停时逐小时推进。

| 输入 | 效果 |
| --- | --- |
| `{"ready":true}` | 本席准备。开局前掉线需重新准备 |
| `"start"` | 房主开局，初始暂停 |
| `"step"` | 暂停时处理一小时。调速权限默认属于房主 |
| `{"speed":2}` | 每秒至多推进两个游戏小时，可选 0、1、2、4。0 暂停 |
| `{"side":{"slot":2,"generation":1}}` | 仅在分裂待选时使用。目标从本人 state.authority.choices 取值 |

例如甲方开局第 0 小时可在暂停时提交下列命令。随后房主输入 "step"。实际参数从 state.next_tick、next_request、state.government 和 region/地区键 的 id 读取。相同请求重试要保留原时刻、编号和全部参数。

~~~json
{"submit":{"tick":0,"intent":{"repair":{"request":1,"government":{"slot":0,"generation":1},"region":3,"value_bp":1200}}}}
~~~

## 恢复与备份

- 普通掉线后重新运行原客户端命令。对端关闭或连接读写超时后主机释放连接，保留席位。默认等待 30 秒，未启用临时代管时一直等本人。示例[房间设置](../packs/sample.room/room.json)允许超时后临时代管，调速仍由房主负责。超时不会自动解除手动暂停。等待期用单调时钟，模拟时钟不追补断线时长。
- 临时代管仅在没有原授权和待批准控制命令时追加地区维修委托，库存目标 100，维修上限 1500 基点。已有个人授权按原约定继续，重连只撤销房间创建的临时授权。重连时先看到本人的真实状态和待处理请求，自动撤销通过下一次命令阶段阻止临时计划，下一边界清除授权。已完成任务和已执行设置保留。
- 关服后用第一条命令续局，重新复制房间地址。席位文件沿用，连接和客户端缓存重建，恢复时暂停。第二条命令导出仅含已结算世界的普通引擎档。完整续局必须保留 room.json、席位文件及原内容。也可在新房配置的 save 字段指定原有普通引擎档路径，该方式重新分配联机身份。

~~~powershell
.\target\debug\game-server.exe resume 127.0.0.1:0 output/net-room output/net-content/logic.json
.\target\debug\game-server.exe export output/net-export.json output/net-room output/net-content/logic.json
.\target\debug\game-cli.exe inspect output/net-export.json
~~~

- [持久化](../crates/session/src/room/checkpoint.rs)将开局档、当前档、配置、席位凭据摘要和按序命令记录打包。成功落盘后才发布变更，保留前一份 room.backup.json。恢复时校验内容、席位映射和存档业务状态，从开局档复核命令记录与当前档是否一致，并恢复未执行队列。重连只传当前可见状态。出现损坏时保留原目录，在新目录复制备份为 room.json 后用原内容执行 resume。备份可能少一次更新，重试前核对时刻和本席回执。校验和只用于发现损坏。

## 同步契约

1. [传输层](../crates/server/src/lib.rs)使用四字节大端长度和 UTF-8 JSON。请求上限 256 KiB，响应上限 8 MiB，读写超时各 15 秒。房间状态变更串行处理，套接字读写在房间锁外。房间码随进程启动变化，连接编号只在本次启动内有效。
2. [会话层](../crates/session/src/room.rs)分别检查网络协议 1、游戏版本、规则能力 rules-v1.0/ai-14、内容 API 1、包锁和场景摘要。普通包逐项核对顺序、版本、API 和文件摘要。编译地图走重验后的逻辑摘要，本地外观与图集不参与。差异时拒绝加入，手动导入相同内容后重试。房间文件格式 1 与引擎存档格式独立。
3. [小时引擎](../crates/sim/src/hourly.rs)的 step_batch 接受维修、预算、人口、工程、事件、陆军、科技、联合、外交和控制十类意图。先处理原定时命令，再按主机收单顺序处理多席意图，随后执行 AI。每小时普通排队上限 128 条，保留必要决策和接管通道。ticket/请求号 记录入队序号和结算回执。重复提交同一请求只返回该记录，同号异义、错误政府和过期新请求被拒。边界换代时再次检查。待选阵营、事件和条约由有权限的席位处理，其他席位只能看到房间暂停及自己的决策列表。
4. [同步层](../crates/session/src/room/sync.rs)从已有席位视图生成地区、部队、回执与专题记录。首次连接、换代、选边或基础版本不符时全量替换。正常轮询传变化与移除列表。客户端先验证会话、席位、基础版本和目标摘要，成功后原子替换本地缓存。漏增量或摘要不符时重新取整份状态，不重发命令。

## 2026-12-18 验收记录

[第十六轮基线复跑](../output/round17-baseline.log)通过六组专项测试及五项文件对照。[最终全量验证](../output/round17-final.log)通过格式、严格 Clippy、全工作区构建、280 项测试、15 类存档对照与 11 个图形探针。验证进程已退出。图形日志仍可见 Vulkan 验证层和注册表清单警告。

- [联机导出](../output/verify-320c1a4f/room-restored.json) 与 [单机直跑](../output/verify-320c1a4f/room-direct.json) 的 SHA-256 均为 3FB1AC2DDD988B89CD74782849D934AB5F1C1037C31D47BADCA70CAD53035B49。另见 [第 4 小时甲方视图](../output/verify-320c1a4f/room-visible.json)。
- [本轮 AI 直跑](../output/verify-320c1a4f/ai-direct.json) 与 [第十六轮原文件](../output/verify-2aaf5e5c/ai-direct.json) 的 SHA-256 均为 69D2761E1C005FA51E2E80E5F2B4DCEDA65496E5580052788E8C5DDB88B761F5。该对照限于同一剧本和输入。
- 回归目录在 output 下，已由 Git 忽略。复跑会生成新目录，席位文件应留在本机。

## 验收边界

[房间测试](../crates/session/tests/room.rs)覆盖授权、暂停、同小时混合命令、政府变化、丢回执、队列容量和缓存恢复。[传输测试](../crates/server/src/lib.rs)使用北海地图和四个回环 TCP 连接，依次掉线重入，核对各自完整视图与单机世界。另验证写盘失败不发布加入结果，以及重算校验和后不能用另一份有效世界替换当前档。

本轮没有运行两台实体机、跨家庭网络、中继、弱网 60 分钟或公网组局验收。没有自动分发模组、传输加密或图形联机大厅。原型每次写入完整检查点，主机冷启动重演历史，提交时在副本上试算当前批次。长局下的存档大小、回执增长、流量、重演时间和提交开销留给第十八轮实测。
