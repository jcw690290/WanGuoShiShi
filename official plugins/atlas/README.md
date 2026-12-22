# Atlas 4.x 地图与世界

[官方预设](../README.md#按组合选择文件)共用历法、世界、人口、观察 AI 和地图通知。切换地图需同时选择对应开局，另开新局。旧七包的精确依赖与性能记录见 [Atlas 3.1](legacy-3.1.md)。

| 开局 | 地图 4.1.0 | 剧本 4.0.0 | 规模 |
| --- | --- | --- | --- |
| [地球 1913](data/1913.json) | `official.map.earth` | `official.scenario.1913` | 47 国、660 州，其中 10 个无主州 |
| [双星群岛 1820](v4/data/start.json) | `test.map.islands` | `test.scenario.islands` | 2 国、3 州，浅礁 Reef 无主 |

## 如何替换地图

1. 从[群岛地理](v4/data/islands.json)和[开局数据](v4/data/start.json)看稳定 ID 的对应关系。为新包分配独立 ID 和版本。每个地理单元只能属于一个州。修改布局或顺序时更新布局版本，重新生成配套资源。
2. 地图提供 `map.geography` v1 和 `map.links` v2。两者的 `map`、`layout` 和地理单元 `ids` 顺序必须一致。邻接表每行只包含唯一、合法、对称的其他单元下标。世界会在开局时检查，不能把地球的地理表与群岛的邻接表混用。
3. 剧本提供 `scenario.year`、`scenario.ownership`、`scenario.population` v1。州序列 `districts` 须与地理表一致。模拟按州 ID 操作，`owners` 中 0 表示无主，其他值从 1 开始索引国家列表。
4. 若要显示地图，提供 `map.metadata`、`map.geometry` 和 `scenario.countries` v1 的展示资源。地图按世界报告的 `district_ids` 和 `country_ids` 对齐列，交换 JSON 对象键的顺序不会改变归属。几何资源需匹配元数据中的 SHA-256。详见[构建脚本](v4/build.py)、[地图展示声明](../interfaces/map/data/presentation.json)及[地图许可](data/LICENSE.md)。

## 运行与核对

- **世界 4.1.0**　`official.world` 服务 v2 持有归属。`neighbors` 查询接受地理单元 ID 字符串，`transfer` 命令接受州和国家 ID。模式先检查权限。归属变更事件在下一步送达通知与经济模块。
- **历法 4.0.0**　`official.calendar` 服务 v2 返回日期、累计步数和每日步数。当前历法一天四步。1913 年第 124 步进入 2 月，下一步人口处理月初通知，第 126 步经济完成首月结算。
- **人口 4.0.0**　`official.population` 服务 v3 独占人口和劳动力计算。默认[参数](data/rates.json)按初始人口每月增长 1/2000，累计增量向下取整，按州计算 40% 劳动力。开局及每月发布分州普查，月结时另发总数供 AI 观察。[区域经济](../economy/README.md)消费分片。
- **地图展示**　展开「图例与图层」可加载[沿海示例](data/coast.layer.json)。自定义 JSON 含 `map`、`name` 和 `colors`，颜色按地理单元 ID 映射到 `#RRGGBB`，文件上限 256 KiB。图层只在当前地图视图使用。

## 构建与回退

仓库根目录使用固定 Rust 工具链、Python 3 和 Node.js 24。下面的测试使用配套经济与模式包。

```sh
rustup target add wasm32v1-none
python3 "official plugins/atlas/v4/build.py"
cargo test --locked --release -p wgss-wasm --test atlas_v4 --test modes
```

构建输出在 [v4/packages](v4/packages/)。旧 4.0.0 地图和世界应配套保留，旧版恢复方法见[兼容表](../README.md#旧版兼容包)。
