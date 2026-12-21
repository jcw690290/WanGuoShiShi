# 随游戏安装的官方插件

[经济试验 · 两国六州](economy/README.md) 作为独立的 Kernel Lab 组合提供。请单独构建、导入并开新局，默认发行组合与存档保持不变。

当前[分发清单](distribution.json)包含[四个开局组合](collections/packages)、[游戏模式和人物](modes/README.md)、[Atlas 4](atlas/v4/)、[州经济](economy/v4/)及[界面与展示](interfaces/)。试玩、服务版本与回退见[组合说明](../docs/composition.md)。

## 旧版兼容包

[1913 年开局](atlas/README.md)的[七个安装包](atlas/packages)使用包格式 2，版本均为 3.1.0。另附 [Classic 界面包](classic/README.md) 1.0.0。下表及构建说明对应这一代插件。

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

## 跨目录复现构建

官方插件与旧版样例各有独立 Cargo 工作区。两份 `guest/Cargo.toml` 让 Cargo 按工作区相对路径识别依赖，直接引用同一份 `sdk/rust/src/lib.rs`。修改 SDK 清单时同步这两份清单。运行 `python3 sdk/verify_rebuild.py`（Python 3.11 以上），在另一目录从源码重建并逐字节比对安装包。CI 仍会检查原目录重建与 Git 记录是否一致。

分类标签改变了清单摘要，3.1.0 七包必须配套使用。旧存档需要的 3.0.1 原包可从提交 `778de50` 获取。此前跨目录构建修复将官方包更新至 3.0.1，兼容测试包更新至 1.0.1。已有存档仍需原始安装包。请保留旧包，必要时从提交 `d8e5d27` 获取 3.0.0 和 1.0.0。
