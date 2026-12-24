# 第十轮 · 地图整合与审校记录

2026-12-17 · [原始设计](map-engine.md) · [开发记录](development-log.md) · [北海地图源](../packs/sample.northsea/map.json) · [RGB 小图源](examples/map-sample.json)

## 试玩与核对

双击 [play-map.cmd](../scripts/play-map.cmd)。默认英国席位，选中加来。按 Tab 切到 1940 年 7 月 1 日，再按 1、2，对比法国归属和德国控制。按 3 查看本席粮食，未知库存有独立纹理，按 C 轮换席位。按 4 查看多佛到加来的单向运输服务。箭头表示配置的线路容量，地图不会根据接壤或渡口虚构订单。

| 操作 | 结果 |
| --- | --- |
| 左键、右键拖动、滚轮、Home | 选陆区或水域、平移、以光标为锚缩放、全景。背景清空选择 |
| 1–4 或点上方按钮 | 归属、控制、库存、运输 |
| F、输入、Enter | 按名称或别名定位，试 London、Bruxelles、Gand。Esc 取消 |
| L、N | 中文与本地名切换、显隐地名。重叠时优先选中项及主要城市 |
| C、R | 轮换本地席位、调整受控地区修复比例。每次有效指令推进一小时 |
| 空格、T | 推进到次日，或轮换每秒 1、6、24 小时与暂停 |
| Tab、F5、F9 | 切换相互独立的开局、保存、读取。每局保留自己的进度与席位 |

两局各 90 日，按剧本开局日选取名称和政区。跨越某条历史记录的截止日不会回写本局。存档路径使用开局日和内容摘要前缀，读档检查完整内容摘要。外观补丁复用原档。

## 编译与运行

在工作区根目录运行。输出目录和 CLI 存档须为新路径，避免覆盖已有成果。试玩无需下载源地理数据。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('build','--workspace','--locked')
.\target\debug\game-client.exe --map
.\target\debug\game-client.exe --atlas=docs/examples/map-sample.json
.\target\debug\game-client.exe --map --style=packs/sample.northsea/contrast.json
.\target\debug\game-cli.exe mapc packs/sample.northsea/map.json 1940-07-01 output/northsea 128
.\target\debug\game-cli.exe mapc packs/sample.northsea/map.json 1940-07-01 output/highcontrast 37 packs/sample.northsea/contrast.json
.\target\debug\game-cli.exe map-compare output/northsea output/highcontrast
.\target\debug\game-client.exe --atlas=output/northsea
.\target\debug\game-cli.exe map-run output/northsea/logic.json 2 output/ns2.json
.\target\debug\game-cli.exe map-run output/northsea/logic.json 6 output/ns8.json output/ns2.json
~~~

- `mapc` 编译一个日期。客户端传源文件时预载全部开局，传编译目录时只有一个开局。目录包含逻辑包、客户端资源、审校报告、文件校验清单。校验用于检测意外损坏，不提供签名认证。
- `map-release` 同参数，额外要求来源全部标为 approved、几何警告清零。当前样例会被拒绝。该命令只在本地导出文件。
- `map-compare` 检查版本、逻辑、交互和剧本摘要，允许外观不同。外观补丁按已有键替换 labels 和 colors，重名、未知键和越界颜色报错。地图入口独立于原有 TOML 经济模组求解器。
- `map-run` 仅读取 logic.json，可在无图片和无 Bevy 环境继续运行。逻辑拓扑进入 Validated 与完整存档摘要。旧内容没有 geography 字段时保持原有序列化。

## 数据规则

[content::map](../crates/content/src/map/mod.rs) 定义源、审校记录、编译结果和摘要。[raster](../crates/content/src/map/raster.rs) 处理两类输入。源坐标左上为原点。RGB 输入要求同目录无透明通道的 RGB8 PNG，色号为 24 位整数，0 留给背景。矢量输入为已投影、闭合的多环面，坐标单位为千分之一像素，奇偶规则保留孔洞。每面可以直接指定一个区域，或用多个种子按最近距离划区，平局按稳定键。原始经纬度转本地坐标见 [northsea.py](../scripts/northsea.py)。

地物按稳定键排序后使用从 1 起的稠密编号。四邻域只扫描右边和下边，全球图最右列对接首列。分块结果按全图坐标归并。几何接触、人工排除后的陆地邻接、海岸、水域边、具名特殊通行和有向运输服务分别保存。陆地邻接用 offsets / neighbors 压缩。多块区域须声明 multipart。特殊通行保留条件供后续移动规则查询。

[地图会话](../crates/session/src/map_view.rs) 使用已有小时引擎按席位读取控制者、工业数据和单位。会话在本地同步运行。状态更新时替换整份可见视图并清除该局配色缓存。[客户端](../crates/client/src/atlas.rs) 通过同源的 CPU 索引与 [WGSL 整数纹理](../crates/client/src/atlas.wgsl) 拾取和着色，按编号范围选择 R16Uint 或 R32Uint。图层或席位变化只替换样式纹理，保留拾取纹理。小图整图常驻，没有异步瓦片队列。

## 两开局史料初核

- 地图以 [Natural Earth v5.1.2](https://github.com/nvkelso/natural-earth-vector/tree/v5.1.2/geojson) 的 ne_50m_admin_0_countries 和 ne_10m_populated_places_simple 为底图，按[公共领域条款](https://www.naturalearthdata.com/about/terms-of-use/)使用。重建时将两份 GeoJSON 分别放到 output/ne50.json 与 output/neplaces.json，执行 `python scripts/northsea.py`。源包已包含投影后的面和锚点。
- 对照 [USHMM 西欧战役资料](https://encyclopedia.ushmm.org/content/en/article/german-invasion-of-western-europe-may-1940) 和[欧洲占领时间图](https://encyclopedia.ushmm.org/content/en/map/german-conquests-in-europe-1939-1942)，记录 1939-09-01 和 1940-07-01 的国家级控制关系。第二期开局将所示法国北部、比利时及荷兰陆区交由德方控制，英国部分保持英方控制。沿用战前归属。没有逐日推断战役过程。每个开局的记录仅覆盖对应单日，UTC 零时为编者约定。
- 23 个城市逐点核验落区，按现代资料提供城市原名、中文译名和部分别名。多佛点由 (336,342) 北移到 (336,341)，匹配简化海岸。1 个海域碎像素、蒙斯区 2 像素碎片和一处 2 像素短边保留待复核。行政调度区、50 个陆区划分、30 个静态单位、渡口、粮食和运输数值均为演示内容。
- 现代围垦、细小飞地、时期译名及行政边界还需核对同期图幅并独立审校。当前样例不可作为正式历史地图发布。300–600 区正式试验图、全球制图、联机房间和流式瓦片属于后续工作。

## 验收

M01–M06 直接对照 [map-case.json](examples/map-case.json) 和 RGB 原图，覆盖 72 像素、13 个坐标、平面与环绕两种拓扑，以及 18 组分块等价。另测孔洞、重叠面、重复色、日期缺口、错误港口、宽索引、包损坏和发布拦截。M07 在 100%、125%、150%、200% 上做坐标变换测试，本机另跑隐藏窗口探针。M08 与 M09 的本地部分覆盖外观差异、拓扑不兼容、切换席位、读档与无图运行。没有实测网络断线或跨机器加入。

完整回归运行 `.\scripts\verify.ps1 *> output/round10-validation.log`。地图性能回放运行下列命令。

~~~powershell
python scripts/map-bench.py
foreach ($tier in 'S','M','L') {
    .\target\debug\game-client.exe --map-bench "--atlas=output/grid-$tier.json"
}
.\target\debug\game-client.exe --map-bench
~~~

## 本机结果

[工作区验证](../output/round10-validation.log) 通过 140 项测试，零失败。格式、Clippy -D warnings、构建、七类存档对照、九个图形探针通过。legacy-v1 世界摘要保持 `14f62950826370958ce200d3c72614f5100d6bdd8c655e1aeca2ef5097d3b5b9`。现有 Vulkan 验证层及注册表警告仍在，增量编译偶尔回退至复制缓存文件。

[地图回放](../output/round10-replay.log) 在本机 1920×1080 隐藏窗口的开发构建中，预热 60 帧后取 240 帧，执行平移、缩放、中心点拾取、切换图层与开局。每行一次回放，整图单块常驻。

| 场景 | 陆区 / 静态单位 / 国家 | 帧间隔 P95 / P99 毫秒 | CPU 拾取 P95 微秒 | CPU / GPU 索引字节 | 样式更新字节（含预热） |
| --- | --- | --- | --- | --- | --- |
| S | 50 / 30 / 3 | 4.246 / 5.227 | 3.90 | 28,800 / 14,400 | 73,728 |
| M | 1,000 / 500 / 20 | 4.241 / 5.148 | 4.10 | 576,000 / 288,000 | 294,912 |
| L | 10,000 / 5,000 / 80 | 4.461 / 5.499 | 4.60 | 5,760,000 / 2,880,000 | 2,949,120 |
| 北海 | 50 / 30 / 5 | 5.112 / 6.140 | 16.90 | 2,438,436 / 1,219,218 | 73,728 |

优化前 L 的 P99 为 49.869 毫秒。复用每局自己的可见视图和图层配色后复测降至 5.499 毫秒。数据仅用于地图回归，未计 AI、网络、持续日结算或端到端显示延迟，也未做正式发布构建的五次重复测试。
