# 参与 IF Engine 开发

[路线图](PLAN.md#现行开发路线) · [变更记录](docs/development-log.md) · [架构审计](docs/mod-round19.md) · [行为准则](CODE_OF_CONDUCT.md) · [许可待决事项](docs/open-source.md)

项目处于公开原型阶段，尚未开放投稿渠道或确定项目许可。以下流程可在本机使用。开放投稿后，普通修改通过合并请求评审，核心维护者负责发布。

## 从可运行的例子开始

有相同版本的 `game-cli.exe` 时，可以直接验证内容。若从源码开始，在 Windows 上准备 Git、PowerShell 7 和 rustup，进入项目根目录。首次构建可能需要联网下载工具链和锁定的依赖。先运行下列命令，已有可执行文件的作者可跳到第二段。

~~~powershell
rustc -Vv
.\scripts\cargo.ps1 -CargoArguments @('build','--locked','-p','game-cli','-p','game-server')
~~~

应看到 Rust 1.91.1 和 `x86_64-pc-windows-gnu`。[工具链配置](rust-toolchain.toml)包含 rustfmt、Clippy 和 llvm-tools。若组件缺失，运行 `rustup toolchain install 1.91.1-x86_64-pc-windows-gnu --profile minimal --component rustfmt,clippy,llvm-tools`。用 [cargo.ps1](scripts/cargo.ps1) 传入字符串数组，它在 `.tools` 准备 dlltool 并临时修改 PATH。图形程序单独使用[随 Rust 提供的 LLD](crates/client/build.rs)。保留四任务并发限制，回归脚本按默认 `target` 布局寻找程序。

~~~powershell
$cli = '.\target\debug\game-cli.exe'
& $cli check packs/sample.harvest packs/base
$run = New-Item -ItemType Directory -Path ("output/trial-" + [guid]::NewGuid().ToString('N'))
& $cli lock "$run/packs.lock.json" packs/base packs/sample.harvest
& $cli verify-lock "$run/packs.lock.json" packs/sample.harvest packs/base
& $cli hourly 1 "$run/day1.json" packs/base packs/sample.harvest
& $cli resume "$run/day1.json" 7 "$run/day8.json" packs/sample.harvest packs/base
& $cli inspect "$run/day8.json"
~~~

[丰收包](packs/sample.harvest/manifest.toml)只依赖 [base](packs/base/manifest.toml)。原样加载的顺序为 `base → sample.harvest`，内容摘要为 `1fa39df6a7bea9b7b8666fa78c6aba2556153daf4da6dac1faa5e40316e1c730`，末档为第 192 小时。尝试复制丰收包到练习目录，修改副本中 [rules.json](packs/sample.harvest/rules.json) 的 `add_basis_points`，只选副本和 base。对旧锁执行 `verify-lock` 应报告文件变化，另建目录生成新锁并重开测试局。不要同时选择两个同版本副本。地区、物资等使用完整稳定键，新增对象使用自己的包名前缀。

## 练习跨包补丁

按[七系统作者指南](docs/mod-round21.md)运行铸造包与平衡包。复制 [sample.balance](packs/sample.balance/) 到练习目录，用副本替换原输入。在副本中去掉产线优先级补丁的 `replaces`，执行 `check` 查看写入冲突。恢复该字段并保留对上一写入者的直接依赖，再核对编译目录中的 `trace.changes`。多包组合需要同一个系统对象时，按稳定键补丁，保留完整身份字段。

## 练习事件分支

按[事件作者指南](docs/mod-round22.md)从同一份待选档执行两次 event-choose，检查第 3 天西港粮食日报和复核次数。复制 [sample.relief](packs/sample.relief/) 到练习目录，把 extra_shift 的产量上限改成 9，替换原包重新编译并开局。预计只有加班路线的第 2、3 天日产改为 9。检查旧锁拒绝修改后的内容，原始文件和存档留作对照。

## 练习翻译和替换图标

按[资源包作者指南](docs/mod-round23.md)编译暮色西港。复制 [sample.dusk](packs/sample.dusk/) 到练习目录，在副本的 en.json 中翻译一条事件标题，用副本替换原包。用 `ui-info en-GB` 检查译文和来源，`verify-lock` 应仍接受旧逻辑锁。再去掉 resources.json 的 `replaces` 中对应图标的一项，`check` 应指出两个来源。恢复声明后验证同一份待选档的结果。原始逻辑文件和已有样例包不必修改。

## 练习冲突与回退

按[管理器指南](docs/mod-round24.md)创建快运配置，同时启用地方运输包，核对冲突路径、前值和新值。换包时另存，切回快运后再续原档。改动依赖求解或配置格式时，用 [verify-mods.ps1](scripts/verify-mods.ps1) 复测停用、升级、外观漂移和离线回退。用 `mods verify` 比较源包和两类文件锁，`verify-lock` 仍只校验逻辑。窗口和命令行必须共用内容校验器。

## 提交独立剧本

参考[两套开局与隔离复验](docs/mod-round26.md)。用 `game-cli author check` 指定项目目录或具体的 TOML 文件。保留清单原名和已锁定文件字节，单独提供没有密钥的房间配置。说明首日议案的国家、选项、库存和世界摘要。构建工作区后运行 [verify-scenarios.ps1](scripts/verify-scenarios.ps1) 检查两套基准剧本。新剧本若依赖其他包，另列版本并在仅安装所声明依赖的目录里复验。

## 用事件工坊提交样例

按[事件工坊指南](docs/mod-round25.md)试做磨坊议案。把最低库存从 100 改到 5000，核对第 2 天没有答复选项，诊断显示实际库存 101。恢复门槛，再导出一份新包。提交可复现的源文件、依赖版本、开局摘要和关键结算值。草稿表单、工具包、测试档与本地配置留在 output。

开发时先构建工作区，用 [verify-author.ps1](scripts/verify-author.ps1) 对照新作品在四个程序的开局、两条独立续档和窗口表单。它已接入完整回归。[打包脚本](scripts/package-author.ps1) 单独构建 release 命令行并按内容锁收集模板依赖。解压后可执行 `.\Start.cmd -Smoke output/window` 在新目录测试窗口。工具包仅供本地验证，公开分发前另核对[许可和署名](docs/open-source.md)。

## 改动与验证

1. 先核对交接、工作区状态和目标轮次。复现问题时记下操作系统、版本、命令、开局日期、内容锁和首个异常小时。修复规则前先加一个能复现差异的测试。翻译或史料修订附原文出处、时点和使用依据。
2. 基于已有提交创建主题分支，每次聚焦一项变更。触及存档、网络、内容 API 或摘要语义时，先写提案说明问题、备选方案、版本策略、旧档与迁移成本、测试计划。按[治理提案](PLAN.md#开源协作与许可提案)建议预留 7 天讨论，记录结论与理由。
3. 普通包先运行 `check` 和锁验证。普通包与地图清单使用 `compile` 编译到新目录，用 `content-info` 核对各端。旧地图仍可用 `mapc`。详见[清单与迁移](docs/mod-round20.md)。用 `map-compare` 验证外观替换。`hourly`、`resume`、`map-run` 按天推进，其余军令和 AI 入口按小时。示例见[运行说明](README.md)。
4. 在项目根目录依次执行下面的验证。默认 Cargo 成员不含客户端。图形探针需要本机图形环境和 Windows 中文字体，房间测试会启动本机进程。若只跑部分，列明缺项与原因。

~~~powershell
.\scripts\cargo.ps1 -CargoArguments @('test','--locked','-p','game-content','-p','game-server')
.\scripts\verify.ps1
.\scripts\verify-soak.ps1
~~~

短回归检查格式、严格 Clippy、全工作区测试和构建、存档与图形。长局使用 release，单独运行以减少测量干扰。末行分别应为 `verification finished` 与 `soak verification finished`。[第 18 轮固定摘要](scripts/baseline/)会额外检查直跑与续跑一起偏离旧结果的情况。若有差异，保留失败目录，先比较包锁和逻辑文件，再查首个分歧日与小时。确需改变格式时保留旧版用例，写清迁移和新基准来源，随变更评审。

## 提交前清单

- 说明目的、影响范围、复现命令、预期与实测、未验证平台，附可复用的小样例。界面可附脱敏截图。更新相关文档、[进度记录](docs/development-log.md)。
- 列出新增数据、素材、依赖的作者、版本、来源、署名和已知限制。原型里的许可候选仍待确认。
- 检查 `git status --short` 和 `git diff --cached`。不要把构建产物、IDE 设置、日志、房间目录、席位文件或个人存档放入提交。注意 `packs/**` 与旧档夹具按原始字节保留，禁止批量转换换行或格式化。
