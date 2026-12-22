# Classic 经典界面

## 当前界面 2.0.0

国家战略预设推荐 `official.ui.classic` 2.0.0。它使用包格式 3、`role: ui` 和布局 schema 2。[当前源文件](../interfaces/classic/data/ui.layout.json)和[安装包](../interfaces/packages/classic.wgss-plugin)位于 `interfaces` 目录。本目录保留旧版 1.0.0。

1. 选择「双星群岛 1820 · 国家战略」，在地图中点选朝岬，切换人口与劳动力图层。进入「国情」查看国家和目标，在「政务」查看启用的面板。
2. 使用顶部时间控件推进，点「存档」选择槽位，记下日期。回主菜单，在「插件」中选择另一个兼容界面，例如「执政手记」。读回同一个存档，核对日期和模式。
3. 要换回经典界面，再次选择 2.0.0 即可。界面偏好在本机单独保存，切换后地图相机、页面和播放状态重新初始化。若装载失败，可从恢复页重试或重新选包。

布局通过 `game.mode`、`official.calendar` 和可选的 `game.people` 展示信息。`atlas` 插槽可接入[独立地图展示](../interfaces/map/data/presentation.json)，由展示包配置图层、操作与选中效果。`official.ui` 是地图通知模块，不能代替游戏界面。

在仓库根目录只重建当前 Classic 可以运行以下命令。修改已发布内容时提升包版本，同时更新引用的预设。独立制作 UI 见[双星协约](../../sdk/council/README.md)。

```sh
python3 sdk/pack.py "official plugins/interfaces/classic/manifest.json" - "official plugins/interfaces/packages/classic.wgss-plugin"
cargo run --locked --bin wgss-plugin -- check "official plugins/interfaces/packages/classic.wgss-plugin"
```

## 旧版 1.0.0 与布局协议 1

以下说明只适用于[兼容包](classic.wgss-plugin)。宿主通过[兼容层](../../src/kernel-lab/legacyLayout.ts)读取旧布局。新界面请使用[布局协议 2](../../docs/composition.md#界面与验证)。

复制本目录，修改清单中的 ID、名称和版本，保留 `"tag": "界面"` 以便玩家查找。使用格式 2、无代码、无依赖的纯数据包，按 [示例](data/ui.layout.json) 提供公开展示资源 `data/ui.layout.json`，最大 16 KiB。宿主通过 `read_ui_layout(id, version)` 精确读取该文件，不开放其他非活动包资源。客户端只解释预设组件和六位十六进制颜色，忽略扩展字段，不执行插件脚本或样式表。

| 字段 | 协议 1 |
| --- | --- |
| schema | 1 |
| bar、layers | top 或 bottom，分别决定工具栏和图层控件位置 |
| controls | 按顺序放置 brand、clock、panels、save、home，必须含 save 和 home，不能重复 |
| stage | map 或 panels。无地图时显示玩法面板 |
| drawer | left 或 right，地图上的面板从对应侧打开 |
| seal、title、labels | 单字符印章、标题和按钮文字，文字最长 12 个 UTF-16 单元 |
| spans | 1 至 10 个互异整数，有公历时按天换算，无公历时按步计算，超过 1024 步的选项不显示 |
| colors | bar、text、gold、paper、ink、line、sea 分别设置栏底、栏文字、强调色、纸色、正文、边框、海洋 |

在仓库根目录构建，变更已发布内容时升级版本。升级客户端后再导入新协议的界面包。

```sh
python3 sdk/pack.py "official plugins/classic/manifest.json" - "official plugins/classic/classic.wgss-plugin"
cargo run --locked --bin wgss-plugin -- check "official plugins/classic/classic.wgss-plugin"
```

旧版曾在 Linux Tauri 验证安装、布局读取和模拟存读档，使用 Chromium 模拟宿主数据验证桌面与横屏触控尺寸。Windows 和 Android 真机未验证。
