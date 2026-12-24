# 第 37 轮 · 主菜单与开局

2026-12-20 · [主菜单](../output/round37/release/home.png) · [剧本列表](../output/round37/release/scenarios.png) · [选国](../output/round37/release/country-ember.isles.png) · [存档列表](../output/round37/release/saves.png)

## 运行

从 Windows x64 项目目录启动 [play.cmd](../scripts/play.cmd)。需要 PowerShell 7 和项目工具链。菜单使用 WPF，按场景切换第 28 轮背景，复用徽记、按钮和操作图标。开局后释放菜单背景，由 Bevy 运行所选剧本。无参数直接运行 game-client 仍保留旧演示，命令行显式入口继续可用。

1. 选择「新游戏」，直接选一个清单，或从「模组配置」勾选组合、保存并切换，返回后选择对应配置。当前配置排在前面。直接选择清单会按解析结果复用或创建 quick.p 开头的快照，不会切换管理器当前配置。
2. 从剧本提供的国家键选国。「建立存档并开局」写入单独的第 0 小时档位。F5 保存当前进度，F9 恢复该档位。退出前请先保存，关闭游戏窗口会返回菜单。地图中临时切换观察席位不改写档案的开局国家。
3. 「继续游戏」按最近写入的主存档进入。「读取存档」可选择其他局，查看开局日、已推进小时和包顺序。旧演示的独立存档仍由原入口读取。
4. 备份时同时复制 `output/campaigns/<档号>` 和对应的 `output/mod-profiles/set-<配置名>`。档案的 `entry.json` 记录国家、日期、配置名和完整包锁，`world.json` 沿用引擎存档格式。自动档和备份档沿用各客户端的原有机制。不要同时从两个窗口写入同一局。

## 差异处理

- [源包缺失](../output/round37/release/missing.png)或[安装版本不同](../output/round37/release/version.png)会列出包名、所需版本、清单及可用版本。原快照通过校验时可明确选择离线读取。不会自动升级或替换存档所用的包。
- [快照与档案不符](../output/round37/release/conflict.png)、快照缺失或[主档损坏](../output/round37/release/damaged.png)时停用读取。先恢复原配置目录或对应备份，再重新进入存档列表。单个坏档不会阻止选择其他局。

## 复验记录

| 清单 | 第二席位 | 实际客户端截图 |
| --- | --- | --- |
| packs/ember.isles/manifest.toml | ember.isles:basalt | [余烬群岛](../output/round37/release/quick.p0ca3447e8959f6cc.png) |
| packs/sample.northsea/channel.toml | ns:deu | [北海 official.channel](../output/round37/release/quick.pc9bd5442db9df91c.png) |
| packs/base/manifest.toml | base:birch | [普通剧本](../output/round37/release/quick.p553d8bff18bb00f4.png) |

[菜单专项](../output/round37/release.log)在全新目录驱动 WPF 控件，每套各运行一次开局和继续图形探针。另验切换配置、临时目录缺包及改版、档案与配置冲突、损坏及修复。新增 Rust 测试 `campaign_restores_selected_country_and_progress` 分别推进 24 小时，保存后重新加载并比对视图，同时检查无效国家和重复创建。

[完整回归](../output/round37/verify.log)通过格式、Clippy、350 项 Rust 测试、26 份短回归基线、旧档、内容和工坊、独立剧本、管理器及 23 个常规图形探针。图形日志仍有 Vulkan 验证层和注册表警告。本轮未重跑发布长局，未改变模拟规则。通用美术人工签收仍待确认，地图主界面及按国家键生成测试旗帜安排在第 38 轮。

从项目根目录执行，菜单专项使用独立新目录。

~~~powershell
./scripts/verify.ps1
./scripts/play.ps1 -Smoke ("output/menu-" + [guid]::NewGuid().ToString("N"))
~~~

[源码归档](../output/round37/IF-Engine-round37.zip)与[逐文件校验清单](../output/round37/round37.sha256)存放在本机忽略目录。恢复时解压到新目录。
