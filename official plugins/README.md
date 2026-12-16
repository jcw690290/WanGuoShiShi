# 随游戏安装的官方插件

当前发行组合只有 [1913 年开局](atlas/README.md)。[七个安装包](atlas/packages) 统一使用 [WGSS 包格式 2](../docs/plugin-resources.md)，版本为 3.0.0。[内嵌清单](bundle.rs) 决定客户端首次启动时安装哪些文件。旧版三州样例已移到 SDK 的兼容性测试目录。

| 插件 ID | 包类型 | 职责 |
| --- | --- | --- |
| official.map.earth | 纯数据 | 地理单元、行政州分组、邻接、轮廓和地图许可 |
| official.scenario.1913 | 纯数据 | 开局年份、国家、初始归属和人口 |
| official.calendar | 代码 | 日期推进和月初通知 |
| official.world | 代码 | 邻接查询、当前归属和归属变更 |
| official.population | 代码和资源 | 人口、劳动力和私有计算参数 |
| official.ai | 代码 | 观察劳动力变化 |
| official.ui | 代码和资源 | 归属变更通知和沿海示例图层 |

从仓库根目录运行 `sh "official plugins/atlas/build.sh"` 重建整套插件。单独修改一个包时也要检查依赖方锁定的版本。发布后改变内容需升级版本。
