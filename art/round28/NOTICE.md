# IF Engine 品牌和场景制作记录 · 0.28.0

2026-12-19 · [逐件登记](../../docs/art/register.csv) · [原件与成品校验](files.sha256) · [验收方法](../../docs/art/round28.md)

本目录收录 A01、A02 的 12 项项目自制资源。范围为 IF Engine 内部制作、重建、集成与测试。未引入新的外部图像或标志。对外发布、商标审校及项目许可仍按[开放清单](../../docs/open-source.md)处理。本记录不授予独立的游戏或模组再分发许可。

- 徽记沿用 [metal.mjs](../../scripts/art/metal.mjs) 的罗盘与月桂分层路径，以双倍画布绘制后导出 256 像素。来源和第 27 轮相同，只在本轮计件。
- [标准字母版](../../scripts/art/brand.mjs)用思源宋体 CN SemiBold 2.003 的字形轮廓叠加金属色阶、边线、阴影和分隔装饰。中文附“战略模拟引擎”说明，正式名称始终为 IF Engine。Adobe 原版[字体](../round27/sources/SourceHanSerifCN-SemiBold.otf)及 [SIL OFL 1.1](../round27/sources/OFL.txt)留在上轮附件，字库未改名、未修改，不装入运行包。
- 军情室沿用[上轮母版](../round27/masters/menu_scene.png)及[对应生成记录](../round27/masters/prompts.json)。其余八张由 OpenAI 内置 imagegen 分别生成，保留[完整提示词](masters/prompts.json)和原始 PNG。按同名键匹配。原画为单层栅格，复验从留存原件开始，重新生成不保证同图。
- [构图映射](layout.json)与[合成脚本](../../scripts/art/proof-brand.mjs)分别记录主体锚点、排版区、字标、遮光、标题、按钮、席位及进度条。场景图中不嵌入这些图层。剧本日期与席位取自本项目，译名及进度示例只供排版测试。上轮组件、字库及许可沿用[原始记录](../round27/NOTICE.md)，试装文件仅在本机输出中重组，未计入本轮正式包。
- 交付目录为 [packs](packs/)。单独使用 art.core 或在它之上选择一个场景目录。图像内容、文字布局和外观版本均不写入模拟及旧档。
