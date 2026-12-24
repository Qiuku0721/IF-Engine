# 第 43 轮 · 架空剧本完整可玩性验收

2026-12-21，Windows 本机。用 [PowerShell 7 验收脚本](../scripts/verify-campaign.ps1)在新目录复制同一套四个程序、菜单和通用美术。第一次只导出 ember.isles 三份文件，逻辑包无依赖。完成两条路线的单机和双席验收后，向同一目录导入 [channel.toml](../packs/sample.northsea/channel.toml)，最后加入 base。全过程不重新编译，原安装和玩家档案保持不变。

## 复验

~~~powershell
./scripts/cargo.ps1 -CargoArguments @('build','--workspace','--locked')
./scripts/verify-campaign.ps1
./scripts/verify.ps1
./scripts/verify-soak.ps1
~~~

专项每次创建独立目录。请保留足够空间容纳调试程序、美术、截图、存档与检查点。席位文件和房间检查点只留在本机。正常游玩仍用 [play.cmd](../scripts/play.cmd)，[大厅操作](client-round42.md)沿用上轮说明。

## 单机对局

从主菜单选国，推进至第 1 小时，进入内政厅议案页，点对应选项的「采纳」。第 2 小时保存并退出客户端，从菜单加载原档，核对国家、测试旗帜和库存，推进至第 48 小时再到终局。自动化直接调用 WPF 控件和 Bevy 界面处理函数，长时间推进使用地图的步进接口。下表是事件所在地区的库存，结局按剧本时限和世界存档判定。

| 剧本与席位 | 选择 | 第 2 小时 | 第 48 小时 | 终局 | 世界文件 SHA-256 前 12 位 |
| --- | --- | ---: | ---: | ---: | --- |
| 余烬群岛，极光同盟 | 清洗凝露网 | 18 | 34 | 162 | 6E3751F46BDE |
| 余烬群岛，极光同盟 | 开封应急水窖 | 32 | 40 | 152 | F363D4EE9B23 |
| 北海，法国 | 调粮 | 96 | 92 | 0 | AB12F7658F2C |
| 北海，法国 | 磨坊夜班 | 84 | 88 | 0 | 5C18B6E4F297 |

[专项日志](../output/round43/accepted.log)记录完整摘要。余烬群岛跑满 720 小时，北海跑满 2160 小时。四份存档与[第 26 轮](mod-round26.md)独立命令行路线逐份核对。普通剧本另验开局和继续。

## 双席与故障恢复

两条供水路线分别使用两套 WPF 大厅、两个独立客户端和本机 TCP 主机。房主 aurora、客席 basalt。第 1 小时提交选择后强制结束客席，核对离线并重新加入，再强制结束主机。恢复后更换房间码，用原席位重新加入，第 2 小时确认 Applied。房主逐小时推进，客席每 24 小时刷新。终局核对双方旗帜顺序与每条色带，并对两条路线的单机地图、房主和客席截图[取样比色](../output/round43/flags.log)，禁止再推进或提交，导出世界与相同路线的单机文件比较。

[清洗路线房主](../output/round43/accepted/ember.isles-0/tcp/terminal.png) · [清洗路线客席](../output/round43/accepted/ember.isles-0/tcp/guest.png) · [开窖路线房主](../output/round43/accepted/ember.isles-1/tcp/terminal.png) · [开窖路线客席](../output/round43/accepted/ember.isles-1/tcp/guest.png)

## 发现与处理

- 首次推进至第 338 小时后[检查点写入失败](../output/round43/run.log)。原错误缺少底层系统码，不能断定具体原因。现保留失败主机的错误输出。新增 Windows 文件短暂占用测试，[快照发布](../crates/session/src/storage.rs)遇到访问拒绝、共享或锁冲突时最多等待 315 毫秒重试原子替换。持续失败仍向上返回错误，保留旧档，不重发玩家命令。
- 大厅原先缺少旗帜，现按国家键复用地图配色。终局按剧本时长停用按钮，修正了仍提示下一小时结算的问题。
- [工作区回归](../output/round43/regression.log)含 369 项测试、26 份短基线。[长局](../output/round43/long.log)另验 14 份基线。另见[四剧本大厅](../output/round43/lobby.log)及[菜单回归](../output/round43/menu.log)。本机 Vulkan 验证层与注册表警告仍存在。

仅验证本机回环，未测异机、弱网、公网或实体鼠标。联机限大厅、逐小时推进与事件选择。通用美术人工签收仍待确认。下一轮锁定史料来源和专属名录。

[源码归档](../output/round43/IF-Engine-round43.zip) · [逐文件校验](../output/round43/round43.sha256) · [归档校验](../output/round43/archives.sha256)
