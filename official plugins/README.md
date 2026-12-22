# 官方组合与安装包

标准版按[发行清单](distribution.json)安装预设和依赖。纯版先解压 `WGSS-Collections.zip`，再到「插件 → 导入插件」按目录多选。导入操作只安装文件。选好预设后在新游戏页检查依赖。

## 按组合选择文件

下列路径相对于合集根目录，也对应仓库的 `official plugins/`。表中列出文件名主干，**每个文件均以 `.wgss-plugin` 结尾**。先装共用包，再选一行补齐地图、模式、推荐界面和预设。

| 共用目录 | 每个官方预设都要用的文件 |
| --- | --- |
| [atlas/v4/packages](atlas/v4/packages/) | `calendar`、`world`、`population`、`ai`、`ui` |
| [economy/v4/packages](economy/v4/packages/) | `atlas-economy` |
| [interfaces/packages](interfaces/packages/) | `map` 提供推荐的地图展示。关闭展示时可以省略 |

| 游戏 | atlas/v4/packages | modes/packages | interfaces/packages | collections/packages |
| --- | --- | --- | --- | --- |
| 地球 1913 国家战略 | `earth`、`opening` | `strategy` | `classic` | `strategy` |
| 地球 1913 领导人 | `earth`、`opening` | `leader`、`people` | `leader` | `leader` |
| 双星群岛 1820 国家战略 | `islands`、`islands-opening` | `strategy` | `classic` | `islands-strategy` |
| 双星群岛 1820 领导人 | `islands`、`islands-opening` | `leader`、`people` | `leader` | `islands-leader` |

**同名文件请按目录区分。** 例如 `modes/packages/leader` 管理领导人权限，`interfaces/packages/leader` 是「执政手记」，`collections/packages/leader` 是地球领导人预设。`atlas/v4/packages/ui` 提供地图动态通知，实际界面从 `interfaces/packages` 选择。

预设 1.1.0 组合使用[地图及世界 4.1.0](atlas/README.md)、[区域经济 1.0.0](economy/README.md)、[模式 1.0.0](modes/README.md) 和地图展示 1.1.0。国家战略推荐[经典界面 2.0.0](classic/README.md)，领导人推荐执政手记 1.0.0。各预设只有历法参加逐步更新，详见[组合生成脚本](collections/build.py)。

[两国六州经济试验](economy/experiment.md)在实验台独立运行。开发者测试用的 [plain 界面](interfaces/packages/plain.wgss-plugin) 需另行获取。两者均未列入发行清单。

## 旧版兼容包

恢复早期组合 1.0.0 时，地图和世界 4.0.0、地图展示 1.0.0 及原预设可从 [61f52ac](https://github.com/jcw690290/WanGuoShiShi/tree/61f52ac/official%20plugins) 找回。保留建档时的原始文件。下面是更早的七包组合与 Classic 1.0，配套的 [1913 经济 0.2.0](economy/ATLAS.md) 也列在发行清单中。

[旧版 1913 年开局](atlas/legacy-3.1.md)的[七个安装包](atlas/packages)使用包格式 2，版本均为 3.1.0。另附 [Classic 界面包](classic/README.md) 1.0.0。下表及构建说明对应这一代插件。

| 插件 ID | 标签 | 包类型 | 职责 |
| --- | --- | --- | --- |
| official.map.earth | 地图 | 纯数据 | 地理单元、行政州分组、邻接、轮廓和地图许可 |
| official.scenario.1913 | 剧本 | 纯数据 | 开局年份、国家、初始归属和人口 |
| official.calendar | 历法 | 代码 | 每日四个 tick、日期推进和月初通知 |
| official.world | 世界 | 代码 | 邻接查询、当前归属和归属变更 |
| official.population | 人口 | 代码和资源 | 人口、劳动力和私有计算参数 |
| official.ai | AI | 代码 | 观察劳动力变化 |
| official.ui | 界面 | 代码和资源 | 归属变更通知和沿海示例图层 |
| official.ui.classic | 界面 | 纯数据 | 游戏界面布局、配色和时间控制选项，独立于存档 |

从仓库根目录运行 `sh "official plugins/atlas/build.sh"` 重建七个模拟与数据包。单独修改一个包时也要检查依赖方锁定的版本。发布后改变内容需升级版本。

### 跨目录复现构建

官方插件与旧版样例各有独立 Cargo 工作区。两份 `guest/Cargo.toml` 让 Cargo 按工作区相对路径识别依赖，直接引用同一份 `sdk/rust/src/lib.rs`。修改 SDK 清单时同步这两份清单。运行 `python3 sdk/verify_rebuild.py`（Python 3.11 以上），在另一目录从源码重建并逐字节比对安装包。CI 仍会检查原目录重建与 Git 记录是否一致。

分类标签改变了清单摘要，3.1.0 七包必须配套使用。旧存档需要的 3.0.1 原包可从提交 `778de50` 获取。此前跨目录构建修复将官方包更新至 3.0.1，兼容测试包更新至 1.0.1。已有存档仍需原始安装包。请保留旧包，必要时从提交 `d8e5d27` 获取 3.0.0 和 1.0.0。
