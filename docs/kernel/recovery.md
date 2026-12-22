# 阶段 3 · 从完整检查点恢复

Linux 本地以 00c7c91 的五包世界、种子 42、sdk/world/log.json 的装配为基准。模拟串行运行，不在故障会话中回滚单个模块。检查点为上一次成功手动保存的边界，之后的操作需要重新执行。

| 情况 | 处理 |
| --- | --- |
| 业务拒绝 | 返回拒绝原因，允许继续操作。重复生产不再消耗随机数。 |
| 模块故障、回调或逻辑步超预算 | 记录模块、操作和尝试步，停止会话，禁止写出部分状态。用读取按钮重新装配上次好档。 |
| 写入或同步失败 | 同目录临时文件不发布。保留原档和当前会话，排除磁盘问题后重存。未验证突然断电时的文件系统持久性。 |
| 损坏、缺包、策略或绑定不符 | 拒绝候选，不替换活动会话。按错误给出的 ID 和精确版本找回原包，保留相同摘要。 |
| 迁移失败 | 新路径只允许首次发布，源文件不写入。失败后继续使用源档。 |

Kernel Lab 新文件外层为 checkpoint=1、sha256、snapshot。SHA-256 覆盖递归按键排序后紧凑序列化的快照，只检查意外损坏，不提供签名。仍读取旧版裸快照，旧档没有整档校验，旧客户端不能直接读取新文件。内核快照格式、执行策略和 ABI 均不变。

## 离线升级实例

在已有五包世界的包目录保留所有原包，先关闭客户端。DIR 为 plugins 目录，OLD 为待迁移的实验存档副本（现用 lab.json，早期版本用 session.json），NEW 为不存在的另一文件。执行以下命令。

```sh
sh sdk/build.sh
cargo build --locked --bin wgss-plugin
target/debug/wgss-plugin install "$DIR" sdk/dist/production-v2.wgss-plugin
target/debug/wgss-plugin migrate-production "$DIR" "$OLD" "$NEW"
cargo test --locked -p wgss-kernel-lab --lib checkpoint
cargo test --locked --bin wgss-plugin -- --ignored
```

仅支持 world.production 1.0.0 schema 1 布尔值到 2.0.0 schema 2 的 {"queued":布尔值}。从已安装目标包取得新身份，原服务锁、其他模块、队列与随机流原样保留。校验原档、重新装配、验证迁移快照和序列化往返，最后发布副本。试用前另行备份现有 lab.json。关闭客户端后将 NEW 的副本放到 lab.json，再到实验台点「读取实验局」。回退时关闭客户端并恢复原文件和原包。拒绝其他来源版本，不删除有状态模块，不导入浏览器档。

已验证旧档读取、缺目标包、目标已存在、重复升级、错误摘要和策略、坏队列、重复投递导致模块故障、步内耗尽预算、部分写入中断。升级时库存已有 10 单位粮食且另一次生产待投递，逐步检查其他模块、事件、随机流及新旧状态映射。写入中断采用临时文件故障注入。本轮 Linux 无 WebKitGTK，桌面路径须通过 kernel-ci 的真实 IPC 复验。
