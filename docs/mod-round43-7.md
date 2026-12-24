# 第 43.7 轮 · 模组平台修复与工坊交付

本轮对应[接入审计第一项](platform-audit-43.md)。修复分发依赖、保护预制地图拾取色，并让作者能从原始时期追到实际开局。没有调整经济公式、存档格式、地图边界或官方剧本。

## 交付

[下载 IF Engine 事件工坊 43.7](../output/round43.7/delivery/IF-Author-43.7.zip) · [SHA-256](../output/round43.7/delivery/IF-Author-43.7.zip.sha256) · [作者指南](author-guide.md) · [法国粮仓](../output/round43.7/delivery/mill.png) · [英国港口](../output/round43.7/delivery/harbor.png)

打包脚本随附 world.base 清单，底图已经嵌入命令行程序。移除旧 base、sample.balance 和其他无关样例依赖。工坊按 UTF-8 读取命令输出，标准错误单独处理，中文路径和含空格的标题按独立参数传递。

打包即验收。脚本把实际 ZIP 解压到独立的中文临时路径，只保留 PowerShell 和 Windows 所需的 PATH，确认 cargo 和 rustc 不可用。两个模板分别执行生成、校验、双分支预览、测试、导出和离线重读，检查标题、目录中的私有文件、逻辑锁、开局摘要与触发前存档。再从压缩包的 Start.cmd 打开两个 WPF 测试窗口，在代码页 936 下检查中文分支标题与结果，并复验表单重载。测试目录见[实际 ZIP 验收日志](../output/round43.7/delivery.log)。

## 固定地图与可修改开局

| 入口 | 规则 |
| --- | --- |
| 源包、工坊、模组管理器 | 继续支持 regions.owner、regions.controller 及合法玩法字段补丁。各版清单均拒绝写入 regions.pick，错误定位至源包、文件和地区。失败不发布导出目录 |
| 独立地图文件与离线包 | 除原有签名检查外，按预制目录核对地区的 pick 和地图特征的 RGB。旧交互摘要没有纳入色号，因此额外校验，保留旧摘要算法 |
| 裸逻辑文件 | 核对地理摘要及陆地拾取值。仅靠更新文件校验和不能使改色生效 |

不能通过改拾取值实现国家换色。覆盖已有国家的显示色应使用外观层。若旧包改写过 pick，需要从源项目去掉那条补丁，重新编译并建立新配置。保留旧版本与旧档备份。

## 报告约定

在 [author check 示例](../output/round43.7/author-check.json)中，测试包只改动一个地区的实际控制方。该包仅为验证使用，不描述历史。

| 输出 | 用途 |
| --- | --- |
| author check、preview、test、export 的 map | version、date、regions 是底图版本、开局日期和陆区总数。changes 仅列最终归属或控制与原始时期不同的地区，base 与 opening 并列 |
| [离线包 report.json](../output/round43.7/controller/report.json) 的 history | 仍为开局日期命中的原始时期，保留来源、起止、行政和主张 |
| 同文件的 opening | date 和 regions 给出实际开局。每个陆区有 owner、controller、owner_source、controller_source。未改字段指向底图，格式 3 补丁指向最后写入的包和文件，早期无字段追踪时保留包 ID |
| content.json 中的 profile.trace | 格式 3 的逐次修改链。可追踪覆盖后又恢复原值的操作，后者不会出现在变化摘要中 |

预览和测试目录顶层 report.json 是作者摘要，完整地图报告在子目录 bundle/report.json。两者都描述开局，后续小时结算结果见各分支存档。

新程序读取旧版合法报告时会在内存中补算 opening，原文件不变。读取新报告时，若日期、地区集合、最终值或写入者矛盾则拒绝。格式 3 同时核对修改链首尾。[旧包复测](../output/round43.7/old-snapshots.log)覆盖上次审计留下的日期、归属、控制和改色样本。旧程序使用严格字段校验，不保证可以读取新增字段的离线报告，相关程序须一起升级。

## 复验

在仓库根目录使用 PowerShell 7。前两条分别执行打包自测和既有 ZIP 复测，其余两条为工作区回归和长局验证。

~~~powershell
./scripts/package-author.ps1
./scripts/verify-author-kit.ps1 -Zip output/round43.7/delivery/IF-Author-43.7.zip
./scripts/verify.ps1
./scripts/verify-soak.ps1
~~~

[工作区日志](../output/round43.7/verify.log) · [长局日志](../output/round43.7/soak.log) · [报告回归测试](../crates/content/tests/compiled.rs) · [四端测试](../scripts/verify-author.ps1)

本机通过 374 项工作区测试，26 份短基线和 14 份长局基线匹配。两个模板的分支存档与独立回放相同。新增控制方的测试包在命令行、客户端、服务器和 peer 中读取同一离线摘要。北海与余烬群岛隔离安装通过。[全球 90 天对照](../output/round43.7/world.log)核验了连续推进和第 30 天恢复的存档一致性。工坊窗口测试使用自动化控件，未进行外部新手试玩。

下一项为共用地理与剧本开局分离。当前 earth-v1 仍自带示例国家、时期、粮食和 90 天时长。本轮没有开放地图编辑，也没有把 1936 年研究数据并入引擎。
