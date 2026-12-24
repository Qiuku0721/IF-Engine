# 第 43.16 轮 · 两岸互助与模组接口

2026-12-24 · [总体计划](../PLAN.md) · [启动游戏](../scripts/play.cmd) · [战役定义](../packs/world.compact/campaign.json) · [开局与运输线](../packs/world.compact/opening.json)

## 在游戏里观察三种结果

新游戏选择 `world.compact` → 北湾联盟。按 G 查看承诺、目标和消息。按空格推进至次日，C 切换人类席位。西岬由电脑控制。该包使用 earth-v1，开局为 2048-03-01，共 14 天，所有国家和承诺都是架空演练。

| 分支 | 操作与结果 | 北湾个人 / 共同 |
| --- | --- | --- |
| [在途](../output/round43.16/run/transit.png) | 不调整生产，推进至第 5 天末。北湾库存从 30 增至 80，保留 20，发出 60。第 7 天才签收 | 待定 / 待定 |
| [履约](../output/round43.16/run/success.png) | 保持默认分配。第 7 天南岸收足 60，第 10 天回发 20，第 12 天北湾签收。第 14 天西岬累计 42000 维修点 | 达成 / 达成 |
| [部分交付](../output/round43.16/run/breach.png) | 开局按 B → 工业生产，白帆湾连续三次加 10%，每次按英文句点结算后再点。日产从 10 降至 7。第 5 天可发 45，第 7 天南岸实际收到 45 并保留，后续回援取消。北湾靠整修完成个人目标 | 达成 / 失败 |
| [电脑保守](../output/round43.16/run/reserve.png) | 在副本中只把西岬港库存门槛改为 10000。双方仍履约，西岬工程为 0，未达到 12000 点 | 达成 / 失败 |

第 14 天北湾个人目标要求储备达到 110 或累计维修达到 30000。共同目标要求两笔物资均按期签收且西岬工程达标。每个条件一旦满足规定的达标天数便保留结果。玩家可以在同一组规则下看到国内建设和对外供给的取舍。

## 作者接口

使用格式 3 清单和独立的 extensions 文件。示例源码在 [world.compact](../packs/world.compact)。改包后新建战局，以原包读取原存档。通过命令行导出、离线编译或移除均不需要修改 Rust。已有可视化事件编辑器未增加这些字段的表单。

### 组合目标

- 在 `campaign.goals` 中用 `metric.all` 或 `metric.any` 引用 2～16 个不同的基础目标 ID。只支持一层组合，禁止重复、自引用和组合嵌套。每项 ID 使用包名空间。
- 基础目标继续按日末累计。先采样所有基础项，再按已达标项数采样组合。声明顺序不影响结果。子项截止日不能晚于组合截止日。组合本身仍使用 `required_days`，设为 1 表示首次满足即可。共同项只能引用共同条件，个人项还可引用本人条件。
- `component: true` 标记仅作为条件的基础项。它仍显示进度，但不再独立计入个人或共同胜负。默认值为 false。若使用“任选其一”，通常应将两个子项均设为 true，避免同时要求它们独立获胜。
- `metric.delivered` 引用一条承诺。目标地区必须为目的地，截止日等于到期日，达标天数为 1。只按实际签收判定，发出量、目的地其他库存均不计入。

### 对手策略

`campaign.opponents.<国家>.sites.<地区>` 覆盖本地的 `stock_target` 和 `repair_max_bp`。仅允许开局由该电脑控制的地区。国家上限为 10000 基点，地区上限不能超过国家授权。缺货、待交付的货运需求或库存低于门槛时优先保产，否则指定地区采用设定比例。示例的国家上限 4000，西岬港采用 3000，库存门槛为 100。未指定地区沿用原规划。此项只覆盖库存和维修策略，不自动替玩家签约。

### 开局承诺

在 `campaign.pledges` 中登记至多 64 条已签署的固定单向交付。示例的第二笔写法如下。

```json
{
  "id": "world.compact:return",
  "supplier": "tide:south",
  "recipient": "tide:north",
  "from": "earth:r_bel",
  "to": "earth:r_fra",
  "quantity": 20,
  "reserve": 40,
  "due_day": 12,
  "public": true,
  "requires": "world.compact:grain"
}
```

- 供需双方不同，开局各自控制端点。数量须为正且不超过有向线路容量。同一线路和到期日只能有一笔承诺。单资源简化剧本使用这套接口，不能同时启用完整经济货运合同或 `campaign.corridor`。
- 发运日等于到期日减运输天数，最早第 1 天。日末完成产出和政治结算后，先收货再按声明顺序发货，最后采样目标。每笔只发一次，超过本地保留量的部分最多发到约定数量。库存不足允许部分发运。签收不足在到期时判违约。
- 可选的 `requires` 指向更早到期的前约，前约到期日必须早于本笔发运日。前约未足额签收时后约取消，不再扣货。供应方失去起点控制时不发运。到期时目的地易手，若供应方仍控制原仓则退回，否则货物损失。
- `public: false` 只向双方战局视图提供承诺；包源码仍可读。不得通过共同目标、第三国目标或公开后约暴露私约。状态包括等待前约、待发运、在途、履约、违约、取消。零发运在到期前显示未发出。
- 当前接口没有新增自由起草、议价或改约操作。43.17 若将共建、再谈判与承诺合入同一战役，需先协调两条物流路径的容量和库存归属，避免重复扣账。

## 验收证据

[工作区 402 项](../output/round43.16/regression.log)、[全目标 Clippy](../output/round43.16/check.log)和格式检查通过。专项覆盖[配置拒绝和离线导出](../crates/content/tests/compiled.rs)、[串并行与在途恢复](../crates/sim/tests/campaign.rs)、[私约过滤及房间恢复](../crates/session/tests/campaign.rs)和重新计算校验和后的非法账本拒绝。

[图形和离线复验](../output/round43.16/run.log)使用独立目录。作者导出后，从离线包建立四局，源包重读。默认路线的客户端、命令行直跑和第 5 天在途读档续跑终局 SHA-256 均为 `5ECB952C414F6B90BEEF0EE53DB2DA8D4B2FB96F6EEC57D2ED422F163ED4718F`。移出测试目录中的新包后，旧剧本仍使用格式 17。

[新存档规则](../crates/sim/src/hourly/save.rs)只对启用组合、承诺或地区策略的剧本使用 campaign-18。旧包保留既有格式和清单。已用新版读取第 43.12 轮[待结算检查点](../output/round43.16/compat/pending.log)并[重放旧房间](../output/round43.16/compat/replay.log)。[共同走廊](../output/round43.16/goals.log)与[北堤双客户端](../output/round43.16/remote-map.log)通过。新包的私约隔离及在途恢复使用房间层测试，未在两台电脑上联机测试。

```powershell
cargo build --workspace --locked
./target/debug/game-cli.exe author check packs packs/world.compact
./scripts/verify-pledges.ps1
./scripts/verify-goals.ps1
./scripts/verify-remote-map.ps1
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
```
