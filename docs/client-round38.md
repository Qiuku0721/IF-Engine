# 第 38 轮 · 战略地图与主界面

2026-12-20 · [启动菜单](../scripts/play.cmd) · [开局和档案规则](client-round37.md) · [开发计划](../PLAN.md)

从菜单选择剧本和国家，或继续已有战局。资源栏显示席位、按完整国家键生成的测试旗、可用资金、当前可见地区的首要资源库存合计以及战局日期。库存未知的地区不计入合计。没有译名时显示包内键。测试旗不代表历史旗帜。

| 复验入口 | 菜单第二席 | 客户端实拍 |
| --- | --- | --- |
| packs/ember.isles/manifest.toml | ember.isles:basalt | [余烬群岛，窑岛与淡水库存](../output/round38/release/quick.p0ca3447e8959f6cc.png) |
| packs/sample.northsea/channel.toml | ns:deu | [北海，开局无本席辖区](../output/round38/release/quick.pc9bd5442db9df91c.png) |
| packs/base/manifest.toml | base:birch | [普通剧本，港区与运输服务](../output/round38/release/quick.p553d8bff18bb00f4.png) |

## 操作

- 左键点选区域，右键拖动，滚轮以指针为中心缩放。点击右下小地图移动视野，Home 回到全景。按 N 显隐地名，L 切换本地名。按 C 切换观察席位，菜单仍记录原开局国家。
- 点击底部图层或按 1～4 查看剧本归属、实际控制、物资库存、运输服务。右栏显示所选地区的归属、控制、修复和可见库存。R 调整有权限地区的修复比例。有陆军时按 I 切换军令栏，返回选区情报后可继续使用小地图。带外观面板的包可用 F3 轮换或收起面板，F2 切换包提供的语言。
- F 或放大镜开启检索并暂停，输入城市、别名、地区或国家名称及键，Enter 定位，Esc 取消。国家检索定位到首个匹配的所属或控制区。多项匹配只取一项。
- 顶部依次为暂停、每秒 1 / 6 / 24 小时、单步一小时、到次日、检索和全景。T 循环调速，句点推进一小时，空格推进到次日。F5 写主档，F9 读取，F6 读取跨日自动档，F8 读取主档备份。退出前手动保存，菜单继续游戏读取主档。

## 接入边界

[战局与渲染](../crates/client/src/atlas.rs)沿用包提供的地区、城市、国家配色与席位权限。[战略界面](../crates/client/src/atlas/strategy.rs)为没有地理数据的菜单战局生成独立显示网格，格子大小和相邻关系没有模拟含义。[视图](../crates/session/src/map_view.rs)不补造行政区或接壤边，存档仍使用原包锁。旧无参数演示与无地图的直接命令行入口保留工业桌面。

[着色器](../crates/client/src/atlas.wgsl)让主图和小地图共用地区编号与图层颜色。地图场景按需解码 [8 个图标](../art/round30/NOTICE.md)及[草地和深海底纹](../art/round35/NOTICE.md)，RGBA 合计 729,088 字节，不含模组资源、地图数据、字体和 GPU 开销。保留原包许可。当前采用二维分区和纹理，尚未覆盖 A 参考稿的全部写实地貌。通用美术人工签收待确认。

## 验证与恢复

从项目根目录用 PowerShell 7 依次执行。菜单专项使用独立目录。

~~~powershell
./scripts/verify.ps1
./scripts/play.ps1 -Smoke ("output/map-menu-" + [guid]::NewGuid().ToString("N"))
./scripts/verify-soak.ps1
~~~

[菜单专项](../output/round38/release.log)分别新建和继续三局。隐藏客户端在截图前调用实际控件处理函数，检查四种图层、速度、地区和城市定位、存在辖区时的国家检索、中心拾取、小地图回中、全景、小时和次日推进，重载原档并逐字段比较视图。探针不写自动档。检索输入法和实体鼠标操作未做人工验收。

[完整回归](../output/round38/final.log)覆盖格式、Clippy、352 项 Rust 测试、26 份短基线、旧档与存读对照、内容包、工具窗口和 23 个常规图形探针。[发布长局](../output/round38/long.log)匹配 14 份基线。图形日志仍有本机 Vulkan 验证层和注册表警告。

[源码 ZIP](../output/round38/IF-Engine-round38.zip) · [逐文件 SHA-256](../output/round38/round38.sha256) · [归档 SHA-256](../output/round38/archives.sha256)。解压到新目录。战局和配置快照位于 output，需按第 37 轮说明另行备份。
