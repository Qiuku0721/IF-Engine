# 第 35 轮 · 地图与通用事件

2026-12-20 · [生产计划](production.md) · [登记表](register.csv) · [来源与许可](../../art/round35/NOTICE.md) · [映射](../../art/round35/layout.json) · [文件摘要](../../art/round35/files.sha256)

**本轮 11 批 52 项，累计 59 批 624/624 项。** 逐件核对正式资源键、自制 552 项、加工 64 项、直用 8 项与文件摘要。保留第 27 轮 15 条试装记录。第 36 轮仍需整体验收、人工签收和封版。

![北海中景与粮站议案](round35/channel-mid-zh-CN-720.png)

## 双剧本试装

| 场景 | 远景 68% | 中景 100% | 近景 178% |
| --- | --- | --- | --- |
| 北海 | [中文](round35/channel-far-zh-CN-720.png) / [英文](round35/channel-far-en-GB-720.png) | [中文](round35/channel-mid-zh-CN-720.png) / [英文](round35/channel-mid-en-GB-720.png) | [中文](round35/channel-near-zh-CN-720.png) / [英文](round35/channel-near-en-GB-720.png) |
| 群岛 | [中文](round35/isles-far-zh-CN-720.png) / [英文](round35/isles-far-en-GB-720.png) | [中文](round35/isles-mid-zh-CN-720.png) / [英文](round35/isles-mid-en-GB-720.png) | [中文](round35/isles-near-zh-CN-720.png) / [英文](round35/isles-near-en-GB-720.png) |

[54 张离线合成稿](../../output/round35/final/proofs/)含 36 张场景和 18 张资源表，每种均检查 1280×720、1920×1080、2560×1440 和中英文。议案名与两条选项取自剧本预览及运行词表。海岸、枢纽和线路为示意布局，未改写地图坐标。现有客户端实际截图见[北海](../../output/round35/final/channel/client.png)、[群岛](../../output/round35/final/isles/client.png)。地图交互与事件界面分别留到第 38、41 轮。

## 资源与依赖

- A10-1～4 用 8 份 [Poly Haven CC0 底材](../../art/round35/masters/sources.json)和原创俯视图集制作 28 张地表与聚落图。保留 1K 原件，运行图 256×256。11 张平铺图横纵跨缝平均色差均低于内部相邻像素均值的两倍，见[报告](round35/report.json)。[地表中文](round35/A10a-zh-CN-720.png) / [英文](round35/A10a-en-GB-720.png)
- A10-5～7 包含 7 条 256×64 线段和 5 张 256×256 选区及气象蒙版。地表和叠层共 40 项，装入 art.terrain。[地貌、聚落与线路中文](round35/A10b-zh-CN-720.png) / [英文](round35/A10b-en-GB-720.png)
- A13-1、3、4、5 为 12 张 576×240 事件图。[中文](round35/A13-zh-CN-720.png) / [英文](round35/A13-en-GB-720.png)。粮站和供水常驻 art.events，政治外交 4 张、工业民生 4 张、战报结局 2 张分别放入 art.civic、art.industry、art.reports。
- 新包版本 0.35.0，资源键沿用 art.core。art.agenda 提供通用词表与粮运面板，依赖 art.events 和 art.economy。art.channel 与 art.isles 绑定各自剧本、art.agenda 和 art.development。新组合移除 art.trial，保留历史复验入口。

## 容量与回归

地图启用第 28～34 轮核心、组件、操作、系统、经济、发展和军标，另加载本轮地图、常驻事件、议案、对应剧本词表与一个主题包。菜单背景和装备图册另组加载。最初 512 像素底纹配全事件超过 64 MiB，调整后[六组实测](../../output/round35/final/capacity.json)均通过。每组 12 个外观包，峰值读取 21,814,775 字节，解码 65,428,992 字节，余 1,679,872 字节。两个剧本同时启用全部主题的反例均被拒绝。后续客户端需按主题选择或切换资源组。

[专项](../../output/round35/final.log)核对源包与编译目录、双语、逻辑锁、四端、图形开局、四条分支存档和双席 TCP 恢复。四端和图形探针使用政治外交组。[工作区](../../output/round35/workspace.log)通过格式、严格 Clippy、349 项测试、构建和图形探针。仍有 Vulkan 验证层与注册表警告。[旧目录与旧档](../../output/round35/compat.log)、[西港两路线 90 日](../../output/round35/replay.log)、[发布长局](../../output/round35/soak.log)通过，短回归与长局合计 40 份固定基线匹配。

在 Windows x64、PowerShell 7 下从工作区根目录单独复验本轮。另用 -Military 回看第 34 轮及此前的场景组合。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1 -Terrain
~~~

[源码归档](../../output/round35/IF-Engine-round35.zip) · [文件索引](../../output/round35/round35.sha256) · [归档摘要](../../output/round35/archives.sha256)。本地验证目录含席位凭据，已排除在源码包外。项目对外许可待定。
