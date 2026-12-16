# 660 州地图与官方插件 3.0.1

在仓库根目录按照[客户端启动说明](../../docs/launch.md)运行 `npm ci` 和 `npm run lab`。客户端随附 [七个包](packages)，首次列举时安装。选「选用官方插件（7 项）」再选「新建会话」。开局暂停，一步一天。全图显示各国颜色，滚轮或双指缩放、拖动平移、点选地区，也可以从下拉框选择小岛。取消「显示地图」会释放渲染器，不关闭会话。

## 1913 年开局

[七个包及职责](../README.md) · [通用资源协议](../../docs/plugin-resources.md)

[开局源数据](data/1913.json) 包含 47 个国家，650 个有主州和 10 个无主州。地图包提供地理数据，1913 数据包依赖地图，世界、人口与历法读取各自需要的数据。不提供其他开局或剧本管理。全部使用默认配置。

使用原版 Demo 的州人口平衡参数，包括无主州。州月增量暂按初始人口的 0.05% 线性累积后向下取整，劳动力为州人口的 40% 向下取整。没有真实历史普查、培训、职业划分、经济反馈或用工分配。州的气候地形、沿海和邻接沿用原版数据。[地图来源和许可](data/LICENSE.md)。

## 运行契约

五个代码插件使用原模块 ID，包版本 3.0.1、服务版本 2、状态 schema 2、消息 schema 1，兼容 Kernel API 1、Wasm ABI 1、SDK 0.2。全部支持只读 report 查询，载荷为 {}。仅历法参与每步更新，其余按事件运行。世界需要地图和开局包，人口依赖历法，观察 AI 依赖人口，通知 UI 依赖世界。可在新局独立关闭 AI、UI 和地图。

- 历法独占公历日期。月初发布 month（整数 YYYYMM）。人口在下一步处理并发布 census，AI 再下一步比较连续两次劳动力，下降时提示。未定义经济决策前 AI 只观察。
- 世界独占行政州归属。report 中 owners 按 districts 顺序排列，值为对应年代 countries 顺序的 1 起始编号，0 代表无主。外部命令使用稳定 ID。neighbors 查询以地理区域 ID 字符串为载荷。transfer 命令以行政州 ID 和国家 ID 或 null 为参数，成功发布 transferred，UI 次步更新通知计数。面板中的更改归属是实验命令，没有模拟外交条件。示例消息如下。

```json
{"module_id":"official.world","name":"transfer","schema":1,"payload":{"region":"Beijing","owner":"country_29"}}
```

- 人口独占人口和劳动力计算。report 的 residents、workers 按行政州排列。人口只保留结算月数和开局年份，从固定初值推导当前数值。当前玩法无历史列表。
- [地理数据](data/earth.json) 的 regions 记录地理单元，districts 指定行政州包含的地理单元。每个地理单元恰好归入一个行政州。现在一一对应，尚未拆州或开放运行中重划。布局或顺序变更要提升布局版本、包版本并验证旧档。构建时 [prepare.py](prepare.py) 校验拓扑和开局引用，生成用于模拟和展示的独立资源文件。旧档需保留原版本和同摘要的包，不自动迁移。旧版五包会话缺少新版地图资源，使用原客户端查看旧地图。
- 宿主读取绑定服务的面板报告，按地图 ID 和布局版本匹配。仅在显示时加载几何，核对 SHA-256。PixiJS 独立处理相机、选择、首都和图层，不向内核发送鼠标移动。画面按需刷新，过滤视区外的地区，按变化更新着色。当前报告按列整批读取，没有逐帧 IPC，也没有实现逐州增量传输。当前面板显示公开信息，尚无情报系统。
- 通过「加载纯数据图层」选择 [示例 JSON](data/coast.layer.json)。字段为 map、name、colors，颜色为地区 ID 到 #RRGGBB 的映射，文件最多 256 KiB。只在本次地图视图可用，不执行代码、不写存档。也可直接选择当前启用插件中以 .layer.json 结尾的展示资源。

## 验证与性能

```sh
rustup target add wasm32v1-none
sh "official plugins/atlas/build.sh"
cargo build --locked --bin wgss-plugin
python3 "official plugins/atlas/verify.py" target/debug/wgss-plugin
cargo test --locked -p wgss-kernel-lab --test atlas -- --include-ignored --nocapture
npm test
npm run build
npm run lab:build
```

烟测时选择北京，核对 1913 年属中华民国、人口 21000、劳动力 8400。更改归属后在推进前存档，恢复并推进一步，通知计数应只增加一次。推进到第 32 步确认第一个人口月结。再关闭地图并继续推进。

Linux x86_64 调试宿主运行 1913 年七包 1200 天，包含月界前连续 8 次归属变更。单步 P95 为 26.88 ms，峰值 21 次回调、18594686 fuel，末步快照 5638 字节。该计时不含显示与操作命令耗时。完整轮廓 162643 个顶点，概览 129526 个顶点。Linux 无头 Chromium 用模拟 IPC 检查了点选、图层导入、变更命令及 360 px 窄屏。Linux x86_64 调试版在 Xvfb 下通过真实 Tauri IPC 验证七包导入、660 个地区的几何读取、私有资源拒绝访问、存档恢复和 1913 开局数据读取。发布版、Android 和 Windows 构建及设备性能未验证。

讨论细分时建议分别测量两种变化。保持 660 个结算州，仅增加显示多边形，测地图加载、显存和缩放帧耗时。然后增加独立结算州数量，测邻接查询、月结 P95、快照与事件峰值。两组结果不能互相替代。
