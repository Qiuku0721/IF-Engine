# IF Engine · 通用组件 0.29.0

2026-12-19 · [登记表](../../docs/art/register.csv) · [交付清单](files.sha256) · [复验](../../docs/art/round29.md)

## 组件母版

Codex 依照项目 A 参考图，用 [分层路径](../../scripts/art/control-layers.mjs)绘制黑钢、黄铜反光、铆钉、轮廓、控件标记和状态层。A03-1 至 A03-7 共 96 项自制。事件框、测试旗框、六态暖金按钮、通用人物剪影沿用[试装母版](../../scripts/art/metal.mjs)，从原绘制层直接输出双倍尺寸。绘制参数及切片见[组件定义](../../scripts/art/components.mjs)。文字、测试旗面、人物资料、库存、进度与状态选择独立合成。项目整体对外许可仍[待确定](../../docs/open-source.md)。

## 材质依据

A03-8 共 12 项加工。Rob Tuytel / Poly Haven 的 [Metal Plate](https://polyhaven.com/a/metal_plate) 取自 [1K 漫反射下载件](https://dl.polyhaven.org/file/ph-assets/Textures/jpg/1k/metal_plate/metal_plate_diff_1k.jpg)。获取日期为 2026-12-19，保留[资产元数据](sources/metal-info.json)、[下载记录](sources/metal-file.json)和[原件](sources/metal.jpg)，原件 MD5 与下载记录 bd9daf4c04046ca392a38b8df955ed26 一致。[资产许可](https://polyhaven.com/license)为 CC0，可修改、随游戏及模组再分发。同日[许可快照](../round27/sources/polyhaven.html)仅作存证，网页、预览图和标志不进入运行包。

[材质母版](../../scripts/art/finishes.mjs)提取局部明暗差，分频采样，重新制作磨砂、拉丝、磨损、内凹、两种珐琅及六种黄铜件。脚本中自制组件仅使用程序纹理，外部采样限制在本批材质。字体、测试图标和场景沿用[首件记录](../round27/NOTICE.md)与[品牌记录](../round28/NOTICE.md)。复验生成的临时包沿用原有许可文件，编译目录不自动携带许可。
