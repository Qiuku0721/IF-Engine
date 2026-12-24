# 第 33 轮 · 科技与国家目标图标

2026-12-20 · [生产计划](production.md) · [逐件登记](register.csv) · [双语映射](../../art/round33/layout.json) · [制作与许可](../../art/round33/NOTICE.md)

**10 批 64 项通过本机验收，通用美术累计 39 批 484/624 项。** 剩余 140 项。第 34 轮接续军事单位标识 64 项、装备插画 24 项。

![北海发展路线离线试排](round33/development-channel-zh-CN-720.png)

[北海英文](round33/development-channel-en-GB-720.png) · [群岛中文](round33/development-isles-zh-CN-720.png) · [群岛英文](round33/development-isles-en-GB-720.png)

图中初始库存取自工坊预览。路线、等级及选中、常态、禁用三种按钮为美术示例，不定义科技前置条件或国家目标进度。实际客户端探针见[北海](../../output/round33/pilot/channel/client.png)和[群岛](../../output/round33/pilot/isles/client.png)。交互界面按计划在第 37～42 轮接入。

## 交付

| 批次 | 分支与数量 | 深浅底和禁用态 |
| --- | --- | --- |
| A07-1～5 | 工业民用 10、陆军火炮 8、海军 6、航空 6、运输通信行政 10 | [中文](round33/A07-zh-CN-720.png) · [英文](round33/A07-en-GB-720.png) |
| A14-1～5 | 政治 6、经济科研 6、军事 5、外交 3、运输储备与胜利条件 4 | [中文](round33/A14-zh-CN-720.png) · [英文](round33/A14-en-GB-720.png) |

[分层母版](../../scripts/art/development-layers.mjs)用黄铜浮雕、银色部件和深色底座。科技使用方形刻度，目标使用折带与菱形刻度。底色随各类分支变化，一至三枚刻度对应 layout.json 的 tier。图标不含国别、年代或文字。[导出脚本](../../scripts/art/export-development.mjs)生成 [art.development 0.33.0](../../art/round33/art.development/)，依赖 art.core 0.28.0。运行图为 80×80 透明 PNG，逻辑尺寸 40×40。[40 与 60 像素导出](../../output/round33/pilot/development-scales/)留在包外。

工业组织、统筹调度从生成的临时包移除，原始样件仍在第 27 轮目录。第 32 轮登记表缺失的粮箱、磨坊两条试装记录已从第 31 轮源码归档恢复。15 条样件均复核原图摘要，不参与正式计数。

## 复验结果

- [逐件检查](../../scripts/art/check-development.mjs)复核[摘要](../../art/round33/files.sha256)、双语映射、登记、三档尺寸、唯一性、亮度和边缘。修正编队护航领舰上缘后通过。40 像素常态和 46% 不透明度禁用态各比较 21,216 对，其中轮内 2,016 对、跨轮 19,200 对。最接近的巩固边防和维持中立分别相差 88 和 86 个亮度掩码像素。
- [合成报告](round33/report.json)收录 272 张，前 248 张摘要不变。新增两张总览与两套剧本试排，各覆盖中英和 1、1.5、2 倍。剧本分别输出 1280×720、1920×1080 和 2560×1440。
- [容量报告](../../output/round33/pilot/capacity.json)与[独立重建](../../output/round33/confirm/capacity.log)一致。两剧本各配 9 个单场景，每组 9 个外观包共 764 份文件，包括 365 枚图标和 377 张图片，临时包还含 4 张图。最大单包 372 份，本轮包 66 份。峰值读取 20,079,413 字节，每组解码 61,684,224 字节，距 64 MiB 余 5,424,640 字节。八背景组合按预期触发解码上限。这里统计资源加载预算，第 34 轮需按同屏组合测算装备插画。
- [双剧本专项](../../output/round33/pilot.log)通过逻辑锁、源包与编译目录双语对照、四端摘要、两次图形探针、四条分支续局和双席 TCP 重启。存档与工坊预览一致。
- [工作区](../../output/round33/workspace.log)通过格式、严格 Clippy、349 项测试、构建及图形探针。仍有 Vulkan 验证层与注册表清单警告。[旧目录与旧档](../../output/round33/compat.log)、[西港双路线 90 日](../../output/round33/replay.log)、[发布长局](../../output/round33/soak.log)通过。短回归和长局共匹配 40 份固定结果。

Windows x64、PowerShell 7、项目固定 Rust 工具链、Node.js 26.4.0。在项目根运行以下命令。复验目录含本机席位凭据，请勿公开。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1 -Development
~~~

[源码 ZIP](../../output/round33/IF-Engine-round33.zip)解压至新目录后核对[逐文件清单](../../output/round33/round33.sha256)和[归档摘要](../../output/round33/archives.sha256)。项目对外许可、人工签收和第 36 轮整体封版待办。
