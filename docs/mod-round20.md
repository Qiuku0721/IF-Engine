# 第二十轮 · 统一模组加载与内容编译

## 设计与迁移

原始清单与文件锁决定可否续局。旧地图逻辑没有这些信息，直接把所有输入序列化为旧 `logic.json` 会丢锁。给 `Validated` 增加序列化字段又会改变历史摘要。因此采用独立的清单格式 2 与编译目录格式 2。内容 API 仍为 1，网络协议、房间格式和存档格式保持原样。

- 无 `format` 的目录清单按格式 1 读取。原始文件逐字节参与锁，旧包无需重写。格式 2 复用相同依赖、版本、冲突和补丁语义，新增地图与系统输入。旧程序无法读取新字段。
- 旧地图目录和独立地图逻辑保持空锁。续旧局继续用原编译结果或旧命令复编。具有相同逻辑摘要的新清单地图需要另开一局。普通包可以在源和新编译目录间切换，前提是包锁和逻辑均相同。
- 新编译目录独立保存逻辑、输入锁、来源、输出校验值与可选图集。没有可被旧入口误读的裸逻辑。外部样式单独记录，PNG 与源图一起锁定。校验值用于检测损坏，不提供作者身份认证。
- 验收覆盖旧格式、目录乱序、版本约束、外观替换、来源与产物破坏、不同种子、单机和房间恢复、串并行及第十八轮固定结果。

## 选择内容与编译

在项目根目录用 PowerShell 7 执行。每次编译指定一个未使用的目录。下面的例子从同一批输入编译普通剧本和军民合账地图，核对四个程序的输出，并在源与编译目录之间恢复。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
$cli = '.\target\debug\game-cli.exe'
$run = 'output/user-' + [guid]::NewGuid().ToString('N')
New-Item -ItemType Directory -Path $run | Out-Null
$regular = @('packs/base','packs/sample.harvest','packs/sample.cabinet')
$map = @('packs/sample.joint','packs/sample.diplomacy','packs/sample.joint/population.toml')
& $cli compile "$run/regular" @regular
& $cli compile "$run/map" @map
& $cli check "$run/map"
& $cli lock "$run/inputs.lock.json" @map
& $cli verify-lock "$run/inputs.lock.json" "$run/map"
foreach ($program in 'game-cli','game-client','game-server','game-peer') {
    & ".\target\debug\$program.exe" content-info "$run/map"
}
& $cli hourly 1 "$run/day1.json" "$run/map"
& $cli resume "$run/day1.json" 1 "$run/day2.json" @map
~~~

图形程序使用 `--content=路径`，每个输入重复一次。普通剧本进入地区桌面，地图进入图集。新入口不自动添加 base、丰收或磨坊修复命令。普通剧本从第 0 席、第 0 小时启动。地图有战区时选首方，否则保留第 0 席。旧的 `--pack=`、`--map` 等演示入口继续有效。新入口的存档文件名含内容和锁摘要前缀，读取时检查完整值。

~~~powershell
.\target\debug\game-client.exe "--content=$run/regular"
.\target\debug\game-client.exe --content=packs/sample.northsea/late.toml --content=packs/sample.northsea/contrast.toml
.\target\debug\game-client.exe "--content=$run/map"
~~~

服务器 `new/resume/export` 及 game-peer 的内容参数均接受一组源包或单个编译目录。使用[房间操作示例](server-round17.md)时把最后的逻辑文件路径换成 `"$run/map"`。玩家命令、AI 授权、房间设置、邀请和检查点仍按各自入口提供。`army-run`、`tech-run`、`joint-run`、`diplomacy-run`、`ai-run`、`map-run` 的单个内容参数可直接传编译目录。无窗口核对使用 `content-info`，不会开房或弹出窗口。

## 清单格式 2

[解析与排序](../crates/content/src/packs.rs)接收目录下的 `manifest.toml`，也接受直接指定的 `*.toml`。这样不同开局可以引用同目录的地图和系统文件。只读显式选择的包及声明的文件。相对路径限定在清单目录内。依赖采用 `包名@版本约束`。同 ID 不同版本择一，优先高版本，已有锁时先限定版本。重复 ID 和版本、缺依赖、循环、冲突、多根或未知字段均拒绝。

~~~toml
format = 2
id = "sample.joint"
version = "1.0.0"
api_version = 1
joint = "joint.json"

[map]
source = "map.json"
date = "1939-09-01"
seed = 42
~~~

`scenario` 和 `[map]` 在整个组合中只能有一个根。地图日期须属于源图 `dates`。PNG 由源图 `geometry.file` 指定同目录文件，按原始字节入锁并用同一份字节解码。向量几何已包含在源图内。格式 1 的 `definitions/rules/patches/extensions` 继续可用。下面的路径均相对于 `packs/`，同一行的输入一起传给程序。

| 开局 | 输入 |
| --- | --- |
| 普通剧本 | `base`、`sample.harvest`、`sample.cabinet` |
| 北海早期或晚期 | [sample.northsea](../packs/sample.northsea/manifest.toml) 或 [sample.northsea/late.toml](../packs/sample.northsea/late.toml)，两者同 ID 和版本，二选一 |
| 外观替换 | 任一北海开局加 [contrast.toml](../packs/sample.northsea/contrast.toml) |
| 陆军 | 北海早期加 [army.toml](../packs/sample.northsea/army.toml) |
| 陆战与科技 | 北海早期加 [battle.toml](../packs/sample.northsea/battle.toml)，需要科技再加 [technology.toml](../packs/sample.northsea/technology.toml) |
| 联合、外交与合账 | [sample.joint](../packs/sample.joint/manifest.toml)，可再加 [sample.diplomacy](../packs/sample.diplomacy/manifest.toml) 及 [sample.joint/population.toml](../packs/sample.joint/population.toml) |

[装配代码](../crates/content/src/packs/layers.rs)先按依赖收集各输入，再按下列顺序装配。冲突报错包含相应文件或提供包。

1. 装入地图、日期、种子和外部样式，生成几何与地区。`style` 独占一份外观清单，按依赖顺序覆盖既有颜色和标签。逻辑包不能依赖外观包。直接编辑源图内嵌样式仍会改变源文件锁。
2. `army`、`battle`、`joint` 各自包含完整名册，不能同时选。替换源图已有单位需要在名册提供包声明 `replace_units = true`。战区日期须匹配。
3. 联合包依次引入战区、可选的 `population` 服役人口、联合规则、工程、货运、合同和工业科技。单独的 `technology` 与联合包内嵌的科技互斥。科技按地区补缺省站点，追加非零许可费用，再设置资源表、追加库存、设置资金与经济。`diplomacy` 最后安装，要求有效战区。
4. 将生成的剧本送入普通表合并与补丁流程。允许按键修改已生成合同等通用对象。拒绝用扩展重复设置已占用的经济、资金、工程、货运、人口或军队名册。已有各系统校验与最终整体验证一起执行。`check` 可查看 `sources` 的对象、补丁与系统文件来源。七系统内部对象的细粒度增补与完整写入链留给第 21 轮。

## 编译结果与排错

[统一入口](../crates/content/src/bundle.rs)依据输入类型分流。新目录的 `manifest.json` 含格式、逻辑摘要、包锁摘要和各产物的 BLAKE3。`content.json` 为二元数组，依次保存规范化开局与 Profile。Profile 的 `packs` 是有序逻辑包锁，`appearance` 是独立的外观文件锁，`sources` 是来源记录。地图另有 `atlas.json`、`report.json`。分发与恢复请复制完整目录。重新打开时核对文件、锁结构与摘要，复验开局，复算地图地理、交互与表现签名，并核对报告。

- `content-info` 的 `scenario` 是整个开局，`map.logic` 仅为地理。`lock` 摘要覆盖有序逻辑包及其逐文件原始字节哈希。只改变外部样式，`appearance` 与 `map.appearance` 可变化，逻辑包锁、开局和交互应一致。
- `verify-lock` 检验逻辑输入，外观由编译目录校验。排查差异先比日期、种子、版本和具体文件，再比开局和地图签名。锁不含绝对路径。编译目录可以离线使用，若要对照作者当前文件，需持原逻辑锁对源包运行 `verify-lock`。
- 正例为用晚期开局存档、在对比色版本恢复。反例为把同一北海地图的旧空锁存档交给新包或反向使用，两者均应拒绝。旧地图来源无法从编译逻辑还原，程序不猜测来源。

## 验收与复现

用 `.\scripts\verify-content.ps1` 可单独复跑 10 组开局与两席 TCP 验证。工作区完整脚本还会传入同轮生成的旧编译目录，对照旧地图摘要并检查空锁和新锁双向拒绝。下表摘自[本轮逐组输出](../output/verify-8cc474ea/content/)，列出 BLAKE3 前 12 位，程序实际比对完整 JSON。

| 开局 | 逻辑摘要 | 包锁摘要 |
| --- | --- | --- |
| base + 丰收 + 内阁 | `7f9a93416bb9` | `d5bb0ba1e8c7` |
| 北海 1939-09-01 | `c7edcb642e5c` | `b1e78ebf8223` |
| 北海 1940-07-01，含对比色复测 | `d0c013a35b72` | `785f6ee4634b` |
| 陆军 | `0b263c2dee9e` | `17ac8c0749b4` |
| 陆战 | `657a90e8eeeb` | `70bed2dd34c9` |
| 科技 | `caba22bb8566` | `52ef8d7c0052` |
| 联合 | `60ac413a4118` | `173989c520bc` |
| 外交 | `eeac3854f701` | `c1d92f1859b5` |
| 军民合账 | `9194da09b7d2` | `6da480d5e7fa` |

- [内容测试](../crates/content/tests/compiled.rs)覆盖原始 PNG、版本、种子、通用补丁、名册与资金冲突、来源及复算文件校验值后的异常输入。[服务器测试](../crates/server/src/lib.rs)使用同一逻辑的空锁与带锁联合包，确认拒绝用错包的房间恢复。
- [四端脚本](../scripts/verify-content.ps1)将每组编译结果与四个程序读取源、反序源、独立目录的结果比对。普通包、晚期北海换外观、合账三组跨入口续跑至第 48 小时。两席 TCP 在接单后强制重启，从源包开局改用编译目录恢复，两个对端分别使用源与产物。第 4 小时房间导出与同命令单机档相同。
- [合账对照](../crates/session/tests/integrated.rs)新增 96 小时带锁场景，串行与四线程执行相同的双席命令，同时恢复普通存档和房间检查点，逐小时比对。旧格式 12、13、14 和原有长局仍用原口径。
- [独立目录补测](../output/round20/isolated.log)将普通剧本副本的命名空间改为 `trial` 并增加一处陆区。直接从该目录打开[四地区桌面](../output/round20/isolated/output/content-desk.png)，命令行推进 24 小时。此项只验证显式入口不强制加入演示包或首令。完整架空剧本、通用面板和跨机多人仍待后续轮次验收。

[全工作区日志](../output/round20/final.log)记录格式、严格 Clippy、构建、301 项测试、原有 16 类存档对照与 3 个旧档续跑。13 个图形探针全部通过，含新增的[普通包桌面](../output/content-desk.png)和[合账地图](../output/content-map.png)。本机仍有 Vulkan 验证层缺失与注册表清单警告。

[发布构建长局](../output/round20/soak.log)通过 8 组全年对照、S/M/L、固定与增长各 1,827 日及恢复、四席 8,760 小时。沿用[第十八轮的负载口径](engine-round18.md)。短回归 26 份和长局 14 份固定结果全部匹配。

[独立源码 ZIP](../output/round20/WorkServer-round20.zip)及[逐文件 SHA-256](../output/round20/round20.sha256)保留本轮源码、样例、测试与文档。解压到新目录后按[构建说明](../CONTRIBUTING.md)复跑。ZIP 位于本机忽略目录，未包含工具缓存、构建产物、存档、网络凭据和本机日志。第 18、19 轮的 Git 快照和恢复命令见[上轮报告](mod-round19.md)。
