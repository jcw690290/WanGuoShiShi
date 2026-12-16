# 随游戏安装的官方插件

当前发行组合只有 [1913 年开局](atlas/README.md)。[七个安装包](atlas/packages) 统一使用 [WGSS 包格式 2](../docs/plugin-resources.md)，版本为 3.0.1。[内嵌清单](bundle.rs) 决定客户端首次启动时安装哪些文件。旧版三州样例已移到 SDK 的兼容性测试目录。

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

## 跨目录复现构建

官方插件与旧版样例各有独立 Cargo 工作区。两份 `guest/Cargo.toml` 让 Cargo 按工作区相对路径识别依赖，直接引用同一份 `sdk/rust/src/lib.rs`。修改 SDK 清单时同步这两份清单。运行 `python3 sdk/verify_rebuild.py`（Python 3.11 以上），在另一目录从源码重建并逐字节比对安装包。CI 仍会检查原目录重建与 Git 记录是否一致。

此次构建变化将官方包更新至 3.0.1，兼容测试包更新至 1.0.1。已有存档仍需原始安装包。请保留旧包，必要时从提交 `d8e5d27` 获取 3.0.0 和 1.0.0。
