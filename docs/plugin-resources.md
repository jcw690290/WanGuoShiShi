# WGSS 插件资源 · 格式 2 与 3

新组合先读[包格式 3 与服务绑定](composition.md)。格式 3 通过角色声明用途，通过服务选择可替换的资源提供者。格式 2 的精确包依赖继续适用于旧包或需要指定实现的场景。

包格式、模拟 API、Wasm ABI、存档格式和插件自身版本分别管理。当前 API 和 ABI 均为 1。旧格式 1 仍接受原有的清单和 Wasm 两个文件。格式 2 在同一个 ZIP32 中声明资源，宿主按路径从包内读取，不解压到插件指定的目录。

## 插件分类

在 manifest.json 顶层填写一个 `tag` 字符串，例如 `"tag": "经济"`。格式 1–3 均支持，纯数据包、混合包和代码包使用同一字段。标签长度为 1 到 16 个 Unicode 字符，允许字母、数字、汉字、下划线和短横线，至少含一个字母或数字。空串、空格、数组及 null 均会被拒绝。兼容旧包时，缺失字段按「其他」处理。

推荐沿用现有标签。客户端会把下表的英文名（忽略大小写）合并到同名中文组。其余合法标签按原文建组。

| 标签 | 英文名 |
| --- | --- |
| 模式、剧本、世界、地图 | mode、scenario、world、map |
| 历法、人口、经济、军事、外交 | calendar、population、economy、military、diplomacy |
| AI、界面、其他 | ai、ui、other |

宿主通过 `list_modules.available[].tag` 返回分类。标签不授予权限，不绑定服务，也不决定界面类型、更新顺序或依赖关系。修改标签会改变清单摘要，已发布的包必须升级版本。旧客户端会拒绝未知清单字段，请先更新客户端。无需修改旧存档的包。

## 格式 3 的资源提供者

数据包的 `services.provides` 和 `exports` 列出相同的服务名。每个导出路径都须在 `resources` 中声明为 `display` 或 `simulation`。消费端在 `services.requires` 声明服务版本，`reads` 以服务名和操作声明别名。下面是读取年份的清单片段。

```json
{
  "services": {"requires": {"scenario.year": 1}},
  "reads": {"year": {"service": "scenario.year", "on": ["init"]}}
}
```

开局时从 `request.resources.year` 读取选定提供者的年份。更换兼容提供者时保持服务版本、数据结构和标识约定一致。组合、UI 和展示包仅含公开展示资源，在模拟之外加载。`assets/ui.wasm` 属于独立界面控制器。

## 打包

在解压的模式 SDK 根目录执行 `python3 sdk/council/build.py`，可构建[模式、UI 和组合](../sdk/council/README.md)。要只打包布局，执行 `python3 sdk/pack.py sdk/council/ui.json - council-ui.wgss-plugin`。

### 格式 2 旧包示例

以下示例需要完整源码仓库。[地球清单][source-earth] 是纯数据样例，[人口清单][source-population] 是带私有参数的代码样例。以下命令将纯数据包输出到当前目录。

```sh
python3 sdk/pack.py "official plugins/atlas/earth.json" - earth.wgss-plugin
cargo run --locked --bin wgss-plugin -- check earth.wgss-plugin
```

- 清单设置 `package_format` 为 2。代码包设置 `entry` 为 `plugin.wasm`，打包时把第二个参数换成 Wasm 文件。可以省略资源。
- 纯数据包设置 `entry` 为 null，至少提供一个资源，配置为 `{}`。可声明精确依赖，不参与更新、消息、服务、能力、面板和资源读取，不实例化 Wasm。
- 资源相对于源清单所在目录。清单片段如下。打包器读取声明的文件，计算每个文件的 SHA-256 并写入包内清单。未声明的文件不打包。

```json
{
  "resources": {
    "data/year.json": {"access": "simulation"},
    "assets/example.layer.json": {"access": "display"}
  }
}
```

## 资源访问

| access | 内容 | 读者 |
| --- | --- | --- |
| display | 任意字节，格式由展示组件校验 | 当前会话的宿主展示接口 |
| simulation | 受限 JSON，数值只允许整数 | 本包、声明精确依赖的模块或按格式 3 绑定该服务的模块，均须声明读取 |
| private | 同上 | 声明读取的本包代码 |

下面演示按精确包 ID 读取年份。此时跨包依赖必须同时出现在版本选择和顶层 requires 中。宿主创建或恢复会话时解析资源，按操作向 Wasm 请求附加只读输入，例中读取 `request.resources.year`。修改输入副本不会改动资源。

```json
{
  "requires": [{"id":"official.scenario.1913","version":"3.1.0"}],
  "reads": {
    "year": {"package":"official.scenario.1913","path":"data/year.json","on":["init","query"]}
  }
}
```

每个别名可指定 1 到 7 个不重复的操作，支持 init、on_step、on_event、command、query、validate_state、validate_event 和已声明的具名查询，例如 `query:neighbors`。通用 query 和具名查询合并注入。没有匹配资源时不增加请求字段。

前端通过 list_modules 的 display 列表发现资源。调用 `read_display_resource` 传入 package 和 path，返回 Base64。仅能读取当前版本已启用的 display 文件。独立的格式 3 组合、界面、展示包通过 `read_definition` 读取公开 JSON。旧版界面仍可通过 `read_ui_layout` 读取固定路径的布局。地图可导入以 .layer.json 结尾的地区着色文件。其他展示格式需要对应的宿主组件。private 限制运行时访问，分发给玩家的 ZIP 不提供保密性。

## 边界与存档

- ZIP 最大 2,200,000 字节，清单最大 32 KiB，Wasm 最大 2 MiB。最多 64 个资源，每包资源解压后合计最多 8 MiB，安装目录资源合计最多 64 MiB。
- 路径最长 192 字节，根目录为 data、assets 或 locales。各段使用 ASCII 字母、数字、下划线、短横和点，不能以点开头。拒绝重复、越界、未声明或缺失的文件。校验 ZIP 结构、长度、CRC 和资源摘要。
- 每包最多声明 64 个读取别名。资源按绑定操作重复计入 512 KiB 预算。每次操作注入的资源对象编码后最多 128 KiB，完整请求仍受 1536 KiB 限制。大地图几何走展示接口。
- 存档保存内容身份及可变状态。数据包状态为 null。清单摘要覆盖资源声明和文件摘要，同一 ID 和版本换内容会冲突。恢复需保留原包。摘要校验不能认证作者身份。

[source-earth]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/atlas/earth.json
[source-population]: https://github.com/jcw690290/WanGuoShiShi/blob/86a925c8f07563354789504274429d8a3065f861/official%20plugins/atlas/population.json
