# 可替换的游戏组合

## 试玩和回退

在「新游戏」里选择地球 1913 或双星群岛 1820，再选带有国家战略或领导人名称的组合。默认是地球国家战略。两张地图分别有 660 州和 3 州。四个组合使用同一套历法、世界、人口、经济、观察型 AI 和通知插件。只有历法参加逐步更新，其余模块按事件或命令运行。

- 国家战略可以把其他国家的州划给本国。领导人模式增加人物插件。在人物与职务面板依次提交 2、3、4、3，每次推进一步。首次就任和离任后分别尝试调整本国税率，比较权限变化。见[模式试玩和目标](../official%20plugins/modes/README.md)。
- 在「插件」中可另选游戏界面或关闭地图展示。可手动导入 [无地图界面示例](../official%20plugins/interfaces/packages/plain.wgss-plugin)。界面本地计数不进入模拟存档。切换模式、地图或开局需新建游戏。修改预设前可先保存当前局。
- 旧格式 1、2 的包继续可读。旧局要保留原版本和原内容，旧版 Classic 通过兼容层读取原有地图路径。无模式组合仍可用 Kernel Lab。存档不会自动改变模式或迁移到新数据。回退时使用备份的原宿主、包和存档。

## 分发和依赖

[distribution.json](../official%20plugins/distribution.json) 的 packages 列出随客户端分发的压缩包。删除本机已安装包后，重启不会自动补回，可从插件管理恢复。构建时设置 `WGSS_PURE_CLIENT=1` 或省略分发清单，客户端仍可导入本地包。

包格式 3 保持 kernel_api 和 wasm_abi 为 1。清单的 role 决定运行方式，tag 只用于分类。

| role | 职责 |
| --- | --- |
| collection | 提供 data/collection.json，描述可编辑的启动预设 |
| mode | 提供 game.mode v1，管理控制权、目标及命令授权 |
| simulation | 持有本模块可变状态，处理更新、命令、查询和事件 |
| data | 通过服务导出不可变资源 |
| ui | 提供 data/ui.layout.json，可附带独立控制器 |
| presentation | 提供 data/presentation.json，为界面插槽配置地图等展示内容 |

[组合构建示例](../official%20plugins/collections/build.py)生成 schema 1 预设。versions 锁定模拟和数据包版本，config 以模块 ID 为键，updateOrder 只列需要更新的模块。providers 指定服务提供者。ui 和 presentations 分别引用界面和展示包的 ID、版本。预设、界面和展示都不进入模拟存档。启动器先调用 validate_session，再通过 create_session 创建。正常游戏要求恰好一个模式。缺失服务、版本不符、冲突、多个候选未指定提供者都会阻止启动。

## 跨包接口

可替换资源用服务名和版本绑定。下面是[开局数据](../official%20plugins/atlas/v4/opening.json)和[人口模块](../official%20plugins/atlas/v4/population.json)清单的节选。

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

世界拥有归属，人物插件拥有职务，人口独占居民和劳动力计算，经济只按普查数据记账。official.population v3 在初始化和每月结算时发布 district_census schema 1，每块最多 128 州、4096 字节，下一逻辑步送达。替换人口模型要保持[分块协议](../official%20plugins/atlas/v4/examples/population.rs)与[经济接收逻辑](../official%20plugins/economy/v4/src/lib.rs)一致。

宿主在命令前向当前模式发出只读 authorize 查询，schema 为 1。输入含 actor、service、service_version、module_id、name、schema 和 payload。玩家和 AI 身份分别由 dispatch 和受信任的 dispatch_ai 入口赋予。返回 `{"allow":true}` 才继续派发，拒绝可带 reason。授权与执行共享预算，目标插件继续校验业务参数。现有 AI 只观察劳动力。

## 界面与验证

[布局 schema 2](../src/kernel-lab/layout.ts)声明绑定、条件、视图树、播放控制、面板、展示插槽和按钮动作。宿主提供受限的 React 组件和地图绘制能力。按钮可触发导航、存档、推进、局部状态变更、控制器事件和受授权的命令。[示例控制器](../official%20plugins/interfaces/plain/controller.rs)使用无导入的 assets/ui.wasm，接收 event 和 state，返回 state 及可选的 view，不能修改服务绑定。界面插件不能直接执行任意网页脚本。

从仓库根目录运行以下检查。重建插件的顺序和工具链见 [Kernel CI](../.github/workflows/kernel-ci.yml)。

```sh
npm test
npm run build
cargo test --locked --workspace --release
cargo build --locked --release --bin wgss-plugin
python3 scripts/verify-compositions.py target/release/wgss-plugin
python3 scripts/check-portability.py --frontend-only
```

最后一项在不含官方包的临时目录构建前端。具备 Tauri 系统依赖时去掉选项可同时检查宿主。真实 IPC 需另跑工作流中的 bench-smoke。
