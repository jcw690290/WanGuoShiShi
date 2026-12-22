# 阶段 0 · 可复现基线

> 历史资料，仅用于复查当时的设计、环境和结果。现行说明见[文档索引](../../README.md)。

2026-12-13 以 [051153e](https://github.com/jcw690290/WanGuoShiShi/commit/051153e) 固定运行代码。该提交仅在 f5f4bb6 上增加路线图和导航。原有 Linux Tauri IPC 的证据见 [主分支 CI](https://github.com/jcw690290/WanGuoShiShi/actions/runs/49135474466)。新增服务链路以当前 PR 的 CI 为准。

## 复现

在本分支根目录使用 Rust 1.93.1、wasm32v1-none、Clang/LLD 19.1.7、Python 3 和 Node 24，保留各锁文件。旧提交没有新增的基准脚本及测试，重测旧实现时将对应文件复制到同一路径。

```sh
cargo test --workspace --locked
cargo build --locked --bin wgss-plugin
rustup target add wasm32v1-none
sh sdk/build.sh
python3 sdk/verify.py target/debug/wgss-plugin
npm ci
npm test
npm run build
npm run lab:build
```

真实 IPC 还需 Linux 桌面依赖，见 [工作流](../../../.github/workflows/kernel-ci.yml)。仅构建验证页不算 IPC 通过。

## 固定输入与判据

- Rust 原基线 16 项通过。新增 [v1 固定快照](../../../tools/kernel-lab/tests/pending-v1.json) 取自原实现。种子 42，内建计数器加 7 后、第一次投递前保存。恢复后初始无观察记录，第一步收到一次值 7，第二步确认，连续十步与不中断会话逐步比较。格式 1 不包含服务字段。
- 外部包采用 wasmi-2.0.6-core32-draft1。Rust 与 C 分目录各配同一观察者，校验 [随机流与事件向量](../../../sdk/vectors.json)。原版两种实现均通过。恢复必须匹配包版本、原始清单及代码摘要、策略、API 和状态版本。下表为本次 ZIP 文件 SHA-256，仅用于辨识工件，重新压缩可能改变 ZIP 摘要。

| 工件 | SHA-256 |
| --- | --- |
| counter-rust | 08a8d03aa3a79203bc5e7e9f2a6017b151a0fe9061fcadb85022cf30e33b7ca5 |
| counter-c | 8fe6c8c5c3c1dbdf1f1e3c6bf0c41c1d4ac8d3004c451711b2f45aba24222267 |
| observer | fc566e97f962c427766e5a10bc368a1a4c494d28e678806aa5bace399300a226 |

## 旧版模拟负载与建议预算

在 [Legacy](https://github.com/jcw690290/WangGuoShiShi-Legacy) 仓库根目录运行 `node tools/kernel-lab/baseline.mjs`。[脚本](https://github.com/jcw690290/WangGuoShiShi-Legacy/blob/4b2200f36381f3d79f04ec3333f2a541c0b19700/tools/kernel-lab/baseline.mjs) 用 Node 直接运行 1913 引擎，47 国、660 州，标准难度、种子 1913、country_30。第 14 天通过 JSON 和 parseSave 恢复一次，另做三轮不中断的 28 天日步进。比较 1 月 29 日的 JSON 状态，递归排序对象键，保留数组顺序。任何一轮不一致即失败。CI 记录耗时，不用共享机器的瞬时速度判定通过。

本次参考机为 Debian 13 x86-64，Xeon Platinum 8573C，容器配额 4 核、16 GiB，Node 24.22.3。有并行编译和测试负载。三轮分别 6328、5924、8894 ms，84 步 P95 为 1869 ms，进程峰值 RSS 689000 KiB。四轮终态 SHA-256 均为 `7f6a8cb7e7f933671904181dcd90cc4b12a1e48cc94db8b3c3f559a2b0a88678`。计时只含日步进，峰值内存包括读档与摘要计算。

暂取 Linux x86-64、4 核、16 GiB 为首轮参考配置。建议阶段 5 的同等负载在独占参考机、release 构建下三轮中位数至少每秒 4 个模拟日，单步 P95 不高于 2 秒，模拟进程峰值不超过 1 GiB。逐步一致性必须通过。另测一年长跑、真实界面和存读档，分别报告。产品最低设备和最高倍速尚待确定，这些预算只用于首轮比较。Windows 和 Android 设备未在此基线中验证。
