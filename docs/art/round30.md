# 第 30 轮 · 基础操作图标

2026-12-19 · [生产计划](production.md) · [逐件登记](register.csv) · [图标映射](../../art/round30/layout.json) · [来源与许可](../../art/round30/NOTICE.md)

**本轮 4 批 96 项，通用美术累计 216/624 项，剩余 408 项。** 第 31 轮接续 88 个系统操作图标，检查与本轮相近的含义，以及禁用状态下的辨认度。

![北海议案、时间控制和图层栏，中文 720p 离线合成](round30/channel-zh-CN-720.png)

[40 像素全部图标，深浅底对照](round30/actions-zh-CN-720.png) · [英文对照](round30/actions-en-GB-720.png) · [群岛英文地图](round30/isles-en-GB-720.png) · [配置与存读档](round30/profiles-channel-zh-CN-720.png) · [群岛命令回执](round30/receipts-isles-en-GB-720.png)

这些画面是离线合成稿。实际客户端探针验证资源加载和原有只读侧栏，见[北海](../../output/round30/final/channel/client.png)和[余烬群岛](../../output/round30/final/isles/client.png)。本轮没有接入可点击的时间、配置、存读档和回执操作。交互安排在第 37～42 轮。

## 交付清单

| 批次 | 项数 | 40 像素下的区分方式 |
| --- | ---: | --- |
| A04-1 时间与视图 | 20 | 继续用大三角，三档速度用带底线的一至三个箭头。时钟与太阳区分推进一小时和一天，地形、旗帜、交叉剑和铁轨区分地图模式 |
| A04-2 配置与存档 | 24 | 配置用滑轨，模组用立方体。读写用托盘上的相反箭头，版本不符用双列和斜杠，缺失用问号 |
| A04-4 警报与回执 | 20 | 暗红珐琅配合三角、断轨和裂盾。受理与驳回分别用盾中勾和叉，办结用清单，收悉用信封 |
| A04-7 基础操作 | 32 | 重绘 Lucide 0.468.0 轮廓的线宽与浮雕，查找、放大、缩小保持同一镜圈和手柄。放大沿用第 27 轮成品，只计一次 |

[分层母版](../../scripts/art/action-layers.mjs)包含 64 个原创图标和 31 份新轮廓的加工路径。放大母版见[原试装程序](../../scripts/art/metal.mjs)。[映射表](../../art/round30/layout.json)按短键列出用途、中英标签和外部轮廓来源。加上 `art.core:` 前缀即可查[运行清单](../../art/round30/art.actions/resources.json)。标签供调用和审图，未画入图标。焦点、悬停、按下、选中、禁用复用第 29 轮按钮层，禁用时另降图标不透明度。

[正式包](../../art/round30/art.actions/)含 96 张透明 80×80 静态 PNG、两份清单、两份版权许可原文。[40 和 60 像素导出](../../output/round30/final/action-scales/)独立保存。附[逐文件摘要](../../art/round30/files.sha256)。单独分发编译目录时需另带 [Lucide ISC](../../art/round30/art.actions/Lucide-LICENSE.txt) 与 [Feather MIT](../../art/round30/art.actions/Feather-LICENSE.txt)。项目整体对外许可、人工签收与第 36 轮整包封版仍待完成。本轮没有记录人工生产人日。

## 检查与修正

- [导出](../../scripts/art/export-actions.mjs)和[逐项检查](../../scripts/art/check-actions.mjs)对照锁定键、批次、成品和来源摘要、三档尺寸、可见笔画、透明边缘与重复图。以 40 像素下的亮度掩膜两两比较，4,560 对中最接近的放大与缩小相差 31 个像素。该检查能标出近似轮廓，实际语义仍需看小样和使用场景。
- 初稿叠加 SVG 子路径时连出了多余斜线。改为每个元素独立描边，为加号、方向箭头、信息和搜索补了像素回归。定位十字线缩短以保留阴影边距，深蓝与暗红珐琅加强黄铜包边。物资短缺改用单斜撑货箱，与收悉信封区分。
- [182 张离线合成稿](../../output/round30/final/proofs/)包含 6 张双底色长图、12 张双剧本地图议案、12 张配置与存档、12 张回执、12 张库存、110 张品牌与场景、15 张组件对照及品牌总览、首件和地表平铺。新场景覆盖中英文、1280×720、1920×1080、2560×1440。回执以工坊第一分支对照初始与第 48 小时库存，下方图例仅演示状态。配置页的启停及焦点为排版示例。见[合成程序](../../scripts/art/proof-actions.mjs)与[机器记录](round30/report.json)。只有故意输入的 U+10FFFF 触发回退。

## 容量与回归

[18 组实测](../../output/round30/final/capacity.json)覆盖北海、余烬群岛各 9 种场景。每组启用 art.core 0.28.0、一张场景、art.ui 0.29.0、art.actions 0.30.0、其余 8 张试装图及对应剧本译文。临时包移除旧放大图，正式包与试装包没有重复键。6 个外观包合计读取 494 份文件，其中 101 张图标、377 张图片。单包最多 372 份文件，图标包读取 98 份。读取峰值 18,930,353 字节，解码 54,925,824 字节，距解码上限还剩 12,183,040 字节。八背景反例按预期触发 `decoded image limit exceeded`。这些数字只反映资源加载预算，未测显存或进程总内存。

[专项日志](../../output/round30/final.log)核对无外观逻辑锁、双语源包与编译目录、两套四端摘要、两个图形探针、四条跨外观续局和两组本机双席 TCP 重启。两剧本各分支恢复至第 48 小时，与工坊结果逐字节相同。[第 27 轮](../../output/round30/round27.log)、[第 28 轮](../../output/round30/round28.log)、[第 29 轮](../../output/round30/round29.log)复跑的合成报告均与原件一致。

[完整工作区](../../output/round30/workspace.log)通过格式、严格 Clippy、349 项测试、构建、16 类存档、3 个第 17 轮旧档及 23 个常规图形探针。Vulkan 验证层与注册表警告仍在，探针正常退出。[15 个旧编译目录和 3 份留存档](../../output/round30/compat.log)、[西港双路线 90 日](../../output/round30/replay.log)、[发布长局](../../output/round30/soak.log)通过。短回归与发布长局合计匹配 40 份固定结果。

## 从项目根复验

Windows x64、PowerShell 7、项目固定 Rust 工具链、Node.js 26.4.0。首次安装制图依赖需要访问 npm。以下命令会在 output 新建目录，包含本机席位凭据，请勿公开。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1 -Actions
~~~

只检查正式组合或单独导出到新目录时可分别运行以下命令。

~~~powershell
.\target\debug\game-cli.exe ui-info zh-CN packs/ember.isles art/round28/packs/art.core art/round28/packs/menu_scene art/round29/art.ui art/round30/art.actions
node scripts/art/export-actions.mjs output/action-export output/action-scales
~~~

重做合成使用 `node scripts/art/review.mjs output/round30/final --actions`，路径须指向通过双剧本探针的本机目录。恢复时将[源码 ZIP](../../output/round30/IF-Engine-round30.zip)解压到新目录，核对[逐文件清单](../../output/round30/round30.sha256)和[归档摘要](../../output/round30/archives.sha256)。
