# 第 34 轮 · 军事单位标识与装备插画

2026-12-20 · [生产计划](production.md) · [逐件登记](register.csv) · [双语与分层映射](../../art/round34/layout.json) · [母版来源与许可](../../art/round34/NOTICE.md)

**本轮 9 批 88 项，通用美术累计 48 批 572/624 项。** 第 35 轮剩地图 40 项、通用事件 12 项。第 36 轮整体验收。

![北海陆海空编制试排](round34/military-channel-zh-CN-720.png)

[北海英文](round34/military-channel-en-GB-720.png) · [群岛中文](round34/military-isles-zh-CN-720.png) · [群岛英文](round34/military-isles-en-GB-720.png)

图中初始库存及旗面种子来自剧本预览。编制、星级、数量与状态是独立叠加的排版示例。实际客户端探针见[北海](../../output/round34/final/channel/client.png)与[群岛](../../output/round34/final/isles/client.png)。交互界面按计划在第 37～42 轮接入。

## 交付清单

| 批次 | 数量 | 运行包 | 中文与英文对照 |
| --- | ---: | --- | --- |
| A08-1～5 陆军 18、舰种 12、航空任务 10、军阶编制 10、状态 14 | 64 | art.military | [中文](round34/A08-zh-CN-720.png) · [英文](round34/A08-en-GB-720.png) |
| A09-1 步兵武器与火炮 | 6 | art.arms | [中文](round34/A09-1-zh-CN-720.png) · [英文](round34/A09-1-en-GB-720.png) |
| A09-2 装甲与运输 | 6 | art.vehicles | [中文](round34/A09-2-zh-CN-720.png) · [英文](round34/A09-2-en-GB-720.png) |
| A09-3 舰艇 | 6 | art.ships | [中文](round34/A09-3-zh-CN-720.png) · [英文](round34/A09-3-en-GB-720.png) |
| A09-4 飞机 | 6 | art.aircraft | [中文](round34/A09-4-zh-CN-720.png) · [英文](round34/A09-4-en-GB-720.png) |

五包版本 0.34.0，依赖 art.core 0.28.0。保留 art.core 键。步兵牌从第 27 轮分层母版导出 320×160，显示 160×80。其余 63 枚为 80×80，显示 40×40。装备透明图为 576×240，显示 288×120。装备按类别统一取景，均朝右，不提供跨类别的实物比例或型号依据。六件武器火炮由路径绘制，另三类来自独立透明图集。

仅在 -Military 模式从临时包扣除步兵牌和运输车，并移除引用可选运输车的试装面板。保留原试装包与全部 15 条原登记。临时包剩田野和粮站，后续转正须处理词表和议案面板依赖。

## 复验

- [逐项验证](../../scripts/art/check-military.mjs)核对[文件摘要](../../art/round34/files.sha256)、独立重建、登记、双语、三档尺寸、边缘及唯一性。方形军标轮内 1,953 对、跨轮 22,932 对，常态及 46% 不透明度分别比较。最接近的是旅级编制与关闭按钮，亮度掩码差 47 和 48 像素，需在实际界面按位置和用途区分。
- [合成报告](round34/report.json)共 314 张。新增军标总览、四类图鉴与双剧本编制各中英三档，共 42 张。图鉴与编制覆盖 1280×720、1920×1080 和 2560×1440，军标总览加高以便逐行核对。
- [容量报告](../../output/round34/final/capacity.json)与[独立复测](../../output/round34/capacity.json)摘要一致。两剧本 × 九背景 × 四类装备共 72 组。每组 11 个外观包、836 份文件，峰值读取 21,070,948 字节，解码 66,215,424 字节，距 64 MiB 上限还余 893,440 字节。[同时加载车辆和舰艇](../../output/round34/overload.log)及八背景组合均触发解码上限。每次启用一类装备。第 35 轮应单测地图和事件同屏资源，避免叠加无关背景。
- [双剧本专项](../../output/round34/final.log)以车辆包检查四端、双语、图形开局、四条分支存档与双席 TCP 重启。其余装备包通过每组源包与编译目录的逻辑锁和双语对照。
- [工作区验证](../../output/round34/workspace.log)通过格式、严格 Clippy、349 项测试、构建与图形探针。仍有 Vulkan 验证层与注册表清单警告。[旧档](../../output/round34/compat.log)、[西港双路线 90 日](../../output/round34/replay.log)与[发布长局](../../output/round34/soak.log)通过，短回归和长局共匹配 40 份固定结果。

在 Windows x64、PowerShell 7、项目固定 Rust 工具链和 Node.js 26.4.0 下从项目根目录复验。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1 -Military
~~~

[源码 ZIP](../../output/round34/IF-Engine-round34.zip)解压到新目录后核对[文件索引](../../output/round34/round34.sha256)及[归档摘要](../../output/round34/archives.sha256)。复验输出含本机席位凭据，不公开分发。项目对外许可、人工签收与第 36 轮封版待办。
