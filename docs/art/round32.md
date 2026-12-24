# 第 32 轮 · 经济与工业美术

2026-12-20 · [生产计划](production.md) · [逐件登记](register.csv) · [中英映射](../../art/round32/layout.json) · [来源与许可](../../art/round32/NOTICE.md)

**本轮 8 批 116 项，通用美术累计 420/624 项，剩余 204 项。** 第 33 轮为科技 40 项、国家目标 24 项。

![北海粮食两条方案的库存与产量对照](round32/economy-channel-zh-CN-720.png)

[群岛中文](round32/economy-isles-zh-CN-720.png) · [群岛英文](round32/economy-isles-en-GB-720.png) · [北海英文](round32/economy-channel-en-GB-720.png)

以上为工坊预览数据的离线合成。实际图形探针见[北海](../../output/round32/pilot/channel/client.png)和[群岛](../../output/round32/pilot/isles/client.png)。现有客户端只测试加载与原面板，交互界面按计划在第 37～42 轮接入。

## 交付

| 批次 | 项数 | 内容 | 40 像素对照 |
| --- | ---: | --- | --- |
| A05-1～4 | 64 | 民生、原料、库存运输与贸易、财政与人口，各 16 项 | [中文](round32/A05-zh-CN-720.png) · [英文](round32/A05-en-GB-720.png) |
| A06-1～4 | 52 | 民生 12、工业 16、交通 12、军事与科研 12 | [中文](round32/A06-zh-CN-720.png) · [英文](round32/A06-en-GB-720.png) |

[分层路径母版](../../scripts/art/economy-layers.mjs)沿用金属浮雕风格。[导出工具](../../scripts/art/export-economy.mjs)生成 [art.economy 0.32.0](../../art/round32/art.economy/)，只依赖 art.core 0.28.0。116 张 80×80 透明 PNG 使用 art.core 命名空间。按映射短键查中英标签，逻辑尺寸 40×40。[40 与 60 像素导出](../../output/round32/pilot/economy-scales/)独立留存。粮箱和磨坊退出本轮临时包，第 27 轮源文件、历史合成与试装登记保留。无新增外部素材，组合分发仍须保留原有许可。项目对外许可和第 36 轮整包封版待办，本机验收不计人工人日。

## 数据核对

| 剧本与选项 | 初始库存 | 即时库存 | 最近一次产量 | 第 48 小时库存 |
| --- | ---: | ---: | ---: | ---: |
| 北海调入粮食 | 84 | 96 | 4 | 92 |
| 北海磨坊夜班 | 84 | 84 | 8 | 88 |
| 群岛凝露网 | 22 | 18 | 8 | 34 |
| 群岛开水窖 | 22 | 32 | 4 | 40 |

[北海预览](../../output/round32/pilot/channel/preview/report.json)和[群岛预览](../../output/round32/pilot/isles/preview/report.json)按选项键关联图标。调入粮食是即时库存增加，磨坊夜班影响后续产量。群岛凝露网先消耗 4 份水，开启水窖立即增加 10 份。

## 验收与复验

- [逐图检查](../../scripts/art/check-economy.mjs)核对[摘要](../../art/round32/files.sha256)、登记、三档唯一性、边缘与亮度。收入和支出初稿仅相差 14 个像素，已分置左右标记，资金可用天数改用沙漏。常态与 46% 不透明度禁用态各比较 28,014 对，含本轮内部 6,670 对及跨轮 21,344 对。最近的可征人力与待业人口均相差 31 个像素。亮度差用于筛查相似图，另以深浅底及禁用按钮对照。
- [合成报告](round32/report.json)共 248 张，原 224 张摘要不变。资源、建筑、两套剧本各新增 6 张。覆盖中英与 1、1.5、2 倍显示，剧本为 1280×720、1920×1080、2560×1440。图标总览使用同宽长图。
- [容量](../../output/round32/pilot/capacity.json)与[独立重建](../../output/round32/confirm/capacity.log)一致。两剧本各配 9 个单场景，8 个外观包合计 700 份文件，303 张图标、377 张图片，含 6 张试装图。最大单包 372 份，本轮包 118 份。峰值读取 19,804,516 字节，每组解码 60,097,024 字节，距 64 MiB 余 7,011,840 字节。八背景组合触发 decoded image limit exceeded。此处只统计资源加载预算。
- [双剧本专项](../../output/round32/pilot.log)核对无外观逻辑锁、源包及编译目录双语结果、四端摘要、两次图形探针、四条跨外观续局和两组本机双席 TCP 重启。两套剧本均与工坊结果逐字节相符。
- [工作区](../../output/round32/workspace.log)通过格式、严格 Clippy、349 项测试、构建、存档与图形探针。Vulkan 验证层和注册表清单警告仍在。[旧目录与存档](../../output/round32/compat.log)、[西港双路线 90 日](../../output/round32/replay.log)、[发布长局](../../output/round32/soak.log)通过，短回归与长局合计匹配 40 份固定结果。

Windows x64、PowerShell 7、固定 Rust 工具链和 Node.js 26.4.0。在项目根执行以下命令。复验目录含本机席位凭据，请勿公开。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1 -Economy
~~~

[源码 ZIP](../../output/round32/IF-Engine-round32.zip)解压到新目录后核对[逐文件清单](../../output/round32/round32.sha256)和[归档摘要](../../output/round32/archives.sha256)。
