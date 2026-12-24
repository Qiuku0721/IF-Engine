# 第 31 轮 · 系统操作图标

2026-12-19 · [生产计划](production.md) · [逐件登记](register.csv) · [中英映射](../../art/round31/layout.json) · [制作记录](../../art/round31/NOTICE.md)

**A04-3、A04-5、A04-6 共 88 项，全部自制。** 与第 30 轮 96 个图标组成完整的 184 项通用功能图标。通用美术累计 304/624 项，剩余 320 项。第 32 轮制作 64 项资源与 52 项建筑。

![七系统与命令，北海中文 720p 离线合成](round31/commands-channel-zh-CN-720.png)

[全部 88 项](round31/systems-zh-CN-720.png) · [英文小样](round31/systems-en-GB-720.png) · [近义操作与禁用态](round31/compare-zh-CN-720.png) · [群岛房间](round31/seats-isles-en-GB-720.png) · [辅助设置](round31/preferences-zh-CN-720.png)

以上为离线合成。实际客户端探针验证原有只读面板和资源加载，见[北海](../../output/round31/final/channel/client.png)和[群岛](../../output/round31/final/isles/client.png)。第 37～42 轮再接入可操作的客户端界面。

## 交付与辨认

| 批次 | 数量 | 40 像素下的区分方式 |
| --- | ---: | --- |
| A04-3 七系统 | 56 | 每系统一个入口与七项命令。政治用穹顶议会，与首府三角门廊、政治图层旗帜区分。军事用钢盔，后勤用货车，保留交叉剑和铁轨给地图图层 |
| A04-5 联机与席位 | 20 | 加入和离开用相反方向的穿门箭头，认领用座椅与勾，权限用证件与钥匙。委托与接管分别用机械面板和手掌 |
| A04-6 设置与辅助操作 | 12 | 齿轮与配置滑轨、屏内斜箭头与窗口四角分别区分。音量与静音靠声波与叉号辨认。色觉辅助同时使用几何形状和条纹 |

[原创母版](../../scripts/art/system-layers.mjs)与[导出程序](../../scripts/art/export-systems.mjs)生成[运行包](../../art/round31/art.systems/)，只依赖 art.core 0.28.0。运行图为 88 张 80×80 透明 PNG，另存[40 与 60 像素版本](../../output/round31/final/system-scales/)。[逐文件摘要](../../art/round31/files.sha256)覆盖资源、映射、制作记录及制图脚本。根据映射短键加 `art.core:` 查找运行图标，标签和状态独立呈现。第 29 轮按钮层提供六态，禁用时图标不透明度取 46%。本轮未新增外部素材，组合分发仍须保留[第 30 轮基础图标许可](../../art/round30/NOTICE.md)。项目对外许可、人工签收与第 36 轮整包封版待完成，未估算人工人日。

## 检查与修正

- [逐项检查](../../scripts/art/check-systems.mjs)核对清单、登记、重建摘要、透明边缘及三档重复图。40 像素下对本轮内部 3,828 对和跨轮 8,448 对分别比较常态亮度掩膜与禁用按钮上的亮度变化。最接近的音量和静音分别相差 101、104 个像素。跨轮最接近的取消准备和信息均相差 165 个像素。轮廓差异只能排查近似图，语义另看中英各 18 组对照，见[英文对照](round31/compare-en-GB-720.png)。
- 复查后收窄预算钱币，消除 40 和 60 像素阴影触边。调整命令按钮的图文间距，解决 Maintenance、Counteroffer 溢出和中文末字单独换行。见[群岛英文指挥页](round31/commands-isles-en-GB-720.png)。
- [合成程序](../../scripts/art/proof-systems.mjs)新增 42 张图，含 6 张总览、6 张近义对照、6 张设置、12 张指挥页和 12 张联机房间。长图按 40、60、80 像素对照，场景覆盖中英及 1280×720、1920×1080、2560×1440。议案与库存来自工坊预览，席位取两套房间配置。按钮可用性、断线状态和偏好值仅作排版示例。[机器记录](round31/report.json)共 224 张，原 182 张摘要不变，仅故意输入的 U+10FFFF 触发回退。

## 容量与回归

[18 组实测](../../output/round31/final/capacity.json)以北海、余烬群岛各配 9 种单场景。每组同时启用 art.core、一张场景、art.ui、art.actions、art.systems、其余 8 张试装图和对应剧本译文。7 个外观包读取 584 份文件，含 189 张图标与 377 张图片。单包最多 372 份文件，系统包 90 份。读取峰值 19,335,190 字节，解码 57,178,624 字节，距 64 MiB 上限余 9,930,240 字节。八背景组合按预期触发 `decoded image limit exceeded`。这些数据仅覆盖资源加载预算。第 32 轮转正粮箱和磨坊时，从临时包扣除原样件。

[专项日志](../../output/round31/final.log)核对无外观逻辑锁、源包和编译目录的双语结果、两组四端摘要、两个图形探针、四条跨外观续局与两组本机双席 TCP 重启。两套剧本均与工坊第 48 小时结果逐字节相符。第 [27](../../output/round31/round27.log)、[28](../../output/round31/round28.log)、[29](../../output/round31/round29.log)、[30](../../output/round31/round30.log) 轮复跑报告均与原件一致。

[工作区验证](../../output/round31/workspace.log)通过格式、严格 Clippy、349 项测试、构建、16 类存档、3 个第 17 轮旧档及 23 个常规图形探针。Vulkan 验证层缺失和注册表清单警告仍在，探针正常退出。[15 个旧编译目录与 3 份留存档](../../output/round31/compat.log)、[西港双路线 90 日](../../output/round31/replay.log)、[发布长局](../../output/round31/soak.log)通过，短回归与长局合计匹配 40 份固定结果。

## 从项目根复验

Windows x64、PowerShell 7、项目固定 Rust 工具链、Node.js 26.4.0。首次安装制图依赖需访问 npm。复验输出含本机席位凭据，请勿公开。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1 -Systems
~~~

只加载正式组合或单独导出到新目录可分别执行以下命令。

~~~powershell
.\target\debug\game-cli.exe ui-info zh-CN packs/ember.isles art/round28/packs/art.core art/round28/packs/menu_scene art/round29/art.ui art/round30/art.actions art/round31/art.systems
node scripts/art/export-systems.mjs output/system-export output/system-scales
~~~

单独重做合成使用 `node scripts/art/review.mjs output/round31/final --systems`，路径须指向已完成专项验证的本机目录。恢复时把[源码 ZIP](../../output/round31/IF-Engine-round31.zip)解压到新目录，核对[逐文件摘要](../../output/round31/round31.sha256)和[归档摘要](../../output/round31/archives.sha256)。
