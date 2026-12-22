# 可替换的游戏组合

## 试玩和回退

标准版可在「新游戏」里选择地球 1913 或双星群岛 1820，再选带有国家战略或领导人名称的组合。默认是地球国家战略。两张地图分别有 660 州和 3 州。四个组合使用同一套历法、世界、人口、经济、观察型 AI 和通知插件。只有历法参加逐步更新，其余模块按事件或命令运行。

- 国家战略可以把其他国家的州划给本国。领导人模式增加人物插件。在人物与职务面板依次提交 2、3、4、3，每次推进一步。首次就任和离任后分别尝试调整本国税率，比较权限变化。见[模式试玩和目标][source-modes]。
- 在「插件」中可另选游戏界面，在「设置」里可关闭展示。可手动导入 [无地图界面示例][source-plain-ui]。界面本地计数不进入模拟存档。切换模式、地图或开局需新建游戏。修改预设前可先保存当前局。
- 旧格式 1、2 的包继续可读。旧局要保留原版本和原内容，旧版 Classic 通过兼容层读取原有地图路径。无模式组合仍可用 Kernel Lab。存档不会自动改变模式或迁移到新数据。回退时使用备份的原宿主、包和存档。

## 分发和依赖

[distribution.json][source-distribution] 的 packages 列出随客户端分发的压缩包。删除本机已安装包后，重启不会自动补回，可从插件管理恢复。构建时设置 `WGSS_PURE_CLIENT=1` 或省略分发清单，客户端仍可导入本地包。

包格式 3 保持 kernel_api 和 wasm_abi 为 1。清单的 role 决定运行方式，tag 只用于分类。

| role | 职责 |
| --- | --- |
| collection | 提供 data/collection.json，描述可编辑的启动预设 |
| mode | 提供 game.mode v1，管理控制权、目标及命令授权 |
| simulation | 持有本模块可变状态，处理更新、命令、查询和事件 |
| data | 通过服务导出不可变资源 |
| ui | 提供 data/ui.layout.json，可附带独立控制器 |
| presentation | 提供 data/presentation.json，为界面插槽配置地图等展示内容 |

[组合构建示例][source-collections]生成 schema 1 预设。versions 锁定模拟和数据包版本，config 以模块 ID 为键，updateOrder 只列需要更新的模块。providers 指定服务提供者。ui 和 presentations 分别引用界面和展示包的 ID、版本。预设、界面和展示都不进入模拟存档。启动器先调用 validate_session，再通过 create_session 创建。正常游戏要求恰好一个模式。缺失服务、版本不符、冲突、多个候选未指定提供者都会阻止启动。

## 跨包接口

可替换资源用服务名和版本绑定。下面是[开局数据][source-opening]和[人口模块][source-population]清单的节选。

```json
{
  "services": {"provides": {"scenario.population": 1}},
  "exports": {"scenario.population": "data/residents.json"},
  "resources": {"data/residents.json": {"access": "simulation"}}
}
```

```json
{
  "services": {"requires": {"scenario.population": 1}},
  "reads": {"people": {"service": "scenario.population", "on": ["init", "query", "on_event"]}}
}
```

两端还需遵守同一数据结构、州顺序和标识约定。展示资源用 display，插件内部参数用 private。仅当必须锁定特定包时才使用包 ID 和精确版本依赖。

世界拥有归属，人物插件拥有职务，人口独占居民和劳动力计算，经济只按普查数据记账。official.population v3 在初始化和每月结算时发布 district_census schema 1，每块最多 128 州、4096 字节，下一逻辑步送达。替换人口模型要保持[分块协议][source-census]与[经济接收逻辑][source-economy]一致。

宿主在命令前向当前模式发出只读 authorize 查询，schema 为 1。输入含 actor、service、service_version、module_id、name、schema 和 payload。玩家和 AI 身份分别由 dispatch 和受信任的 dispatch_ai 入口赋予。返回 `{"allow":true}` 才继续派发，拒绝可带 reason。授权与执行共享预算，目标插件继续校验业务参数。现有 AI 只观察劳动力。

## 界面与验证

[布局 schema 2][source-layout]声明绑定、条件、视图树、播放控制、面板、展示插槽和按钮动作。宿主提供受限的 React 组件和地图绘制能力。按钮可触发导航、存档、推进、局部状态变更、控制器事件和受授权的命令。[示例控制器][source-controller]使用无导入的 assets/ui.wasm，接收 event 和 state，返回 state 及可选的 view，不能修改服务绑定。界面插件不能直接执行任意网页脚本。

以下检查需要完整源码仓库、Node.js 24、已安装的前端依赖和 Rust 工具链。请从仓库根目录运行。重建插件的顺序和工具链见 [Kernel CI][source-kernel-ci]。

```sh
npm test
npm run build
cargo test --locked --workspace --release
cargo build --locked --release --bin wgss-plugin
python3 scripts/verify-compositions.py target/release/wgss-plugin
python3 scripts/check-portability.py --frontend-only
```

组合脚本核对六种配置、模拟结果和界面定义。最后一项在不含官方包的临时目录构建前端。具备 Tauri 系统依赖时去掉选项可同时检查宿主。`--smoke-host` 构建用于 IPC 的纯宿主，窗口交互需按工作流另行启动。

## 独立发行与开发

运行 `python3 scripts/package-plugins.py packages` 生成 WGSS-Collections.zip 与 WGSS-Mode-SDK.zip。前者包含发行清单列出的可独立导入包，后者内含[双星协约模板](../sdk/council/README.md)、Rust 访客库和打包器。解压后按模板说明构建。在仓库内可用 `python3 scripts/verify-council.py target/release/wgss-plugin` 从这两个压缩包重建，安装、预检并通过界面生成的指令回放。Windows 的两个安装程序使用相同应用标识和用户数据目录，纯版省略内嵌资源，已有插件和存档仍会保留。请在空用户目录验证首次安装。

## 组合 1.1 与兼容边界

地图、世界 4.1.0 配套使用 `map.links` v2。邻接资源包含 `map`、`layout`、`ids` 和 `neighbors`，区域顺序须与 `map.geography` 一致。每行索引唯一、对称且不含自身。世界在开局校验整张表，报告以 `district_ids` 和 `country_ids` 描述列顺序。展示端用稳定 ID 映射显示目录和统计列。没有这两个向量的历史报告沿用原始排列规则。恢复旧档保留原包，旧版 4.0.0 组合可从提交 `61f52ac` 获取。

命令先按提供者清单里的 `command_services` 查找所属服务，例如 `{"set":"taxes"}`。该可选字段只用于格式 3，键须是已声明命令，值须是自身提供且被选中的服务。省略时优先选模式明确依赖的唯一已绑定服务，若没有匹配的依赖则使用唯一可用绑定。仍有歧义时拒绝创建会话。宿主确定调用者，插件和 UI 不能通过请求覆盖解析结果。

模式的 `report` v1 自动向 UI 公开。其他格式 3 模拟插件可以声明 `ui_report` 能力，公开同名只读查询。两者都使用空对象参数，无须声明操作面板。面板自己的查询仍独立执行。UI 的 `command` 动作允许用 `from` 追加只读标量参数，例如 `{"kind":"command","source":"team","name":"join","schema":1,"payload":{},"from":{"code":"selection.key"}}`。不允许覆盖固定参数。表格使用 `{"kind":"table","from":"team.members","columns":[{"label":"姓名","field":"name"}],"limit":50}`，最多 16 列、256 行。

多边形展示允许声明 `facts` 字段清单、`highlight`（feature 或 group）以及各图层 `scale`（linear、sqrt 或 log）。参考[地图展示定义][source-presentation]。UI 启动时先试装控制器并核对展示区域冲突，再替换当前局。缺失推荐展示或 UI 时可在插件页重新选择。

## 展示操作与交互控件

地图 action 的 target 可指向另一个已绑定的服务，例如 `{"service":"game.mode","version":1}`。缺少目标时隐藏操作。subject 默认为 group，传入分组 ID，设为 feature 时传入点选地理单元的 ID。省略 value 时只提交 key 对应的 ID，适合标记地点。有 value 时展示目录下拉框，可用 allowEmpty 为 false 禁止空选项。所有操作经同一授权和业务校验。

布局 schema 2 支持 list、dialog 和 canvas。下例在弹窗中展示名单和进度。弹窗自带关闭按钮。若返回主菜单的按钮只在弹窗内可见，宿主仍会提供独立返回入口。

```json
{"kind":"dialog","label":"签署进度","children":[
  {"kind":"list","from":"mode.countries","limit":100},
  {"kind":"canvas","label":"已签占比","width":220,"height":20,"animate":true,"shapes":[
    {"kind":"rect","x":0,"y":0,"width":220,"height":20,"color":"#357369","from":"mode.signed","max":2}
  ]}
]}
```

list 用 field 选择每行的文本字段，最多 256 行。画布按声明顺序叠加 rect、circle（radius）和 line（endX、endY）。使用整数坐标和六位十六进制颜色。可选 background 服务引用只能读取模拟组合公开的 display PNG，限制 1 MiB 和 1024 × 1024 像素。每个布局最多 8 块画布、合计 2,097,152 像素和 512 个图形。animate 在本地执行入场动画，遵循系统减少动态效果的设置。

声明控制器后可在 canvas 设置 onPress 和 onKey 事件名，在布局顶层设置 onResize。控制器除 event 和 state 外可收到 input。点按提供 x、y 和 device，键盘仅在画布聚焦时提供方向键、Enter 或空格的 key，窗口变化提供 width 和 height。事件合并或丢弃忙碌期的输入，不能直接执行模拟命令。

[source-modes]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/modes/README.md
[source-plain-ui]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/interfaces/packages/plain.wgss-plugin
[source-distribution]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/distribution.json
[source-collections]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/collections/build.py
[source-opening]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/atlas/v4/opening.json
[source-population]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/atlas/v4/population.json
[source-census]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/atlas/v4/examples/population.rs
[source-economy]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/economy/v4/src/lib.rs
[source-layout]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/src/kernel-lab/layout.ts
[source-controller]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/interfaces/plain/controller.rs
[source-kernel-ci]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/.github/workflows/kernel-ci.yml
[source-presentation]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/interfaces/map/data/presentation.json
