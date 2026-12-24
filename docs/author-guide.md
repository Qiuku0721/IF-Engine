# IF Engine 事件工坊 · 43.7

适用于 Windows x64 和 PowerShell 7。将整个 ZIP 解压到可写目录，双击根目录的 Start.cmd。无需安装 Rust、下载地图或复制旧剧本。源码工作区可以运行 scripts/mod-author.cmd。

源码工作区第 43.16 轮新增[组合目标、地区 AI 和限期承诺说明](pledges-43-16.md)。这些配置写入格式 3 剧本的 JSON 文件，旧版图形工坊仍用于事件制作。

## 第一次做议案

1. 选择「法国粮仓」或「英国港口」。分别绑定法国和英国的粮食库存，使用同一份 90 天测试地图。英国模板只演示港口地区的粮食事件，不模拟航线。
2. 模组 ID 可用 studio.grain，标题填「冬粮储备计划」，触发日填 2，最低库存填 100，A 填 35，B 填 5000。按「保存并校验」。加载顺序应为 world.base → studio.grain，地图为 earth-v1。
3. 按「预览分支」。第 1 天末库存为 201 箱。第 2 天日初开出议案，从同一份待决档分别采纳两项。第 3 天末 A 有 436 箱，B 有 501 箱。A 立即增加 35 箱，B 连续两天增产 50%。若 A 使用默认值 20，则结果为 421 箱。
4. 将最低库存改为 5000，预览应提示不满足条件。将触发日改为 91，校验会指出超出剧本时长。改回 100 和第 2 天后再次校验。
5. 按「测试开局」可在不替玩家决策的情况下推进至触发日末。按「导出本地模组」后打开目录。只复制含 manifest.toml 和 events.json 的导出目录到游戏的 packs 下。不要复制整个草稿、工作目录或工具包的 world.base。若已有同 ID、同版本副本，先保留备份再处理冲突。
6. 在游戏「模组配置」选中自己的包，检查依赖并保存配置。使用该配置新开一局，法国粮仓选法国，英国港口选英国。第 2 天在政务院查看待决议案。

## 文件与报告

- 工作目录默认为 output/author，每次修改都会产生新草稿。form.json 用于重新载入表单，project 是源项目。工坊只编辑模板字段，手写扩展请在独立副本中使用命令行。
- 预览和测试目录中的 report.json 为作者摘要。map.changes 只列出归属或控制最终值与底图不同的地区。纯事件模板应为空。
- bundle/report.json 中 history 保留原始时期，opening.date 和 opening.regions 给出应用补丁后的开局。owner_source、controller_source 表示字段来源。格式 3 补丁可追溯到文件，旧格式可能只有包 ID。测试推进不会改变开局报告。
- 地区的 pick 拾取色是固定物理标识。不得修改地图几何或拾取色。若旧项目修改了 pick，请移除此补丁后重新编译。不要手改离线包。
- 依赖缺失时检查 packs/world.base/manifest.toml。不要从压缩包内直接启动。请保留原始项目与存档。

## 命令行复验

在解压目录中打开 PowerShell 7。每次选择不存在的输出目录。

~~~powershell
./game-cli.exe author new mill studio.grain draft 2 100 35 5000 冬粮储备计划
./game-cli.exe author check packs draft
./game-cli.exe author preview packs draft studio.grain:supply 2 preview
./game-cli.exe author test packs draft 1 trial
./game-cli.exe author export packs draft export
./game-cli.exe content-info trial/bundle
~~~

换成 harbor 可测试英国港口。命令行 test 使用天数，0 表示只建局。导出只包含当前项目自身的源文件，依赖需由目标游戏安装。本工具包供本地测试，项目授权待定。
