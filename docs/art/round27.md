# 第 27 轮 · 通用美术清单与首件试装

2026-12-19 · [现行路线](../../PLAN.md#现行开发路线) · [A 写实军情室](A-command-room.png) · [生产规则](production.md) · [复验脚本](../../scripts/verify-art.ps1)

**通用需求已锁定 624 项，完成试装 15 件，正式验收仍为 0/624。** 第 28 轮开始生产品牌与背景 12 项。第 27 轮保留原有程序的只读侧栏，完整军情室画面用离线合成稿检查。

![第 27 轮首件与状态对照](round27/contact.png)

## 清单与计数

[逐件清单](core.csv)是 59 个通用批次的明细。每行给出唯一键、名称、用途、[七系统设计](../seven-system-design.md)条目、交付轮次、预定首用轮次和来源方式。SYS 表示跨系统共用。对象键只在已有对应对象时填写。界面任务与美术需求不新增模拟规则。后续改名、拆分或替换应同步更新[批次](batches.csv)和[登记](register.csv)。

| 交付 | 28 品牌背景 | 29 组件 | 30 基础操作 | 31 系统操作 | 32 经济工业 | 33 科技目标 | 34 军事 | 35 地表事件 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 通用项 | 12 | 108 | 96 | 88 | 116 | 64 | 88 | 52 |
| 已试装 | 2 | 4 | 1 | 0 | 2 | 2 | 2 | 2 |

来源计划为自制 552、加工 64、直用候选 8。样件含自制 13、加工 2。一个按钮的六种状态共用一个需求键，运行时增加五个状态键，共 20 张 PNG。历史专属 26 批、376 项尚未启动。测试旗面、字形和评审底图不计件。

## 画面与实测

| 画面 | 合成稿 | 真实客户端只读侧栏 |
| --- | --- | --- |
| 里尔调拨 | [中文](round27/channel-zh-CN-720.png) · [英文](../../output/round27/review/proofs/channel-en-GB-720.png) | [中文议案和粮站图](round27/channel-client.png) |
| 雾港供水 | [中文](round27/isles-zh-CN-720.png) · [英文长选项](round27/isles-en-GB-720.png) | [英文全文与调度图标](round27/isles-client.png) |
| 主菜单 | [原型排版](round27/menu-720.png) · [大图](../../output/round27/review/proofs/menu-1440.png) | 交互留到第 37 轮 |

- [17 张合成稿](../../output/round27/review/proofs/)包含两剧本 × 中英 × 1280×720、1920×1080、2560×1440 共 12 张，另有三档菜单、首件对照和[田野 2×2 平铺](../../output/round27/review/proofs/tile.png)。[机器记录](round27/report.json)列出画布、各文本框、换行、字号、库存、外观容量和图片摘要。底图用于检查构图，位置不代表地图坐标。雾港图取自群岛评审底图，正式港口供水插画排在第 35 轮。
- 使用[布局映射](../../art/round27/layout.json)按九宫格绘制三类框体、六态按钮，旗面按国家键生成。旗面、部队数量、星级和人物职务均独立叠加。检查切角、边缘和旗面透明区。以 80 和 40 像素并排检查小图，以 288×120 检查车辆透明边和粮站主体。田野按远中近三档看重复效果，正式地图仍需混合多种地表、道路和植被。
- 合成稿以思源宋体 CN SemiBold 2.003 核对长地名、0、有符号下限、无符号上限及缺字。仅故意输入的 U+10FFFF 触发码位回退。实际客户端沿用原字体。[只读面板](../../crates/client/src/panels.rs)为后续选项留行，按剩余高度最多换三行，保留 1 像素取整空间。更长的第三方文案仍可省略。
- 样件导出、框体边缘和文字检查均在本机完成。美术签收、正式中英文游戏名、完整客户端操作、异机和公网表现均不在本轮结论内。

## 外观、库存与兼容

[通用包](../../art/round27/art.core/)无需任何剧本专属键。它提供粮运和车辆图鉴。[北海](../../art/round27/channel/)与[群岛](../../art/round27/isles/)各加自己的译文和首屏议案。外观清单使用格式 3、API 1，包版本 0.27.0。母版、许可、字体、九宫格定义与审图材料不参与资源解码。来源、署名和重建边界见[制作记录](../../art/round27/NOTICE.md)。

| 同时启用的外观 | 读取文件 | 读取字节 | 解码 RGBA 字节 |
| --- | ---: | ---: | ---: |
| art.core | 24 | 4,550,652 | 11,968,768 |
| 加 art.channel | 24 + 4 | 4,551,399 | 11,968,768 |
| 加 art.isles | 24 + 4 | 4,551,378 | 11,968,768 |

以上为[加载器](../../crates/content/src/packs/resources.rs)按清单和图片尺寸计算的预算，用真实源包和离线目录复核。每种组合都同时载入菜单、地图、图标、状态与事件等全部试装 PNG。每包低于 512 份文件，总读取低于 32 MiB，总解码低于 64 MiB。未测 GPU 峰值或进程总内存。第 28 轮要用八张实际背景检验按场景加载，不能按本轮结果推算全包容量。

| 工坊分支 | 第 1 小时 | 第 2 小时 | 第 48 小时 |
| --- | ---: | ---: | ---: |
| 里尔调入粮食 | 84 | 96 | 92 |
| 磨坊增开夜班 | 84 | 84 | 88 |
| 雾港清洗凝露网 | 22 | 18 | 34 |
| 开封应急水窖 | 22 | 32 | 40 |

[专项日志](../../output/round27/review.log)核对两剧本开局及逻辑锁、源包和离线中英文、四端摘要、图形探针与四条分支。无外观待办档在有外观时选择，移除外观后恢复到第 48 小时，逐字节比较工坊预览档。夜班和清洗分别验证本机双席 TCP 使用不同外观、入队后重启、重发和导出。详情见[北海](../../output/round27/review/channel/preview/report.json)和[群岛](../../output/round27/review/isles/preview/report.json)。

## 从项目根复验

Windows x64、PowerShell 7，沿用项目 Rust 工具链。制图使用 Node.js 26.4.0，首次安装锁定的制图依赖须能访问 npm。先构建，再复验。每次在 output 下新建目录，重新导出与仓库逐文件比较，无需重新生成插画。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1
~~~

单独重做合成时执行 `node scripts/art/review.mjs output/round27/review`，目录应指向已通过双剧本探针的本机输出。导出到其他新目录使用 `node scripts/art/export.mjs output/round27/another-pack`。原始图、字体、来源与交付件的[摘要](../../art/round27/files.sha256)可独立比对。不要分享复验目录中的席位凭据或房间检查点。

只查看当前客户端的侧栏时任选一条。F2 切换语言，F3 轮换议案和图鉴。

~~~powershell
.\target\debug\game-client.exe --content=packs/sample.northsea/channel.toml --content=art/round27/art.core --content=art/round27/channel
.\target\debug\game-client.exe --content=packs/ember.isles --content=art/round27/art.core --content=art/round27/isles --locale=en-GB
~~~
