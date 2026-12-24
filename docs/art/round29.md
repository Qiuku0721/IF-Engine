# 第 29 轮 · 通用 UI 组件

2026-12-19 · [生产计划](production.md) · [登记表](register.csv) · [制作记录](../../art/round29/NOTICE.md) · [组件映射](../../art/round29/layout.json)

**A03-1 至 A03-8 共 108 项通过本机验收。** 其中 96 项自制、12 项加工。通用美术累计 120/624 项，剩余 504 项。第 30 轮接续时间、视图、配置、存档、警报和基础操作图标 96 项。

![里尔库存推演，双语排版中的中文 720p 合成稿](round29/ledger-channel-zh-CN-720.png)

[雾港英文库存](round29/ledger-isles-en-GB-720.png) · [里尔调拨](round29/channel-zh-CN-720.png) · [雾港长选项](round29/isles-en-GB-720.png) · [双席大厅](round29/lobby_scene-isles-en-GB-1280x720.png)

以上为离线合成稿。表格按工坊两条分支分别列出初始、第 2 小时和第 48 小时库存，变化值为选中行末值减初值。人物职务与测试旗色用于排版。实际客户端验证了加载与原有只读侧栏，见[北海探针](../../output/round29/final/channel/client.png)及[群岛探针](../../output/round29/final/isles/client.png)。鼠标键盘交互和联机大厅接入按第 37～42 轮执行。整体封版、人工签收和项目对外许可仍待完成。

## 全部状态对照

| 批次 | 项数 | 样张 |
| --- | ---: | --- |
| A03-1 | 16 | [事件、旗面、窗口、托架](round29/A03-1-1.png) · [插画、底栏与分组](round29/A03-1-2.png) |
| A03-2 | 20 | [按钮、开关、页签](round29/A03-2-1.png) · [选择、步进、确认与菜单](round29/A03-2-2.png) |
| A03-3 | 14 | [账本与滚动](round29/A03-3-1.png) · [分页与拖动](round29/A03-3-2.png) |
| A03-4 | 12 | [输入、筛选、滑杆](round29/A03-4-1.png) · [区间与日期](round29/A03-4-2.png) |
| A03-5 | 14 | [剪影、提示、警报与进度](round29/A03-5-1.png) · [角标与禁用说明](round29/A03-5-2.png) |
| A03-6 | 12 | [地图、标尺、图层与叠牌](round29/A03-6-1.png) · [指针与定位](round29/A03-6-2.png) |
| A03-7 | 8 | [席位、准备、延迟、同步与差异](round29/A03-7-1.png) |
| A03-8 | 12 | [钢板、珐琅与包边](round29/A03-8-1.png) · [铆钉与蚀刻](round29/A03-8-2.png) |

- [108 个需求键](core.csv)中，50 个控件各含默认、悬停、按下、选中、禁用、焦点六态。状态灯、准备灯、延迟条、同步盘各有 4、3、5、4 态，其余 54 项各一图。共 370 张静态 PNG。样件转正与变体不重复计件。分层母版保存在[路径程序](../../scripts/art/control-layers.mjs)、[原试装路径](../../scripts/art/metal.mjs)和[金属材质程序](../../scripts/art/finishes.mjs)中。
- [布局](../../art/round29/layout.json)以 1280×720 为逻辑画布。size 为宽、高，padding 和 slice 均按左、上、右、下记录。71 项按[九宫格](../../scripts/art/slices.mjs)保留四边，目标宽高须大于对应两边之和。37 项 slice 为空，保持比例。states 的值加 art.core 命名空间对应[资源清单](../../art/round29/art.ui/resources.json)。旗面由国家键生成并置于旗框下方。文字、数值、进度填充、姓名及职务独立绘制。
- [导出](../../scripts/art/export-ui.mjs)只在正式包保留 2 倍图。另导出 [1 倍与 1.5 倍审图文件](../../output/round29/final/scales/)。[自动检查](../../scripts/art/check-ui.mjs)逐项核对来源、尺寸、文件摘要、非空与状态去重，按三档共做 693 次拉伸，抽检框体透明区与边线。初测发现写回纹理时重复缩放，已重置变换。大窗体改用平铺底材，剪影背后独立铺珐琅，避免拉粗纹理与露出隔线。
- [152 张合成稿](../../output/round29/final/proofs/)含 110 张五画幅品牌与场景、12 张议案、12 张库存表、15 张组件对照及首件与地表各一张。议案及库存表均覆盖北海和余烬群岛、中英两语、720p、1080p、1440p。[机器记录](round29/report.json)保留各档图片摘要、标签范围、字号、库存、容量和缺字结果。仅故意输入的 U+10FFFF 触发回退。本轮没有记录人工生产人日，不能据此估算后续工期。

## 加载与回归

正式 [art.ui 0.29.0](../../art/round29/art.ui/) 依赖 [art.core 0.28.0](../../art/round28/packs/art.core/)，沿用格式 3 和 API 1。无需剧本专属美术。只加载一张场景，叠加测试时再带 9 张其余样件与剧本译文。复验脚本从临时包扣除已转正组件的 9 张旧图。不要直接同时启用两个版本的 art.core。

[18 组容量实测](../../output/round29/final/capacity.json)每组 5 包、397 份读取文件、383 张 PNG，组件包占 372 份文件。最高读取 18,515,093 字节，解码 52,493,824 字节，分别低于 32 MiB 和 64 MiB。八张背景叠加的反例按预期触发 decoded image limit exceeded。保留原加载器与限额。这些数字仅表示资源加载预算，未测显存或进程总内存。

[专项复验](../../output/round29/final.log)对照双语源包和编译目录、无外观逻辑锁、两套四端开局、图形探针、四条跨外观续局和两组本机双席 TCP 重启。两套剧本各分支均与第 48 小时工坊结果逐字节一致。[第 27 轮](../../output/round29/classic.log)与[第 28 轮](../../output/round29/previous.log)的合成报告与留存版本逐字节相同。

[完整工作区](../../output/round29/workspace.log)通过格式、严格 Clippy、349 项测试、构建、16 类存档、3 个第 17 轮旧档和 23 个图形探针。Vulkan 验证层与注册表警告仍在，探针均正常退出。[旧目录与留存档](../../output/round29/compat.log)、[西港 90 日](../../output/round29/replay.log)及[发布长局](../../output/round29/soak.log)通过。短回归和长局共匹配 40 份固定结果。

## 从项目根复验

Windows x64、PowerShell 7、仓库固定 Rust 工具链、Node.js 26.4.0。首次安装制图依赖需访问 npm。每次复验在 output 下新建目录，其中含本机席位凭据，请勿公开。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
npm ci --prefix scripts/art
.\scripts\verify-art.ps1 -Components
~~~

只检查正式包时可运行第一条。第二条将可重建的组件包与缩放导出写到两个新目录。

~~~powershell
.\target\debug\game-cli.exe ui-info zh-CN packs/ember.isles art/round28/packs/art.core art/round28/packs/menu_scene art/round29/art.ui
node scripts/art/export-ui.mjs output/ui-export output/ui-scales
~~~

单独重做合成可使用 `node scripts/art/review.mjs output/round29/final --ui`，目录须指向已完成组件复验的本机输出。恢复见[源码 ZIP](../../output/round29/IF-Engine-round29.zip)、[逐文件摘要](../../output/round29/round29.sha256)、[归档摘要](../../output/round29/archives.sha256)。
