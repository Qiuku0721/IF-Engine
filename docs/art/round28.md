# 第 28 轮 · IF Engine 品牌与背景

2026-12-19 · [现行路线](../../PLAN.md#现行开发路线) · [唯一基准 A](A-command-room.png) · [制作记录](../../art/round28/NOTICE.md) · [复验脚本](../../scripts/verify-art.ps1)

**A01、A02 共 6 批 12 项完成本机验收，通用美术累计 12/624 项。** [批次](batches.csv)与[登记](register.csv)按已验收键统计，保留第 27 轮样件记录。第 29 轮接续 A03 的 108 项 UI 组件。项目对外许可、人工签收及第 36 轮整体封版仍待完成。

![IF Engine 品牌、主视觉和场景总览](round28/brand.png)

## 交付与命名

| 批次 | 成品 | 规格与展示 |
| --- | --- | --- |
| A01-1 | [金属罗盘徽记](../../art/round28/packs/art.core/crest.png) | 256×256 透明图标，与上轮绘制母版逐字节一致 |
| A01-2 | [中文标准字](../../art/round28/packs/art.core/wordmark_zh.png)与[英文标准字](../../art/round28/packs/art.core/wordmark_en.png) | 960×300 透明图。中文下方加“战略模拟引擎”说明，英文用罗盘星和分隔线收尾 |
| A01-3 | [海峡船队主视觉](round28/key_visual-en-GB-1280x720.png) | 左侧徽记、字标独立叠加，右侧保留舰船、白崖、望远镜与铁路 |
| A02-1 | [军情室主菜单](round28/menu_scene-zh-CN-1280x720.png) | 沿用第 27 轮军情室母版，重新等比导出，按钮与文字分层 |
| A02-2 | [剧本沙盘](round28/scenario_scene-en-GB-1280x720.png)、[选国海图](round28/country_scene-isles-zh-CN-1280x720.png)、[大厅长桌](round28/lobby_scene-channel-en-GB-1280x720.png) | 左侧留出 390×656 排版区，选国和大厅均实测双剧本席位 |
| A02-3 | 车站晨雾、[港口吊装](round28/loading_port-zh-CN-1280x720.png)、工厂夜班、电台值守 | 下方留出 1040×118 排版区，分别试装 0%、37%、82%、100% |

正式引擎名为 **IF Engine**。图形客户端、事件工坊、模组管理器已更新窗口标题。未另定游戏或剧本名称，保留工作目录、命令、旧归档及内容键。上表画面为**离线合成稿**。本轮验证了实际外观加载与原有的客户端只读面板，尚未接入可点击的主菜单或联机大厅。

大图成品均为 1920×1080 的静态 PNG。九张母版实际均为 1672×941，按比例放大并居中裁切。[上轮母版](../../art/round27/masters/menu_scene.png)和[八份新增原稿](../../art/round28/masters/)留存，清晰度以原稿为限。2560×1440 为排版检查尺寸。徽记、字标、遮光层、文本、进度和测试旗面独立合成。原始栅格未拆分物体图层。

## 排版与可重建性

- [布局与语言映射](../../art/round28/layout.json)以 1280×720 为基准。safe 为左、上、宽、高，focus 为图片归一化锚点。按覆盖画幅所需的最小倍率等比缩放，锚点保持在画布同一相对位置。左栏固定左距，进度条随画布居中。
- [125 张合成稿](../../output/round28/review/proofs/)含 11 种场景布局 × 中英两种语言 × 五种画幅共 110 张，另有 1 张品牌总览、12 张双剧本议案、首件对照与地表平铺。五种画幅含 1280×720、1920×1080、2560×1440、1152×720、1680×720。[机器记录](round28/report.json)保留文件摘要、文本范围、字号、库存与容量。检查文本边界、字符覆盖和锚点位置，并抽看多比例构图及放大细节。缺字测试只在首件对照中故意触发 U+10FFFF。
- 同屏双席测试发现两面北海试装旗配色和条纹相同。调整国家键到测试色及条纹位置的映射，新增同屏重复色检查。[排版重验](../../output/round28/proofs.log)保留结果。测试旗面不代替第 45 轮历史旗帜。
- [原件与成品摘要](../../art/round28/files.sha256)及[源码归档](../../output/round28/IF-Engine-round28.zip)用于恢复。[导出程序](../../scripts/art/brand.mjs)从留存母版重建全部运行包，复验逐文件比对。图形依赖沿用第 27 轮锁定版本，未新增第三方素材。自动制图与复验没有可换算的人日样本，不据此推算工期。

## 场景分组与容量

[运行包](../../art/round28/packs/)沿用格式 3、API 1，版本 0.28.0。公共 art.core 含徽记与两版字标。九个场景包均声明对同版 art.core 的依赖，资源键沿用[逐件清单](core.csv)。每次加载公共包和一个场景包，切换时重选组合。当前验证为独立启动和离线导出，客户端运行中动态换景留到接入阶段。不要叠加 0.27.0 与 0.28.0 两个同名公共包。

[容量验证](../../scripts/art/check-brand.mjs)基于实际加载器的清单和解码尺寸。每组另带去除旧徽记与旧菜单的 18 张试装 PNG，以及对应剧本的外观文件。这些临时包只在输出目录生成。每组 4 包、34 份读取文件、22 张 PNG，解码均为 **14,272,768 字节**。同组中英文复用字标资源。下表为完整读取字节数。

| 场景包目录 | 北海 | 余烬群岛 |
| --- | ---: | ---: |
| key_visual | 4,540,280 | 4,540,260 |
| menu_scene | 4,684,232 | 4,684,212 |
| scenario_scene | 4,736,898 | 4,736,878 |
| country_scene | 4,955,472 | 4,955,452 |
| lobby_scene | 4,519,024 | 4,519,004 |
| loading_station | 5,274,191 | 5,274,171 |
| loading_port | 4,867,369 | 4,867,349 |
| loading_factory | 4,844,627 | 4,844,607 |
| loading_radio | 4,766,937 | 4,766,917 |

18 组均在单包 512 文件、累计 32 MiB 读取与 64 MiB 解码限额内。八张背景加公共资源与试装件理论解码 72,333,568 字节，反例实测触发 `decoded image limit exceeded`。没有提高资源上限。本表不含进程总内存或显存测量。

[专项日志](../../output/round28/review.log)覆盖源包及离线目录、双语词表和资源、无外观开局与逻辑锁对照。北海用车站、群岛用港口分别核对 CLI、客户端、服务器和 game-peer，实际启动两个图形探针。四条路线跨外观恢复至第 48 小时，与工坊预览逐字节一致。两组本机双席 TCP 重启后与单机档一致。另保留[上轮试装复验](../../output/round28/classic.log)、[完整回归](../../output/round28/workspace.log)、[旧包旧档](../../output/round28/compat.log)、[西港 90 日](../../output/round28/replay.log)与[发布长局](../../output/round28/soak.log)。本机 Vulkan 验证层与注册表警告仍在，未影响探针通过。

## 从仓库根复验

Windows x64、PowerShell 7、项目 Rust 工具链与 Node.js 26.4.0。首次安装制图依赖需要访问 npm。每次复验生成新目录，包含本机房间凭据，勿直接公开。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1
.\scripts\verify-art.ps1 -Brand
~~~

单独验证仅有公共包和一个场景的群岛组合时运行下列命令。输出可见一张背景、两个字标和一个徽记。

~~~powershell
.\target\debug\game-cli.exe ui-info zh-CN packs/ember.isles art/round28/packs/art.core art/round28/packs/menu_scene
~~~

重建到新目录使用 `node scripts/art/brand.mjs output/my-new-export`。重复合成使用 `node scripts/art/review.mjs output/round28/review --brand`，须指定已通过本轮双剧本探针的输出目录。
