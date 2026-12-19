# Classic 经典界面 1.0.0

支持界面协议 1 的客户端首次启动时随 1913 组合安装。进入「插件 → 界面 → 经典界面」选择版本，返回游戏或读档后生效。选择保存在本机。切换界面会重置相机、面板和连续推进状态。模拟继续使用原来的七个包和更新顺序，只有 official.calendar 参与逐步更新。official.ui 3.1.0 仍提供归属通知和沿海图层，旧存档继续按原版本恢复。

## 试玩与回退

1. 新建 1913 游戏。点击地区，切换人口和劳动力图层，打开「政务」查看已启用插件的面板。
2. 选择推进跨度或持续推进。公历 3.1.0 支持单 tick、整天和持续推进。一天等于四个 tick，整天推进保留日内时段。持续模式默认每秒 2 tick，可选 1、2、4、8 tick/秒，前一步完成后才启动下一步。打开政务或隐藏页面会暂停。保存游戏后返回主菜单。
3. 在「插件」页换用另一兼容界面，再返回游戏或读档，核对日期。回退时重新选择原界面即可。没有可用界面时仍可返回主菜单、安装插件和保存已有会话。旧客户端没有独立界面选择功能，勿把界面包勾入模拟。

## 制作兼容界面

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

已在 Linux Tauri 验证安装、布局读取和模拟存读档，使用 Chromium 模拟宿主数据验证桌面与横屏触控尺寸。Windows 和 Android 真机未验证。
