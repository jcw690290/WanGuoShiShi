# 阶段 2 · 共享库存与逐步回放

在独立的 Kernel Lab 中验证三个国家如何争用同一批货物。五个本地 Wasm 包共用阶段 1 的服务绑定、显式状态和排队事件。规则属于 [微型世界示例](../../sdk/world/)，没有修改 1913 游戏、内核投递语义或 Wasm ABI。

## 从干净目录复现

按 [SDK 构建说明](../../sdk/README.md#构建与一致性测试)准备 Rust、Clang 和 Python。旧版结果见[阶段 0](../archive/kernel/baseline.md)。SDK 分开构建旧示例和 world，避免新示例的 serde 特性改变旧 Wasm 工件摘要。

```sh
cargo build --locked --bin wgss-plugin
rustup target add wasm32v1-none
sh sdk/build.sh
HOST=target/debug/wgss-plugin
python3 -B sdk/world/test_replay.py "$HOST"
LAB=$(mktemp -d)
for file in sdk/dist/world-*.wgss-plugin; do
  "$HOST" install "$LAB" "$file"
done
"$HOST" replay "$LAB" sdk/world/log.json > "$LAB/direct.json"
"$HOST" replay "$LAB" sdk/world/log.json 2 > "$LAB/batches.json"
"$HOST" replay "$LAB" sdk/world/log.json 1 restore > "$LAB/restored.json"
python3 sdk/world/compare.py "$LAB/direct.json" "$LAB/batches.json"
python3 sdk/world/compare.py "$LAB/direct.json" "$LAB/restored.json"
```

也可以从验证页导入五个包，仅启用 world 模块，先勾选 production 再勾选 warehouse，其他三个不参加更新排序。空配置开局。按 [输入日志](../../sdk/world/log.json) 的 frames 数组逐组发送命令，每组结束推进一步，空组只推进。用 queries 中的消息检查当前状态。

## 数据归属与时序

- 生产方 world.production 每步最多接受一次 produce。州编号 0–9，按编号除以 3 的余数分给 A、B、C。每州生产 1 份粮食和随机 0 或 1 份布，使用该模块的随机流。
- world.warehouse 提供 world.stock v1，独占库存写入权。收齐步首队列后先入库，再按 A、B、C 的固定顺序结算。该优先级仅供测试，会让排在后面的国家吃亏。实际下单者取自事件来源，载荷只含两种数量。仓库只在两者都够时一次扣减整单。
- 三个消费模块各自持有已消费量、未完成订单和最近收到的只读库存副本。buy 只允许按可见库存提交一笔未完成订单。成功入队不代表已经获批。越界、空单或重复下单立即 Rejected，不生成事件。已入队但结算时缺货的订单在统一回执内标记 insufficient，不另发事件。
- 所有数量均为无符号整数，顺序为粮食、布。仓库有业务输入时只发布一次 settled，含结算结果与更新后的库存副本。下次 step 才投递，空闲时不反复发旧回执。查询前后的快照必须一致。

| 步 | 步前输入 | 本步结束的可观察结果 |
| --- | --- | --- |
| 1 | produce，种子 42 | 仓库共有 10 粮、4 布。消费方仍看到零库存 |
| 2 | 无 | 三个消费方收到相同视图，各国粮食产量为 4、3、3 |
| 3 | B 申请 7 粮，A 申请 7 粮，C 申请 1 布 | A、C 获批，B 缺货。仓库余 3 粮、3 布。消费方等待回执 |
| 4 | 无 | A 已消费 7 粮，C 已消费 1 布，B 为零。无待投递事件 |

每步开始只取一次队列，按序号投递后依次更新生产和仓库。每个输入事件、每个接收者和每次更新各占一个工作单位。样例上限为每步 64 单位、队列 32 项、单载荷 4096 字节，另受 Wasm 执行策略约束。步骤成功返回后记录提交快照。Fault 停止运行，尚无全局事务回滚。

## 回放与排错

日志格式 1 记录组合、包版本、种子、预算、更新顺序、逐步命令和查询。replay 输出原始操作内容、初始摘要、每步命令结果、查询视图、队列长度和摘要。分段模式在段间从已提交快照重建会话。restore 另在每步命令入队后、事件投递前执行 JSON 序列化恢复并核对快照。

摘要采用对象键递归排序、数组保序的紧凑 JSON 和 SHA-256。全局覆盖完整快照，包括服务绑定、模块工件身份、随机流、下一序号和队列。分模块摘要覆盖导出状态、对应随机流和该模块发出的待投递事件。compare.py 报告首次差异的步和模块，只有全局差异时标明会话或队列。它用于定位差异，不能据此断定根因。日志使用本地可信输入，复现要保留原包，摘要不能恢复丢失的代码。

自动测试还会反转安装和下单顺序、加入重复订单、制造第二种商品不足的整单拒绝，并把 A 的订单改为 6 份以验证差异定位。只对相同环境、相同工件的回放做一致性判断。跨平台、故障时恢复到完整检查点和存档迁移仍需后续验证。
