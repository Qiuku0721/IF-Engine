# IF Engine

使用 Rust 和 Bevy 开发的大战略游戏原型。玩家在地图上调配生产、组织运输、指挥军队并与其他国家协作。单机和独立服务器共用按小时结算的模拟核心。

![北堤救援战略地图](docs/screenshots/relief.png)

## 在 Windows 上运行

准备 Windows x64、Git、PowerShell 7、rustup 和可用的 GNU 构建环境。项目在 [rust-toolchain.toml](rust-toolchain.toml) 固定了工具链。首次构建需要下载依赖。中文界面使用系统字体。

~~~powershell
git clone https://github.com/Qiuku0721/IF-Engine.git
Set-Location IF-Engine
./scripts/cargo.ps1 -CargoArguments @('build','--workspace','--locked')
./scripts/play.cmd
~~~

启动后选「新游戏」和国家。推荐先选 **world.compact → 北湾联盟**。按 G 查看目标，试着将白帆湾的维修投入调到三成，比较两岸互助和本国建设的结果。

| 剧本 | 玩法 |
| --- | --- |
| [两岸互助](docs/pledges-43-16.md) | 14 天供粮、回援和履约结算 |
| [北堤救援](docs/relief-road-43-10.md) | 运输、驻防、独建和跨国共建 |
| [共同走廊](docs/campaign-round43-9.md) | 30 天个人与共同目标、电脑对手 |
| [世界地图](docs/world-base.md) | 国家级地理测试，尚未细分全球历史战区 |

## 操作

B 打开内政，K 打开指挥部，D 打开政务院。普通命令先排队，按英文句点推进一小时，空格推进至次日。T 调速，C 切换本地席位。地图上 F5 保存，F9 读取主档，F6 读取自动档，F8 读取备份。

多人模式仅供本机或可信网络测试。进入「多人大厅」，核对内容并为每位玩家选择自己的席位文件。请勿公开房间目录、席位文件和个人存档。详见[远程地图](docs/remote-map-43-11.md)。

## 架构与开发

- [工程边界](docs/protocol-43-13.md)介绍内容加载、模拟、会话、协议、传输、服务器、客户端和命令行工具。
- [后台模拟](docs/worker-43-14.md)介绍线程隔离、存档与性能复验。
- [模组作者指南](docs/author-guide.md)和[示例包](packs/world.compact)介绍数据驱动的玩法扩展。
- [开发计划](PLAN.md)记录后续目标。当前公开基线为第 43.16 轮。开发日志中的本地验收输出、历史归档及 1936 研究资料未随源码分发。

~~~powershell
./scripts/cargo.ps1 -CargoArguments @('test','--workspace','--locked')
./scripts/cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--locked','--','-D','warnings')
cargo fmt --all -- --check
~~~

开发构建默认关闭增量缓存，保留项目代码的行号信息。需要完整调试信息时可在本地调整 Cargo 配置。构建产物在 target，存档和测试输出在 output。不要将 output 当作普通缓存整体删除。

## 许可与来源

项目代码和原创内容尚未选定统一许可证。第三方素材沿用各自的许可与署名，见 [art](art) 各批次的 NOTICE、[美术登记表](docs/art/register.csv)和[来源说明](docs/open-source.md)。当前未开放外部投稿。
