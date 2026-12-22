# 历史资料

这些文档保留原版本的命令、硬件条件和测试结论。复现时先核对文档里的提交、包版本和策略。当前开发请从[文档索引](../README.md)进入。

| 资料 | 适用场景 |
| --- | --- |
| [Rust 内核 v0.1](kernel/kernel-v0.1.md) | 查看早期内置计数器与观察者的 IPC 记录及 K01–K14 验收表 |
| [Wasm 设计草案](kernel/wasm-draft.md) · [实施记录](kernel/wasm-draft1.md) | 比对最初的 ABI、Rust/C 工件和当时的宿主限制 |
| [阶段 0 基线](kernel/baseline.md) | 找回固定输入、工具链与待投递事件向量 |
| [阶段 5 规模演练](kernel/scale.md) | 复查分区超预算和布局调整结果。当前限额见[执行规范](../kernel/wasm.md) |
| [经济验收记录](economy/ACCEPTANCE.md) · [性能复测](economy/PERFORMANCE.md) | 对照 0.2.0 旧经济包和六州试验的测量条件 |

还需运行旧版时，可查阅 [Atlas 3.1](../../official%20plugins/atlas/legacy-3.1.md)、[全图经济 0.2](../../official%20plugins/economy/ATLAS.md) 和 [SDK 兼容性样例](../../sdk/legacy-official/README.md)。
