# 第 43.1～43.6 轮 · 通用美术实装与实机验收

2026-12-21　[41 张实机原图](../output/round43-art/final/index.html) · [离线截图包](../output/round43-art/final/IF-Engine-live.zip) · [截图校验](../output/round43-art/final/captures.json) · [原图尺寸与取样](../output/round43-art/final/image-checks.log) · [运行游戏](../scripts/play.cmd)

![余烬群岛战略地图](../output/round43-art/final/live-art/map-0.png)

## 交付范围

| 轮次 | 改动和实机证据 |
| --- | --- |
| 43.1 | [主菜单](../output/round43-art/final/menu/home.png)、[选国](../output/round43-art/final/menu/country-ember.isles.png)、[大厅](../output/round43-art/final/lobby/ember.isles-ready.png)共用品牌字标、金属面板与按钮状态。WPF 与 Bevy 均按九宫格保留框角比例，正文采用微软雅黑，标题、金额与行动提示分级。 |
| 43.2 | [群岛](../output/round43-art/final/live-art/map-0.png)与[北海](../output/round43-art/final/live-art/channel.png)使用实际地区栅格、地形和聚落锚点。着色器叠加岩地、农田、草木、海浪和浅滩，按地形选村落、城镇及港口示意。原地图索引仍负责命中检测。 |
| 43.3 | 顶栏、选区、缩略图和底栏使用实装贴图。复验[控制](../output/round43-art/final/live-art/map-1.png)、[库存](../output/round43-art/final/live-art/map-2.png)、[运输](../output/round43-art/final/live-art/map-3.png)、[军令](../output/round43-art/final/live-art/orders.png)和各入口。 |
| 43.4 | [内政厅](../output/round43-art/final/office/isles-3.png)、[指挥部](../output/round43-art/final/command/joint-2.png)、[政务院](../output/round43-art/final/council/talk-2.png)共 21 页签，加入主题插画、选中态、悬停预览、翻页与明细。每页由 8 条调整为 6 条，同步调整点击区域与脚本。 |
| 43.5 | [雾港供水](../output/round43-art/final/council/isles-3.png)显示选项与影响，[明细](../output/round43-art/final/live-art/event-detail.png)显示大图和正文。另验[内阁剪影](../output/round43-art/final/council/minister-0.png)、[编制装备](../output/round43-art/final/command/joint-6.png)和[科技研究](../output/round43-art/final/office/channel-5.png)。 |
| 43.6 | [实机专项](../output/round43-art/final/live-art.log)、[菜单](../output/round43-art/final/menu.log)、[大厅](../output/round43-art/final/lobby.log)、[内政厅](../output/round43-art/final/office.log)、[指挥部](../output/round43-art/final/command.log)、[政务院](../output/round43-art/final/council.log)均在独立目录运行。截图页从这些结果中选取 41 张，包含 29 张 Bevy 实机图和 12 张 WPF 控件图。 |

## 资源与性能

[编译目录](../crates/client/build.rs)索引第 28～35 轮发布包。逐键比对 [core.csv](art/core.csv)，624 个通用键都存在，连同控件状态共 886 张 PNG。游戏按需解码。[界面缓存](../crates/client/src/atlas/art.rs)在重绘时淘汰上一轮未使用的纹理。素材入库数与页面实际用图数分开统计，预留图标、设置和国别目标等随功能与剧本启用。第 36 轮的[冻结检查](../output/round43-art/release.log)独立复验原有素材组合。

- 39 张 Bevy 专项截图的动态界面纹理缓存最高记录为 3,960,384 字节，见[装备日志](../output/round43-art/final/command/joint-6.log)。这个数字仅统计动态界面缓存内的 RGBA 像素，未包含地形常驻纹理、独立页签图标、地图索引、字体、GPU 副本或程序内存。
- [余烬群岛地图重放](../output/round43-art/bench.log)使用本机调试构建和 1920×1080 窗口，前 60 帧预热，采样 240 帧。平移、缩放与切层时帧耗时 P95 为 8.637 毫秒，P99 为 12.176 毫秒，命中查询 P95 为 16.40 微秒。仅代表五陆区场景。
- 实拍发现菜单底部提示裁切、边框压字、事件插画重复、明细断词，以及军令栏可能早于底图完成截图。修正布局与换行，增加底图加载检查，复拍北海军令栏。低分辨率岛屿边缘仍可见阶梯，北海通用地形仍有重复纹理。模组未提供翻译时保留键名。Windows Vulkan 验证层和注册表警告仍存在。
- [战役回归](../output/round43-art/final/campaign.log)复验余烬群岛两条 30 天路线、双席重连和主机重启，单机联机存档一致。回装北海两条 90 天路线和普通剧本开局、继续通过。[工作区回归](../output/round43-art/final/verify.log)含 370 项测试、26 份短基线，[发布长局](../output/round43-art/final/soak.log)另验 14 份基线。联机仍是本机双席大厅。本轮未制作历史专属人物、真实旗帜或正式历史地图。项目方人工美术签收待确认。

## 复验方法

在根目录使用 PowerShell 7，使用新的输出目录。截图由实际客户端和 WPF 控件生成。脚本模拟菜单操作、进入部门、翻页与查看明细，未使用实体鼠标。复核图集收录全部 21 个部门页签，另有部分剧本重复测试不收录。全部截图核对尺寸与颜色采样，重点画面另做目视检查。

~~~powershell
./scripts/cargo.ps1 -CargoArguments @('build','--workspace','--locked')
$d="output/art-"+[guid]::NewGuid().ToString('N')
New-Item -Type Directory $d
./scripts/verify-live-art.ps1 "$d/live-art"
./scripts/verify-office.ps1 "$d/office"
./scripts/verify-command.ps1 "$d/command"
./scripts/verify-council.ps1 "$d/council"
./scripts/play.ps1 -Smoke "$d/menu"
./scripts/play.ps1 -Smoke "$d/lobby" -LobbyTest
python scripts/art/live-gallery.py $d
./scripts/verify-campaign.ps1 "$d/campaign"
./scripts/verify.ps1
./scripts/verify-art-release.ps1
~~~

重放性能时，在已有专项存档的工作目录下设置 IF_ART_BENCH=1 后用 campaign-smoke 打开对应配置、国家和槽位，完成后清除此环境变量。未开启时仍按原方式截图。不要分享席位凭据和房间检查点。

[源码 ZIP](../output/round43-art/IF-Engine-round43.6.zip) · [逐文件校验](../output/round43-art/round43.6.sha256) · [归档校验](../output/round43-art/archives.sha256)
