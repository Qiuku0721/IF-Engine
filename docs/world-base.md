# 全球测试地图 earth-v1

后续设计见[地块与省份划分](province-design.md)和[法国交互试划](province-preview.html)。现行游戏仍使用国家级测试数据。

运行 [play.cmd](../scripts/play.cmd)，选择「新游戏 → 世界地图 / 全球测试」，选国家后开局。滚轮缩放，右键平移，Home 回到全图。只想看地图可运行 [play-map.cmd](../scripts/play-map.cmd)。

## 底图范围

使用 Natural Earth 1:50m Admin 0 Countries 的现代参考轮廓，原始资料标记为公有领域，来源摘要见 [earth.json](../crates/content/world/earth.json) 的 sources.ne。底图采用 2048 × 1024 等距圆柱投影，经度方向环绕。共 242 个国家和地区，每个条目对应一个陆地区域，海洋合并为一个区域。名称、颜色和席位用于测试。日期默认 2020-01-01，90 天，统一粮食参数。

本版只用于开发。改变日期不会自动恢复历史疆界。尚未细分省份、海区，也没有按史料配置军队、人口和生产。25 个不足一格的地区用单格示意，名单见 cartographic_notes。编译报告保留 1,352 条小型或狭窄连通区域和 19 条短边提示，发布前须复核，尤其是海峡与陆地接壤关系。

## 模组约定

[事件工坊指南](author-guide.md) · [43.7 开局报告和兼容说明](mod-round43-7.md)。离线包的 history 是原始时期，opening 是应用补丁后的开局。

官方和玩家共用内置底图。工坊新项目依赖 `world.base@^1`，可在法国粮仓和英国港口示例上改事件。引用法国区域用 `earth:r_fra`，席位用 `earth:fra`，粮食用 `earth:grain`。独立地图剧本可参照 [world.base 清单](../packs/world.base/manifest.toml)，在 [map] 中引用 `source = "earth-v1"`。底图由引擎提供，无需复制地图文件。外观层可以替换名称和颜色。

余烬群岛、北海、联合演练与海峡剧本按[兼容清单](../crates/content/world/compatibility.json)校验原有文件。新地图模组不能使用这些旧图或替换地图文件。旧版无地图剧本仍走示意图模式，工坊拒绝将其作为新项目校验或导出。开发用 mapc、离线包与客户端也检查预设地图指纹。编译后的逻辑文件单独检查地理数据。历史地图开发文档中的自制地图示例仅作引擎测试资料。

## 验证

在仓库根目录用 PowerShell 7 运行 `./scripts/verify-world.ps1`。脚本使用独立目录，比较连续 90 天与第 30 天恢复后的终局文件，保存全图以及英国、比利时、日本 12 倍视图。用 `./scripts/verify.ps1` 检查工作区、四个程序的内容摘要、事件工坊和旧剧本回归。

主地图根据邻格所属区域计算连续覆盖率，边界处用三次 B 样条与双线性权重混合，保留单格小岛的中心。点击与绘制使用同样的权重，模拟仍按原始栅格计算邻接。修改时同步检查 [着色器](../crates/client/src/atlas.wgsl) 和 [鼠标点选](../crates/client/src/atlas.rs)。

本机记录包括[新开局和继续](../output/world/menu.log)、[两席断线与房间恢复](../output/world/lobby.log)、[九十天存档对照](../output/world/accepted.log)、[世界全图](../output/world/accepted/overview.png)、[英伦海岸](../output/world/accepted/gbr.png)、[比利时国界](../output/world/accepted/bel.png)和[日本列岛](../output/world/accepted/jpn.png)。联机测试在本机进行。

## 43.8 分离结果

第 43.8 轮把 `world.base` 的地理来源与默认开局数据拆成两个独立输入：`earth-v1` 仍由引擎内置提供稳定的几何、拾取、邻接和锚点；`packs/world.base/opening.json` 只提供测试国家、行政、资源、日期、时限、归属、地点名称、线路和初始单位。地图包通过 `map.opening` 显式引用开局文件，锁文件会分别记录底图配置和开局文件的来源。

因此，开局数据可以在不复制或替换底图的情况下由另一个官方或玩家包维护；旧的 `earth-v1` 地图入口在没有 `map.opening` 时仍回退到内置 legacy opening，保持旧剧本和旧离线包兼容。当前加载器仍要求一个地图根包来承载最终战局，这是装配约束，不代表地理数据与剧本数据重新合并。

## 选择和制作开局

新游戏中选 `world.alternate` 可运行[双席示例](../packs/world.alternate/opening.json)。2048-03-01 开始，持续 30 天。北湾联盟控制白帆湾，归属仍为南岸联邦。示例只验证装配、地图和存档，未设计经济平衡、任务或历史内容。默认全球测试仍为 242 席、90 天。

一个配置选一个根包。两个示例都能单独安装。清单用 format 3，在 [map] 下指定 source、date、seed 和 opening。也可以在 earth-v1 根包省略 opening，另建一个 format 3 逻辑包，在清单顶层声明 `depends = ["根包ID"]` 和 `opening = "opening.json"`。日期和种子由根包提供。不允许两个开局提供者。两处都省略时使用旧版内置开局。

- 每个陆地键在 zones 中最多出现一次。fallback 填补其余陆地，缺省 controller 沿用 owner。administration、owner、controller 和 claims 必须引用已声明的键。
- style.labels 和 style.colors 为每个席位提供名称和颜色。style.flags 可给席位指定三个十进制 RGB 色值，省略时客户端按键生成。区域名称可用 earth:r_fra 等键覆盖。地名可变，锚点和拾取色固定。
- 比较物理地图使用 topology 和 interaction。行政分组仍参与完整逻辑摘要，不能据此跨开局混用存档。开局文件参与锁定，修改后需重新导出。旧版锁定配置须保留原版本包。

## 43.8 复验

在根目录按 README 构建后运行 `./scripts/verify-openings.ps1`。脚本分别复制单个包，检查客户端席位和旗色，再对照第 10 天恢复与连续运行的终局文件。[两局结果](../output/round43.8/verified.log)均一致。[内容测试](../output/round43.8/compiled.log)另验拓扑、交互摘要、改名与锚点、行政分组、独立开局层、无效引用、重复分区和离线重载。[工坊 ZIP](../output/round43.8/IF-Author-43.8.zip)含默认开局文件，已[解压复验两个模板](../output/round43.8/kit.log)。

[白帆湾实机](../output/round43.8/verified/world.alternate/output/content-map.png) · [工作区 377 项测试](../output/round43.8/final.log) · [四端回归](../output/round43.8/content.log)。补齐架空包周边地名和粮食后，重跑了 42 项内容测试、两局存档对照和[四端摘要](../output/round43.8/updated/results.log)。
