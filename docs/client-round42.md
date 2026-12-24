# 第 42 轮 · 多人大厅、模组匹配与联机恢复

Windows 上从 [play.cmd](../scripts/play.cmd) 进入[多人大厅](../output/round42/final/home.png)。更新源码后先在根目录用 PowerShell 7 运行 `./scripts/cargo.ps1 -CargoArguments @('build','--workspace','--locked')`。每个菜单管理一个席位，本机双席打开两次菜单。

## 用余烬群岛开房

1. 两边选择 ember.isles 或各自保存的相同逻辑配置。房主在左侧选 2～4 国，按列表顺序分配，首个选中国家为房主。默认选前两国。保留 `127.0.0.1:0` 自动分配本机端口，点「建立房间」。
2. 房主自动完成[配置核对](../output/round42/final/ember.isles-room.png)，点「加入 / 重连」。复制右上方完整地址和房间码给客席。房主用房间目录的 seat-0.json，第二席用 seat-1.json，依此类推。**每人只领取自己的文件。** 服务器用明文 TCP，仅限本机或可信网络。跨机需由房主指定可达的监听地址。不要公开房间目录、席位文件或战局。
3. 客席填入地址，点「核对配置」，选择对应文件并加入。[配置不符](../output/round42/final/mismatch.png)会禁止加入。检查协议、游戏版本、规则、内容 API、缺包或多余包、版本、文件、加载顺序与摘要。返回菜单选正确快照，必要时在模组配置中重新建立。外观包不参与逻辑锁。核对不传席位凭据，加入时双方再次校验。
4. [全员准备](../output/round42/final/ember.isles-ready.png)后由房主开局，逐小时推进。极光同盟可在第 1 小时用下拉框处理[供水议案](../output/round42/final/event.png)，悬停选项看完整文本。提交后查看请求号，推进后核对回执。若操作时视图已更新，先确认当前状态再决定是否重试。

## 恢复

- **客席掉线**后房主看到[离线](../output/round42/final/ember.isles-offline.png)。新建房间默认不启用 AI 托管，等待重连。再次核对并使用原席位文件加入。开局前掉线需重新准备。
- **主机停止或崩溃**后，选择原配置，在左侧选原检查点，点「恢复主机」。使用新地址和新房间码，所有人凭原席位文件重新加入。已开局的房间直接[恢复战局](../output/round42/final/ember.isles-restored.png)。返回主菜单前先停止主机，关闭房主菜单也会停止其托管进程。备份时保留 `output/rooms` 和 `output/mod-profiles`。
- [大厅](../scripts/lobby.ps1)通过 [game-peer](../crates/server/src/bin/game-peer.rs) 和[独立服务器](server-round17.md)通信，定时轮询本席视图。界面不重发未确认命令。沿用全量检查点和冷启动重演。未改变房间协议、战局格式或结算规则。

## 复验与边界

~~~powershell
./scripts/verify.ps1
./scripts/play.ps1 -Smoke ("output/lobby-" + [guid]::NewGuid().ToString("N")) -LobbyTest
./scripts/play.ps1 -Smoke ("output/menu-" + [guid]::NewGuid().ToString("N"))
./scripts/verify-council.ps1
./scripts/verify-command.ps1
./scripts/verify-office.ps1
./scripts/verify-soak.ps1
~~~

[大厅专项](../scripts/test-lobby.ps1)使用两套 WPF 控件、两个真实客户端进程和一个独立主机。对余烬群岛、[北海 channel.toml](../output/round42/final/official.channel-restored.png)、[联合演练](../output/round42/final/sample.joint-restored.png)与[普通剧本](../output/round42/final/base-restored.png)分别强制结束客席和主机，检查自动刷新、重新加入、房间码轮换与时钟恢复。余烬群岛额外验证错误配置、重复占席被拒、事件请求隔离，重启后第 2 小时收到 Applied。[四组通过](../output/round42/final.log)，共 19 张控件渲染图。没有实体鼠标或异机、弱网、公网测试。

[完整工作区](../output/round42/verify.log)通过 368 项测试和 26 份短基线，[长局](../output/round42/soak.log)匹配 14 份基线。[单机菜单](../output/round42/single.log)、[政务院](../output/round42/council.log)、[指挥部](../output/round42/command.log)与[内政厅](../output/round42/office.log)另行复验。本机 Vulkan 验证层与注册表警告仍在。

本轮联机操作限大厅、逐小时推进与事件选择。Bevy 战略地图和各部门仍是单机会话。第 43 轮再做独立安装、测试旗帜、两条 30 天路线和同命令单机联机终局对照。通用美术人工签收仍待确认。

[源码 ZIP](../output/round42/IF-Engine-round42.zip) · [逐文件校验](../output/round42/round42.sha256) · [归档校验](../output/round42/archives.sha256)。恢复到新目录，另行备份房间、配置和存档。
