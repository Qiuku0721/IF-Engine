# 开放仓库前的核对清单

2026-12-18 · [许可提案](../PLAN.md#开源协作与许可提案) · [贡献指南](../CONTRIBUTING.md) · [行为准则](../CODE_OF_CONDUCT.md) · [本轮验收](mod-round19.md)

**项目许可待定。** 下列候选来自开发计划，尚未获得最终确认。仓库公开展示源码，尚未发放统一许可证或开放投稿。工作区各包沿用 `publish = false`。

## 按对象做决定

| 对象 | 现有材料与候选 | 公开前还缺什么 |
| --- | --- | --- |
| 引擎、客户端、服务端 | [八个 Rust crate](../Cargo.toml) 和客户端 WGSL。计划提议 MPL-2.0 | 维护者确认权属、覆盖目录、分发修改后的源码政策及外部扩展边界。明确构建脚本、测试、共享会话层和着色器归属 |
| 工具和接口示例 | 创作工具样例、接口示例代码候选 MIT | 区分可复用示例与引擎实现，逐文件确认脚本、模板及文档内代码的归类、署名和声明 |
| 原创内容 | [剧本和命令](../packs/)、[文档示例](examples/)、[旧档夹具](../crates/session/tests/fixtures/round17/)。原创剧本、文字与图形候选 CC BY 4.0 | 逐项记录创作者、版本、来源、改编链、授权依据、署名文本。确认生成数据与文档归属，单列外部素材 |
| 社区模组 | 作者自选，尚无目录服务 | 明确整合包收录、修改、再分发、商业使用与房间下载选择。保留手工导入方案，声明缺失时不默认允许转发 |
| 贡献与治理 | [路线图](../PLAN.md#现行开发路线)、[开发日志](development-log.md)、[最小例子](../CONTRIBUTING.md#从可运行的例子开始) | 确认项目名称与标识、维护者及备用联系人、投稿授权与来源声明、评审和发布权限、举报及申诉渠道。决定公开仓库位置和首个公开版本 |

决策后由维护者添加相应的正文、按路径的许可与署名索引、包元数据和随附声明。首次公开前逐项检查实际导出文件和历史快照，排除本机路径、私人信息、凭据和未经确认的素材。当前本地快照仅用于恢复。

## 数据与依赖实查

- [北海源文件](../packs/sample.northsea/map.json)的 `sources` 与[生成脚本](../scripts/northsea.py)记录 Natural Earth v5.1.2 的国界和城市数据、USHMM 西欧战事参考、项目编写的地名与合成参数。`coast`、`names` 为 draft，`places`、`west`、`sample` 为 checked。逐项核对原始链接、版本、使用依据、署名和历史适用性。地理审校与许可确认分开记录。常规构建使用现成地图，无需重建。
- [联合地图](../packs/sample.joint/map.json)与[海湾例子](examples/map-sample.json)的 sample 来源标为 project / checked。还需补齐作者、配套 [PNG](examples/map-case.png) 来源与允许的用途。普通模组 API 1 清单尚无通用许可字段，不能直接把新字段塞入旧清单。
- [第十轮地图流程](map-round10.md)的 `map-release` 要求来源全部 approved 且几何警告清零。本轮用北海 1939-09-01 实跑，五条来源未通过且有三条几何警告，按预期退出 1。此检查只覆盖地图报告。
- 客户端从本机 Windows 读取 `Fonts/msyh.ttc`，仓库未附字库。另行选择发行字体和回退策略。`.tools` 内的 LLVM 工具来自本机 Rust，打包工具链或运行库前单独清点。
- [Cargo.lock](../Cargo.lock) 含 425 条外部来源记录。本机 Windows GNU 目标的离线元数据返回 304 个外部包版本，均有 license 字段。[本机清单](../output/round19/dependency-inventory.csv)按名称、版本列出声明。全平台离线读取缺少 `accesskit_macos`，数字仅针对所选目标。还需按实际交付目标区分编译期、测试和运行时依赖，核对包内 LICENSE、NOTICE、嵌入资产及分发清单。

在已构建的项目根目录可重新提取本机依赖声明。切换目标时重新生成，保留相应锁文件。

~~~powershell
$meta = cargo metadata --format-version 1 --locked --offline --filter-platform x86_64-pc-windows-gnu | ConvertFrom-Json -Depth 100
if ($LASTEXITCODE) { throw 'cargo metadata failed' }
$meta.packages | Where-Object source | Sort-Object name,version |
    Select-Object name,version,license,license_file,repository |
    Export-Csv -NoTypeInformation -NoClobber -LiteralPath "output/dependencies-$([guid]::NewGuid()).csv"
~~~
