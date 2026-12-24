# 通用美术试装记录 · 0.27.0

制作与取材日期为 2026-12-19。仅供 WorkServer 项目内部验证。逐件信息见[首件表](../../docs/art/register.csv)，目录内各文件的 SHA-256 见[来源与交付清单](files.sha256)。项目整体许可及对外发布审校仍按[开放清单](../../docs/open-source.md)处理。

## 原创部分

- Codex 在 [metal.mjs](../../scripts/art/metal.mjs) 中以可编辑路径、渐变、纹理和分层绘制徽记、三类容器与按钮、粮箱、磨坊、工业组织、统筹调度、步兵牌和人物剪影。旗面、星级、数量、中英文与地名在 [review.mjs](../../scripts/art/review.mjs) 合成。[A 基准图](../../docs/art/A-command-room.png)只作风格比对。
- 使用 OpenAI 内置 imagegen 生成军情室、粮站和透明运输车，原始栅格与[完整提示词](masters/prompts.json)在 masters。原图按 [export.mjs](../../scripts/art/export.mjs) 等比例适配或缩放。军情室原稿 1672×941，试装导出 1920×1080，品牌轮仍需核对原生大图的细节。coast 和 isles 是两张构图评审底图，地貌和标记位置仅作示意。它们不进入外观清单，不作地图数据或事件成品计数。复现从已保存的栅格开始，重新生成不保证相同。
- 两份议案的中文标题、选项与库存来自项目原剧本和工坊。英文为本次试装译文。测试旗色、人物职务、星级和部队数字为排版测试值。

## 加工部分和字体附件

| 输入与版本 | 使用与留存 |
| --- | --- |
| [Lucide zoom-in 0.468.0](https://github.com/lucide-icons/lucide/blob/0.468.0/icons/zoom-in.svg)，Cole Bemis、Feather 与 Lucide Contributors | 留存[原始轮廓](sources/zoom-in.svg)和[贡献者](sources/zoom-in.json)。读取圆与直线，加粗并绘制金属暗边、高光。附 [Lucide ISC](sources/Lucide-LICENSE.txt) 和 [Feather MIT](sources/Feather-LICENSE.txt) 原文。分发含该图标的游戏或模组时一并保留两份声明，art.core 已附副本，单独导出编译目录时须另带声明。 |
| [Grass Ground](https://polyhaven.com/a/grass_ground)，Charlotte Baglioni / Poly Haven，[1K 漫反射原件](https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/grass_ground/grass_ground_diff_1k.jpg) | [元数据](sources/grass-info.json)含版本散列。原图 MD5 与下载清单 299047258586c762735b7284d3c662c3 一致。提取亮度微纹理，叠加程序化田垄、树篱与阴影。按 [Poly Haven 资产许可](https://polyhaven.com/license) 的 CC0 声明使用，留存[页面快照](sources/polyhaven.html)。网页本身仅作依据，未作为素材入包。 |
| [思源宋体 CN SemiBold 2.003](https://github.com/adobe-fonts/source-han-serif/blob/release/SubsetOTF/CN/SourceHanSerifCN-SemiBold.otf)，Adobe，保留名称 Source | [原版字体](sources/SourceHanSerifCN-SemiBold.otf)与 [SIL OFL 1.1](sources/OFL.txt) 同存，仅在合成时注册。连同原版权和许可交付，不单售字体。未复制系统字体，未改现有客户端字体。 |

复验工具使用 Node.js 与 [锁定依赖](../../scripts/art/package-lock.json)。node_modules 不进入交付，原生渲染与字形检查依赖只在制图和复验时使用。
