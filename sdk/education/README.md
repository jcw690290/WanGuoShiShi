# 插件作者实验 · 从拨款到奖学金

在支持 decision 插槽的 Kernel Lab 里导入 world 的五个包以及 education 和 scholarship。取消其它模块，按 production、warehouse、education 的顺序勾选有更新的模块，三个买方和 scholarship 只收事件，保留空配置和默认提供者，新建会话。

1. 在命令框发送 `{"module_id":"world.production","name":"produce","schema":1,"payload":{}}`。
2. 在「公共教育」面板拨款 20，剩余 80。再拨 99 应提示经费不足。右侧语言按钮切换中英文。
3. 推进到第 30 步，教育模块从 world.stock v1 获取的最近一次粮食库存为 10。本月入学人数为拨款除以二取整，上限为供餐容量。粮食只作为容量指标，不实际扣粮。测试资金池初始 100，独立于正式游戏财政。
4. 此时保存、关闭、读取，推进一步。奖学金模块订阅 school.education v1 的 enrolled 事件，每四名学生获得一个名额，应显示 2。禁用奖学金新建会话，只剩教育面板。每 30 步刷新月度指标。
5. 对照命令 `{"module_id":"school.education","name":"fund","schema":1,"payload":{"amount":20}}` 与查询 `{"module_id":"school.education","name":"report","schema":1,"payload":{}}`。自动测试用同一命令模拟 AI，核对完整快照。

## 独立制作

在空目录中放置 rust-toolchain.toml、pack.py、rust/ 和 education/，后两者为 SDK 库与本示例。用 rustup 安装 Rust 1.93.1 及 wasm32v1-none 目标，并准备 Python 3。在该目录运行 `sh education/build.sh`，两个包写入 dist/。主仓库运行 `sh sdk/education/external.sh` 可在临时目录复现。构建脚本只需要 SDK，不读取内核和客户端源码。

模仿 scholarship.json 和 examples/scholarship.rs 修改自己的 ID、显示名、服务和逻辑。若更换示例文件名，同时修改 Cargo.toml 与 build.sh。重新打包前提高包版本。保留已有包供旧档使用。用 `wgss-plugin check FILE` 验证，再导入已有宿主。

## 面板契约

- 仅有清单和 Wasm 两个文件。声明 capabilities 中的 panel 并同时提供 panel 对象。没有 JS、HTML、外部文件或远程资源。UI 是宿主渲染的文本和表单。
- 每个启用模块最多贡献一个 decision 面板，以模块 ID 为命名空间。同 ID 的不同版本只能选其一，同 ID 同版本不同内容禁止覆盖。metrics 使用本模块查询返回的数字字段，1–8 个，键为小写字母和下划线。文本由 zh 和 en 组成，各不超过 120 字节。
- query 必须是自身已声明的 schema 1 查询，入参为空对象。action 可省略。action.command 只能指向自身已声明的 schema 1 命令，固定入参为 amount 正整数。title、field、label、success 和 errors 分别提供标题、字段名、按钮、成功通知和拒绝码翻译。
- panel_call 从活动会话查找声明，宿主选择实际目标、操作和载荷。只读面板不能发起命令。订阅在组合装配时核对来源、服务和消息版本。面板不获得底层 IPC 权限。开发者的原始消息框仍可调试各模块公开命令。
- 缺少必需提供者时先核对组合和接口版本。invalid panel action 通常表示命令未声明或版本不符。组件仅显示数字，缺少对应字段时显示破折号。宿主不保证第三方模块的业务正确性。
