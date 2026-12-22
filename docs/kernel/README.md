# 模拟内核与桌面宿主

内核负责按确定顺序执行模块、传递事件和恢复状态。国家、人物、地图、日期和结算规则由插件提供。开发玩法从[公开 SDK](../../sdk/README.md)开始。要复现早期内置计数器的验收结果，请看 [v0.1 记录](../archive/kernel/kernel-v0.1.md)。

## 代码入口

| 层次 | 代码与职责 |
| --- | --- |
| 模块契约 | [kernel-api](../../crates/kernel-api/src/lib.rs) 定义模块、消息、配置、快照和诊断类型 |
| 调度与恢复 | [kernel](../../crates/kernel/src/lib.rs) 校验装配、管理随机流、执行逻辑步和[恢复快照](../../crates/kernel/src/snapshot.rs) |
| 插件装配 | [wasm](../../crates/wasm/src/lib.rs) 校验安装包、解析资源与服务、执行授权和预算检查。详见[执行规范](wasm.md) |
| 平台与会话 | [Tauri 宿主](../../src-tauri/src/lib.rs) 串行处理 IPC、切换正式局和实验局、读写存档 |
| 界面 | [启动器](../../src/kernel-lab/main.tsx) 管理安装和组合。[游戏界面](../../src/kernel-lab/GameUI.tsx) 根据插件声明加载视图、展示和控制器 |
| 复验工具 | [kernel-lab](../../tools/kernel-lab/) 提供命令行、回放和检查点工具。内建 Rust 夹具用于 CLI 和冒烟测试，正常客户端从插件目录装配 |

## 从开局到读档

1. **选包**　`list_modules` 返回可用包和当前会话摘要。客户端读取组合预设，以 `versions`、`config`、`updateOrder`、`providers`、`game` 组装[开局请求](../../src/kernel-lab/collections.ts)。`config` 为每个选定模块提供配置，未定制时填 `{}`。更新顺序只包含声明了逐步更新的模块。
2. **预检**　`validate_session` 创建候选并返回摘要。正式新局要求恰好一个模式。客户端试载界面后调用 `create_session`，宿主重新核对文件，成功才替换会话。实验台允许无模式组合。
3. **交互**　`query` 和 `ui_report` 只读。`dispatch` 和带操作的 `panel_call` 经过模式授权及目标模块校验。消息结果分为 `Applied`、`Rejected`、`Fault`。拒绝后可继续，故障时保留诊断并停止会话。查看错误后再决定是否重试，避免重复提交。
4. **推进**　`step` 每次接受 1–1024 步，每步独立提交。先按事件序号投递上一批事件，同一事件的订阅者按模块 ID 排序，再按 `update_order` 更新。当前步发布的事件要等下一步。默认队列上限 256，单载荷 4096 字节，每步最多 1024 个工作单位。时间换算由历法和界面决定。
5. **恢复**　存档包含原组合、版本和内容身份、配置、服务绑定、更新顺序、模块状态、随机流、待投递事件与下一序号。界面偏好单独保存。恢复校验失败会保留当前会话。参见[故障处理与副本迁移](recovery.md)。

`select_lab` 在两个独立会话间切换。`save_session`、`load_session` 的 `index` 为 1–3，缺省为 1。正式局使用 `session.json`、`session-2.json`、`session-3.json`。实验台使用 `lab.json`，可用 `importLegacy: true` 读取正式第一格副本。`close_session` 仅关闭当前活动会话。见[会话和文件名实现](../../src-tauri/src/sessions.rs)。

## 分层验证

在仓库根目录使用固定的 [Rust 工具链](../../rust-toolchain.toml)。根工作区不含 Tauri，以下检查可独立运行。

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --locked -p wgss-kernel-lab
```

前端使用 Node.js 24。原生宿主另有 `src-tauri/Cargo.lock`。先安装 [Tauri 系统依赖](https://v2.tauri.app/start/prerequisites/)，Linux 需要 GTK 3 和 WebKitGTK 4.1 开发库。

```sh
npm ci
npm test
npm run build
npm run lab:build
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

在有显示服务的 Linux 环境运行 `WGSS_SMOKE=1 cargo run --locked --manifest-path src-tauri/Cargo.toml` 可启动调试宿主的基础 IPC 检查。观察 `IPC smoke true` 和成功退出码。完整的六次界面回放、独立 SDK 组合、无官方目录构建与纯宿主验收需要 [Kernel CI](../../.github/workflows/kernel-ci.yml) 配置的测试包和环境。Windows、Android 的构建与真机验证分别记录。

[逐步回放](settlement.md) · [开发者实验台](../kernel-lab.md) · [下一阶段验收](roadmap.md) · [历史基线](../archive/README.md)
