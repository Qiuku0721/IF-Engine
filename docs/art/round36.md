# 第 36 轮 · 通用美术整体验收

2026-12-20 · IF Engine · [生产计划](production.md) · [锁定清单](core.csv) · [批次](batches.csv) · [逐项登记与许可](register.csv)

**内部技术验收通过，冻结第 28～35 轮成品组合。** 59 批 624 个唯一键，含自制 552、加工 64、直用 8。第 27 轮 15 条试装记录保留，不计入成品。现有登记为 Codex 本机复验，人工美术签收尚待项目方确认。项目对外许可仍待定。

[打开本机复核页](../../output/round36/final/index.html)切换画面、语言和分辨率，点击查看原始像素。[冻结报告](round36/report.json)记录各组入口、依赖目录、字节数、每幅画面用键和 156 个 PNG 摘要。

![26 个画面，中英文交替](round36/overview.png)

## 覆盖与边界

每个画面输出简体中文与英国英语，分别检查 1280×720、1920×1080、2560×1440。每个文字框检查字形、行宽和最大行数。人工查看时可对照 [A 军情室](A-command-room.png)，重点检查亮暗背景、细线、图标辨识及长选项。

| 接入轮次 | 画面数 | 复核内容与样张 |
| --- | ---: | --- |
| 37 | 5 | [主菜单](../../output/round36/final/proofs/37-menu-zh-CN-720.png)、配置与剧本、按极光国家键生成旗帜并选国开局、读写档、缺包与版本冲突 |
| 38 | 9 | [群岛](../../output/round36/final/proofs/38-isles-mid-en-GB-720.png)、北海、普通剧本各 68%、100%、178% 三景。检查库存极值、时间、检索、图层、选区、军标与小地图 |
| 39 | 3 | 政治、人口与负预算，建筑队列与生产，[研究树与实验室加成](../../output/round36/final/proofs/39-research-zh-CN-720.png) |
| 40 | 4 | 陆海空编制、装备与军令，[战斗、补给中断、改道与战果](../../output/round36/final/proofs/40-battle-en-GB-720.png) |
| 41 | 2 | 内阁剪影、职务、外交与 AI 授权接管，[雾港供水](../../output/round36/final/proofs/41-water-en-GB-720.png)直接读取剧本两项原文与英语词表 |
| 42 | 3 | 大厅、房间席位与准备，[断线、内容差异、重连及恢复](../../output/round36/final/proofs/42-recover-zh-CN-720.png) |

以上为静态布局。日期与地名按剧本展示，普通剧本没有地理底图，复用大陆示意布局。岸线、兵力、预算、房间状态和部分译名供排版测试。客户端真实交互在第 37～42 轮实现。现有程序截图见[北海](../../output/round36/map/channel/client.png)及[群岛](../../output/round36/map/isles/client.png)。

## 加载与复验

[清单检查](../../scripts/art/check-release.mjs)对照 1,078 个不同文件的摘要、母版及许可证据路径、逐件登记、包内文件引用和 370 张组件状态图。正式组合不加载试装包或历史包。核心 0.28.0、组件 0.29.0、操作 0.30.0、系统 0.31.0、经济 0.32.0、发展 0.33.0、军标 0.34.0 常驻。

分别用 packs/base、packs/sample.northsea/channel.toml、packs/ember.isles 实测。每套含九组单背景、四组工厂背景配单类装备、三组地图配常驻事件和一个主题，共 48 组。逐组比对裸剧本逻辑锁、中英图片与图标尺寸。[制图程序](../../scripts/art/proof-release.mjs)只允许引用本组实际返回的键。读取峰值 21,814,775 字节，解码峰值 65,428,992 字节，余 1,679,872 字节。切换时须先释放旧场景，不可叠加载入。

[地图专项](../../output/round36/map.log)和[历轮专项](../../output/round36/base.log)另验重建、超限拒绝、源包与编译目录、四端、图形开局、存档分支及双席 TCP 恢复。历轮专项完成 314 张合成稿的文字边界和字形检查，包含旧试装组合，与上述 48 组分开统计。第 35 轮 54 张稿及接缝报告重建一致。[工作区测试](../../output/round36/tests.log)通过 349 项。未修改 Rust 加载器和模拟规则，本轮未重跑发布长局。图形日志仍有 Vulkan 验证层及注册表警告。

在 Windows x64、PowerShell 7、Node 26.4.0 环境从根目录执行。复验使用新目录，末步比对冻结报告及逐图摘要。若只需重建本机画册，可在准备依赖并构建 release 版 game-cli 后依次运行 check-release、proof-release 和 review-release 三个 mjs，均传入同一空输出目录。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art-release.ps1
~~~

[源码及母版 ZIP](../../output/round36/IF-Engine-round36.zip) · [文件索引](../../output/round36/round36.sha256) · [归档摘要](../../output/round36/archives.sha256)。向新目录解压。运行输出含本地席位凭据，未打入源码包。
