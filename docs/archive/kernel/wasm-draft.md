# 万国史诗 Wasm 插件开发规范

> 历史资料，仅用于复查当时的设计、环境和结果。现行说明见[文档索引](../../README.md)。

版本：v0.2-draft.1
日期：2026-12-13
状态：设计草案，待实现和双语言验收后冻结
适用对象：游戏宿主开发者、插件 SDK 开发者、第三方逻辑插件作者

## 1. 结论与当前状态

万国史诗应同时交付 Wasm 插件运行时、公开开发规范、语言 SDK、示例和一致性测试。不同语言可以参与开发；兼容性由编译产物是否符合本规范决定。

本草案以 PR #115 的 `c9182db1dadcdcca0a686761e0d679a333a0acb8` 为核查基线。该版本已有 Rust `Module`、`Context`、消息、步骤、随机流与快照契约，但尚未实现本文的外部 Wasm 插件安装、ABI、SDK 或验收工具。[P1][P2]

本文件是新增设计，不覆盖历史 v0.1.1 内核规范。用户已经选定 Wasm；本文据此把“后续可支持外部代码插件”细化为下一阶段方案。文中的“必须”表示实现完成后应满足的约束，不表示目前已经具备。

### 1.1 首版目标

- 作者使用受支持语言和 SDK，生成 `plugin.wasm`，连同清单打成插件包。
- 玩家取得已经编译的插件包，导入游戏、选择插件组合，然后创建或恢复会话；玩家不需要安装 Rust、C 编译器，也不需要重新编译游戏。
- 同一会话可以组合内置 Rust 模块和外部 Wasm 模块，沿用既有命令、查询、事件、步骤与快照语义。
- 第一批 SDK 与实测验收目标为 **Rust 和 C**。其他语言接入同一协议，无需把语言名称写入内核白名单。
- 首版实现逻辑插件；新增界面、完整旧游戏迁移、在线市场、自动更新、运行中替换插件均不属于本次接口承诺。

Wasm 本身不授予修改游戏的任意能力。插件能操作哪些系统，仍由游戏实际公开的命令、事件和状态所有权契约决定。

### 1.2 四个交付层

| 层 | 负责内容 | 不应承担的内容 |
|---|---|---|
| 内核 | 会话顺序、声明检查、事件队列、随机流、失败状态、快照 | 识别 Rust/C 源码、实现各语言编译器 |
| Wasm 适配器 | 装载、ABI、执行限额、宿主能力、显式插件状态 | 绕过内核直接修改其他模块状态 |
| 语言 SDK | 序列化、缓冲区、导入导出封装、开发模板 | 自行改变宿主的业务协议 |
| 游戏业务 API | 财政、人口、外交等实际公开的交互规则 | 假定安装 Wasm 后所有旧代码自动成为公共接口 |

## 2. 多语言支持政策

下表是支持计划，不是已通过测试的兼容清单。

| 语言 | 首版定位 | 接入条件 |
|---|---|---|
| Rust | 参考 SDK、示例和持续验收目标 | 生成受限 Core Wasm；使用 SDK 提供的分配器、JSON 和导出封装 |
| C | 第二套参考 SDK、示例和持续验收目标 | Clang/wasm-ld freestanding 构建；适配线性内存与 JSON；不依赖操作系统函数 |
| C++ | 可适配，暂不保证完整标准库生态 | 标量 ABI 边界；处理 C++ 运行库、异常、构造与分配器；不传递 C++ 对象 |
| AssemblyScript | 后续适配候选 | 适配其内存管理、初始化和默认导入；不能把普通 TypeScript 项目原样当作插件 |
| TinyGo | 后续适配候选 | 验证目标、运行库初始化、导入集合、内存与 JSON 支持 |
| 标准 Go | 暂不纳入首版保证 | 官方 WASI reactor 路线不能直接用于本文的无 WASI 宿主 |
| Python、JavaScript | 后续语言运行时方案 | 需要额外的解释器或编译工具链及 ABI 适配；不能直接安装 `.py` 或 `.js` 源文件 |

Rust 的 `wasm32v1-none` 提供 `core`、`alloc`，不提供 `std`，适合作为受限目标的起点；`wasm32-unknown-unknown` 的默认特性随工具链变化，必须验证最终工件。[S1][S2] LLVM 链接器支持明确入口和导出，可用于 C 参考实现。[S3] AssemblyScript 是 TypeScript 的变体；TinyGo 和标准 Go 的初始化、目标与运行环境需分别处理。[S4][S5][S6]

以下产物不可仅凭 `.wasm` 后缀判定兼容：

- 依赖 JavaScript glue 的 wasm-bindgen 产物；[S7]
- 需要 WASI imports 的程序；
- WebAssembly Component Model 组件；其装载格式和接口体系与本文 Core Wasm ABI 不同；[S8]
- 内嵌 Python/JavaScript 运行时的 Wasm；这类方案存在，但还需适配，不能视为自动支持。[S9][S10]

**公布某语言“正式支持”的条件：** 有固定工具链版本、可用 SDK、可复现构建示例，并通过第 14 节同一套测试。只有理论编译路径时，应标记为“可适配”。

## 3. 版本与执行格式

### 3.1 版本字段互相独立

| 字段 | 含义 | 本草案候选值 |
|---|---|---|
| 文档版本 | 设计文档修订 | `v0.2-draft.1` |
| `package_format` | 安装包与清单格式 | `1` |
| `kernel_api` | 现有模块逻辑契约 | `1` |
| `wasm_abi` | Wasm 函数与线性内存协议 | `1` |
| `profile` | 允许的 Wasm 特性集合 | `wgss-core32-v1` |
| `version` | 插件实现版本 | 作者发布的精确版本 |
| `state_schema` | 插件持久状态格式 | 作者维护的正整数 |
| `execution_policy` | 会影响结果的运行时与资源策略兼容标识 | 实现验收后确定 |

清单的 `kernel_api: 1` 表示沿用原逻辑契约，不表示原有仅支持静态模块的客户端已经能加载该包。客户端必须另外实现 `package_format`、`wasm_abi` 和执行 profile。

### 3.2 首版候选 profile

采用 **Core Wasm32 + 明确导入白名单 + UTF-8 JSON 消息**。候选引擎为 wasmi；实际版本、配置、依赖锁文件和构建目标在实施时固定。[S11]

候选 `wgss-core32-v1` 仅允许 Core 1.0 所包含的功能，包括 mutable globals；未明确允许的后续提案一律拒绝。实现时把该集合映射为固定版本解析器与引擎的显式配置，并校验最终 Wasm 工件。具体要求：

- 恰好一个由模块自身定义、非共享的 wasm32 线性内存，导出为 `memory`；初始和最大内存均有界。
- 仅允许第 6 节的函数导入；不接受 imported memory、table 或 global。
- 不接入 WASI、文件、网络、系统时间、进程、线程或浏览器 DOM。
- 不启用 memory64、multi-memory、SIMD、线程、Wasm GC、异常处理等额外提案；内部表、函数和数据段也有上限。
- 拒绝 Wasm start section。宿主不自动调用 `_start`、`_initialize` 或其他未约定的启动导出。
- 语言运行库如需初始化，应由 SDK 在约定的入口内部完成，并计入同一调用预算。

Wasm start section 会在实例化时执行；拒绝它使“查看列表、安装校验”可以保持不运行插件代码。实例化仍有内存、表和数据段初始化成本。[S12]

此 feature mask 必须用 Rust、C 的实际工件验收后冻结；不得因为编译器升级而悄悄扩大。需要扩展时定义新 profile 或发布明确的兼容性修订。

## 4. 插件包与清单

### 4.1 包格式

候选扩展名：`.wgss-plugin`，容器为 ZIP。格式 1 只包含根目录中的两个常规文件：

| 路径 | 内容 |
|---|---|
| `manifest.json` | UTF-8 JSON 清单，无 BOM、无重复键 |
| `plugin.wasm` | 符合指定 profile 与 ABI 的 Core Wasm 模块 |

README、源码、许可证说明可以随作者发布页或源码仓库提供。若要放进安装包，须在后续包格式中明确其范围，不能静默接受任意附加文件。

### 4.2 完整清单示例

以下是计数器示例的拟定清单；不是可安装的现成插件。

```json
{
  "package_format": 1,
  "id": "example.counter",
  "name": "计数器示例",
  "version": "1.0.0",
  "kernel_api": 1,
  "wasm_abi": 1,
  "profile": "wgss-core32-v1",
  "state_schema": 1,
  "entry": "plugin.wasm",
  "requires": [],
  "commands": [{"name": "add", "schema": 1}],
  "queries": [{"name": "value", "schema": 1}],
  "publishes": [{"name": "changed", "schema": 1}],
  "subscribes": [],
  "updates": false,
  "capabilities": []
}
```

字段规则：

- `id` 是稳定、区分大小写的 ASCII 标识，使用小写字母、数字、点、下划线和连字符，1–128 字节，首字符为字母，点分段不得为空（例如 `a..b`、`a.` 非法）。显示名称不充当身份。
- `version` 采用 SemVer 字符串；首版按原始字符串精确匹配，不支持版本范围和自动选择最高版本。
- `state_schema`、消息 `schema` 为正 `u32`。修改消息结构需增加该消息 schema，修改持久格式需增加 state_schema。
- `requires` 的元素为 `{"id":"other.module","version":"1.0.0"}`；依赖初始化顺序由内核验证，步骤执行顺序仍由 Profile 的 `update_order` 明确指定。
- `commands`、`queries`、`publishes` 的元素为 `name/schema`；`subscribes` 的元素为 `module_id/name/schema`。
- `updates: true` 表示提供 `on_step`；声明不等于宿主自动替作者决定更新顺序。
- `capabilities` 首版只允许字符串 `random`。请求该能力才能导入随机函数；未导入时可以为空。其他能力名称拒绝。
- commands/queries/publishes 各自按 name 唯一，不能在同类列表中同时声明同名不同 schema；subscribes 按 module_id + name 唯一；requires 按 id 唯一；capabilities 按能力字符串唯一。ID、消息名称、声明数量、清单整体均受资源策略限制；未知顶层字段拒绝，扩展通过格式版本管理。
- 插件 ID 不得占用宿主保留的内置 ID；具体保留列表由发布版本提供。

包的清单是唯一声明来源。列表展示与依赖解析读取清单，不实例化插件来询问自己的身份。

### 4.3 安装与启用

安装器按顺序执行：有界读取 → 校验 ZIP 条目 → 校验清单 → 校验 Wasm 结构和导入导出 → 计算内容摘要 → 原子提交安装记录。

必须拒绝绝对路径、`..`、反斜线变体、符号链接、重复条目、加密条目以及压缩/解压大小超限。验证失败不留下半安装目录，不运行 guest 代码。

可以保留依赖尚未满足的包，但应显示缺失依赖，且禁止启用。创建会话前检查精确依赖版本、声明冲突、更新顺序和 profile 支持；只有通过后才实例化所选插件。

新建会话请求按 ID 指定精确版本，同一会话每个 ID 只能启用一个版本。宿主先将选择解析为固定内容摘要，再构造 Profile 和模块实例。存在多个已安装版本而请求未指定时，返回歧义错误，不自动选择最新版。Profile.config 的 ID → 配置不承担版本选择，宿主装配请求应另行携带版本清单。

分别记录 `manifest_sha256`（清单原始字节）与 `wasm_sha256`（实际执行的 Wasm 原始字节）。ZIP 重新压缩不改变这两个身份；清单重新排版会改变前者。摘要用于内容身份，不认证作者身份。

同一 `id + version` 的同一内容允许幂等导入；不同内容拒绝覆盖，作者应发布新版本。正在运行的会话固定其版本和摘要；安装新版本不会替换活动会话。卸载活动会话引用的版本应阻止或延后处理。

## 5. Wasm ABI

本节是拟定的**跨语言二进制调用协议**。插件开发者通常通过 SDK 使用它，无需每天手写缓冲区代码。

### 5.1 导出集合

| 名称 | Wasm 类型 | 用途 |
|---|---|---|
| `memory` | wasm32 memory | 请求和响应字节所在内存 |
| `wgss_alloc` | `(i32) -> i32` | 输入为字节数，输出为可写内存偏移；`0` 表示失败 |
| `wgss_call` | `(i32, i32) -> i32` | 输入为请求偏移与长度；返回 `0` 表示已生成响应，其他值为 ABI 故障 |
| `wgss_response_ptr` | `() -> i32` | 上次成功调用的响应偏移 |
| `wgss_response_len` | `() -> i32` | 上次成功调用的响应字节数 |

共一个内存导出、四个函数导出。ABI 版本由清单声明，不额外执行函数读取版本。额外导出可以存在，但宿主不调用，也不据此赋予能力。

### 5.2 每次逻辑回调创建新实例

宿主可以缓存按摘要验证、编译后的 Module，但每次 init、command、query、on_event、on_step 或校验回调都创建新的 Instance/Store。一次逻辑回调仅执行一次 `wgss_call`。

宿主调用流程：

1. 为整个回调设置执行、内存和宿主调用限额，创建实例。
2. 在禁止 RNG 的分配阶段调用 `wgss_alloc(request_len)`。
3. 校验偏移范围，把完整请求写入 guest memory。
4. 在业务阶段调用一次 `wgss_call(ptr, len)`。
5. 若返回 `0`，关闭 RNG 权限，再依次调用两个响应 getter。
6. 最后一次 guest 调用结束后，重新取得 memory 视图，校验范围，复制响应到宿主。
7. 销毁 Instance/Store，解析并校验响应，再按第 8 节提交。

指针和长度按 `u32` 位模式解释。范围检查采用 `ptr <= memory_size && len <= memory_size - ptr`，避免溢出。输入和响应均按字节计数，不带 C 字符串终止符。

不得持有 guest memory 切片跨越另一次 guest 调用；内存可能增长。响应长度必须非零且不超限。所有请求、响应缓冲区只活到本次实例销毁，指针不得保存到下次调用。

**ABI 1 不导出 free。** guest 可以在自身内存中管理分配；宿主复制响应后销毁整个 Store，不用 Rust/C 的分配器释放对方内存。输入与输出允许复用同一段 guest 内存，宿主始终保有自己的原始请求和状态。

alloc、call 和两个 getter 共用一份回调 fuel，不能逐函数重新补满。任一函数陷阱、耗尽燃料、返回非法偏移或无法解析的响应，均为 Fault。

如果未来复用带状态的实例，必须重新论证释放、隐藏状态、查询纯度和恢复行为，不能在 ABI 1 下静默改变本文语义。

## 6. 宿主能力

首版唯一允许的函数导入为：

```text
module: wgss_host_v1
name:   random_u64
type:   () -> i64
```

`i64` 返回值是随机结果的 64 位位模式，SDK 按 `u64` 解释；写入 JSON 时使用十进制字符串。随机源使用内核已有的每模块随机流，不创建时间种子或语言默认随机流。

| 阶段 | RNG 是否允许 |
|---|---|
| init、command、on_event、on_step 的 `wgss_call` 内 | 有声明且未超限时允许 |
| query、validate_event、validate_state | 禁止 |
| 实例化、alloc、响应 getter | 禁止 |

非法随机调用必须在消费随机流之前记录不可忽略的 Fault 并中止，不能返回一个可由 guest 忽略的假随机数。每次调用次数另设上限。

步骤编号、配置、消息和状态通过请求传入。事件与 notes 通过响应返回，适配器完成检查后调用已有的 `Context.publish/note`。guest 不获得 Session、其他模块内存或递归调用 dispatch/query/step/save 的能力。

## 7. JSON 线协议

### 7.1 通用编码

- UTF-8，无 BOM，拒绝非法编码和重复键。封套字段必须符合所在操作的 schema；未知封套字段拒绝。
- payload、config、state、result 的业务字段由各业务 schema 定义；宿主不自动解释它们为游戏指令。
- ABI 1 的 JSON number 只承载 `-(2^53-1)` 至 `2^53-1` 的整数。更大整数与需要精确表示的小数采用按业务 schema 约定的字符串或定点整数；不得依赖浮点 JSON 的跨语言舍入行为。
- `step`、事件 `seq` 和随机 `u64` 使用无多余前导零的十进制字符串。`step: null` 表示该操作不提供步骤上下文。
- JSON 对象键顺序不是业务语义；需要顺序的列表使用数组，序列化需要确定的排序策略。
- 整体字节数、深度、节点数、字符串长度、数组长度受策略限制。完整 ABI 请求的限制与内核单条 message payload 的限制分开。

这一整数规则约束 Wasm 边界，不自动改变全部内置 Rust 模块的 JSON 协议。内置模块向 Wasm 插件发送的数据也必须满足它，否则适配器给出协议故障。

### 7.2 请求封套

所有请求均含以下字段，不适用字段为 `null`：

```json
{
  "abi": 1,
  "op": "command",
  "module_id": "example.counter",
  "step": "0",
  "config": {},
  "state": {"value": 0},
  "message": {
    "module_id": "example.counter",
    "name": "add",
    "schema": 1,
    "payload": {"amount": 7}
  },
  "event": null
}
```

外层 `module_id` 是被调用插件的 ID。command/query 的 message.module_id 是接收者；on_event 内的 event.message.module_id 是发布者，不能混用。

on_event 使用 `event: {"seq":"1","message":{...}}`，顶层 message 为 null。validate_event 使用顶层 message，event 为 null。

### 7.3 操作与生命周期

| `op` | state/config/step | 允许成功输出 | 对应内核接口 |
|---|---|---|---|
| `init` | state=null；配置；step="0" | next_state、result=null、events、notes | Module.init |
| `command` | 当前状态、配置、ctx.step() | next_state、result、events、notes | Module.command |
| `query` | 当前状态、配置；step=null | result | Module.query |
| `on_event` | 当前状态、配置、当前尝试步骤 | next_state、result=null、events、notes | Module.on_event |
| `on_step` | 当前状态、配置、当前尝试步骤 | next_state、result=null、events、notes | Module.on_step |
| `validate_event` | state/config/step 全为 null | result=null | Module.validate_event |
| `validate_state` | 候选新状态或待恢复状态、配置；step=null | result=null | 提交前校验及 Module.restore 内部使用 |

当前 Module.query 没有 Context 参数，所以规范不承诺查询时能读取当前会话步骤。需要的业务时间应作为显式状态管理，或将来通过版本化接口扩展。[P1]

“每次新实例”不等于每次执行游戏 init。业务 init 只随 Module.init 调用；之后的回调直接接收当前显式状态。SDK 内部的分配器/语言运行库初始化与业务 init 必须分开。

validate_event 是发布者对自己声明的事件做结构校验，应只依赖事件内容、schema 和编译进插件的固定规则。作为 Wasm 子协议限制，它不得依赖瞬时状态、用户配置、当前步骤或随机数；同一事件需要在发布和恢复 pending 队列时得到一致结论。“国家现在是否存在”等实时条件属于事件处理逻辑，不属于这种结构校验。

适配器的 export 直接序列化已持有的状态，不调用 Wasm。stop 释放宿主资源，不运行额外的 guest 退出回调。

## 8. 响应、提交和失败语义

### 8.1 改变状态的成功响应

```json
{
  "status": "applied",
  "next_state": {"value": 7},
  "result": {"value": 7},
  "events": [
    {"name": "changed", "schema": 1, "payload": {"value": 7}}
  ],
  "notes": []
}
```

next_state 为完整的新持久状态，不是补丁。插件应完整校验请求，再计算候选状态。guest 在自身临时内存中的修改不会直接改变宿主权威状态。

### 8.2 只读成功响应

```json
{"status": "applied", "result": {"value": 7}}
```

query、validate_event、validate_state 不允许 next_state、events 或 notes 字段；校验操作的 result 必须为 null。非法字段属于 Fault，不静默忽略。

### 8.3 正常拒绝与故障

```json
{"status": "rejected", "reason": "amount 必须为正整数"}
```

```json
{"status": "fault", "reason": "插件状态不满足内部约束"}
```

Rejected 仅允许 command/query 使用，不能携带状态或 effects；init、event、step 和两种校验失败使用 Fault。reason 长度受限，不把无限日志当错误返回。

`wgss_call` 的非零返回码表示 ABI 故障；业务 Rejected 必须通过返回码 0 加有效 JSON 表示。

### 8.4 提交顺序

适配器先检查完整响应、next_state、结果、事件声明/schema/payload、数量与 notes 限额。对 init、command、on_event、on_step 的每个成功响应，还必须使用同一配置对 next_state 执行只读 validate_state；失败为 Fault，且在发布事件或替换状态之前发生。这次校验使用新实例，计入当前操作累计预算；validate_state 自身不产生 next_state，也不再递归调用校验。事件来源由宿主填写，顺序号由内核分配；guest 不能指定另一个模块为来源。

对成功的修改响应，适配器按数组顺序发布事件，再写入 notes，最后替换自己的权威状态。发布失败返回 Fault；内核还会调用发布者 validate_event。不得在返回 Rejected 前提交候选状态。

当前内核会在 Rejected 时恢复该调用消费的随机流、pending 增量、事件序号与 notes；因此命令抽取随机数后拒绝，也必须与未执行该命令的后续模拟结果一致。[P2]

Fault 沿用原会话失败语义：停止后续命令、查询、步骤和有效存档；通过上一次有效快照恢复。没有跨模块事务回滚承诺。发布中途失败、发布后事件校验失败或后续模块失败，不能宣传为所有既有修改已自动撤销。[P2]

Applied 表示本次处理器成功；本次产生的事件仍待内核下一步骤投递，不表示所有订阅者已经完成处理。

## 9. 显式状态与存档兼容

### 9.1 唯一持久状态

权威插件状态保存在适配器的 JSON 值中。guest 每次获得副本并返回 next_state。线性内存、全局变量、表、语言运行时堆、缓存均随本次实例销毁。

开发者必须把影响后续行为的数据写入显式状态。只修改 guest global 而不返回状态，下次回调不保留这一修改。

### 9.2 Wasm 状态封套

现有快照已保存模块 version/state_schema，以及 Profile、步骤、随机流、pending 事件与 next_event_seq。适配器在模块不透明 state 字段内增加自己的封套，无需让内核理解 Wasm 内存布局。[P1][P3]

封套字段示意如下；摘要占位符不是有效值，实际必须为 64 位小写十六进制字符串。

```json
{
  "adapter": "wgss.wasm",
  "adapter_api": 1,
  "wasm_abi": 1,
  "profile": "wgss-core32-v1",
  "execution_policy": "待验收后固定的兼容策略标识",
  "manifest_sha256": "<64 个十六进制字符>",
  "wasm_sha256": "<64 个十六进制字符>",
  "state": {"value": 7}
}
```

宿主在调用 Session::restore、执行任何候选插件 init 之前，先检查插件 ID、精确实现版本、state_schema、两个摘要、ABI/profile/执行策略；不能把摘要校验全部推迟到适配器 restore。随后在候选会话中运行只读 validate_state；它接收保存状态和已由 init 缓存的保存配置，step 为 null。成功后原样采用保存状态，不能偷偷补默认字段或自动迁移。

当前候选恢复路径会先创建并 init，再导入状态，最后恢复快照随机流与事件队列。适配器必须沿用此语义：init 的临时状态被保存状态替代，init 的随机与事件不能泄漏到成功恢复后的继续运行。[P3]

缺包、摘要不符、状态非法或 pending 校验失败，均拒绝候选恢复，保留原活动会话。升级插件不会自动使旧存档兼容；旧包应保留，迁移机制另行设计。

同版本不同内容禁止悄悄替代。引擎或限额变化若会改变行为，也需要兼容策略变更或有证据的等价验证。

## 10. 确定性与资源限制

### 10.1 确定性约定

- 只使用内核提供的随机流；禁止读取系统时间作为业务输入。
- 相同包、配置、种子、输入序列和执行策略，应得到相同的业务状态、事件顺序与查询结果。
- 不以无序容器的迭代顺序决定事件、随机抽取或状态变更；需要顺序时显式排序。
- 跨语言共享消息 schema，明确整数范围、溢出处理和字符串规范；不要依赖某语言默认溢出或浮点行为。
- 跨平台确定性需要在支持的平台上验收；采用 Wasm 不等于已经证明全部数值与资源边界一致。

### 10.2 限额必须分别覆盖

| 范围 | 必须限制的项目 |
|---|---|
| 安装包 | 压缩与解压总量、清单/代码大小、条目数 |
| 模块结构 | 函数、表、数据段、初始内存、最大内存、验证复杂度 |
| Guest 执行 | 单回调 fuel、调用栈、RNG 调用次数、表增长和 memory.grow |
| 宿主解析 | 请求/响应/config/state 大小、JSON 深度和节点数 |
| 业务输出 | 事件数量、payload 大小、notes 数量与文本长度 |
| 整个操作 | 一次 dispatch/query/单个逻辑 step，或一次 create/restore 中全部 Wasm 回调和校验的累计执行预算 |

具体数值应集中在版本化执行策略中，经 Rust/C 工件、大状态、大量小事件及目标设备压测后确定。**本草案不把未经测量的内存或 fuel 数字写成正式容量承诺。** 发布前必须填齐全部数值及超限错误，不能保留“无限”。

guest fuel 不等于毫秒，也不自动覆盖模块验证、编译、JSON 解析、宿主复制与日志。guest 线性内存上限不等于整个进程内存上限。运行时支持限制手段，宿主仍需限制上述输入和累计工作。[S11][S13]

同一会话的适配器共享宿主设置的操作预算，query/validate_event 也必须扣费；没有活动预算范围时禁止执行。单回调最多分配“回调上限与操作剩余额度的较小值”，结束或陷阱后都结算耗费。Rejected 恢复模拟副作用，但不返还已经花掉的计算预算。此预算只计量 Wasm 执行，不能宣称自动限制全部原生模块成本。

累计预算按单次 Session.step() 重置；UI 的 step(count) 只是循环推进多个独立受限的逻辑步，并另设 count 上限。不能因为用户选择一次推进十步而非点击十次，就改变每步的可用 fuel。UI 如需中止长批次，应在已完成的步骤之间停止并返回实际完成数，不宣称中途回滚。

每次回调新实例避免隐藏 VM 状态进入恢复难题，但会产生实例化、运行库初始化和全量 JSON 复制成本。编译后的 Module 可缓存；性能必须实际测量。大世界状态、每步很多事件可能需要后续分区、批处理或新 ABI，不能提前认定首版已满足任何规模。

## 11. 与现有代码的接入要求

本节给运行时实现者，不要求普通插件作者理解内部 Rust 细节。

1. 将只接受静态字符串和切片的 Manifest 表示改成可拥有的 String/Vec 等形式，保持逻辑字段语义；不得用无限 Box::leak 模拟外部清单生命周期。[P1]
2. 建立元数据目录和按选择实例化的 resolver。列举可用插件、依赖检查不能先构造所有插件。
3. 将 Wasm 引擎、包验证、ABI 和状态封套放在独立适配层；通过 Module 接口接入，保持内核不依赖插件语言。
4. 扩展创建会话入口，接收明确的插件选择及配置，替代只选择固定 fixture 的演示入口。
5. 为 dispatch/query/step 及恢复候选设置完整操作的预算范围，包含适配器隐式触发的事件/状态校验；实例创建和列表操作分开。
6. 第一项实现探针验证 wasmi 的当前版本能否以局部 Store 承载借用的 Context，并用零捕获宿主函数访问它。不得用未经证明的裸指针或生命周期扩展绕过约束。[S14]
7. 资源策略、实际编译工具链与所有支持目标写入发布记录。替换运行时不能只改依赖名而跳过兼容验收。

第 6 项属于依据公开 API 类型约束提出的方案，尚未编译验证。若遇到约束，应在适配器边界重新设计并更新草案，不能声称某引擎已经无缝接好。

## 12. 首批示例与作者流程

### 12.1 作者流程

1. 选择已验收的语言模板与固定工具链。
2. 声明 ID、版本、命令/查询/事件、依赖、状态格式和能力。
3. 用 SDK 实现 init、声明的处理器，以及对应事件和状态校验。
4. 编译为指定 profile 的 Core Wasm。
5. 运行格式、ABI、导入和行为一致性校验。
6. 打包 manifest.json 与 plugin.wasm，发布包和兼容信息。
7. 在已经构建完成的客户端中安装，进行新会话与存档恢复测试。

工具命令名称、Cargo 包名和 C 头文件名称待 SDK 实现时发布。本草案不提供看似可用、实际尚不存在的安装命令。

### 12.2 Rust 与 C 对照示例

两种语言分别实现相同的 counter 业务：init 为 0；add 正整数后发布 changed；查询返回 value；非法 add 拒绝；保存并恢复后继续加数。另设随机与订阅者示例，验证 RNG 回滚及下一步骤事件投递。

跨语言对照使用相同逻辑 ID、配置、种子和操作序列，在各自隔离的测试目录中运行，比较业务 state、result、事件及 RNG 后续结果。**不能要求两个不同语言工件的完整快照逐字节相同**，因为代码摘要本来就不同。

同一工件的重复运行、存档恢复和跨平台测试，则保留摘要并比较完整兼容状态。

## 13. 同步交付的文档和工具

| 交付物 | 必须回答的问题 | 当前状态 |
|---|---|---|
| 本开发规范 | 包、ABI、权限、状态、错误和版本如何约定 | 本草案已编写，待实施校准 |
| 作者快速入门 | 如何构建、校验、打包、安装第一个插件 | 待随 SDK 实现 |
| Rust SDK 与模板 | 如何只写 Rust 业务逻辑 | 待实现与测试 |
| C SDK 与模板 | 第二种语言如何使用同一协议 | 待实现与测试 |
| 消息/状态 schema 与测试向量 | 数据范围和错误案例是否一致 | 待机器化 |
| 包与 ABI 校验器 | 产物为何不兼容，在哪个步骤失败 | 待实现 |
| 生命周期/恢复/限额测试 | 安装和运行是否满足契约 | 待实现 |
| 游戏业务 API 目录 | 真实可用的命令、事件、含义和示例 | 随对应业务模块逐项公开 |
| 兼容矩阵与发布记录 | 哪种 SDK、编译器、平台已经通过 | 验收后填充 |

公开 SDK 应封装缓冲区和序列化。普通作者主要实现处理器和状态 schema；运行时维护者才需要直接维护第 5 节 ABI。

## 14. 完成标准

以下全部为**待实施验收项**，不是现有 CI 已通过的结果。

- [ ] 已发布客户端可以安装在其构建之后才生成的插件包，无需重新编译客户端。
- [ ] Rust 与 C 两个真实编译工件通过同一套加载、消息、事件、错误和存档测试。
- [ ] 安装、列表和依赖预检查不运行 guest；start section、未知 imports、错误函数类型、错误 ABI/profile 在执行前拒绝。
- [ ] 内置与 Wasm 模块共用消息声明与事件队列；新发布事件按现有下一步骤规则投递。
- [ ] 命令调用 RNG 后 Rejected，业务状态、pending、序号和后续随机结果与对照组一致。
- [ ] 查询或校验尝试 RNG 时，未消费随机流即报 Fault；返回 next_state/events/notes 同样拒绝。
- [ ] 每个候选新状态先通过 validate_state 再提交；非法状态不能先保存成功再在恢复时才被发现。
- [ ] 只修改 guest global 的结果不跨回调保留；业务 init 不被每次回调重复执行。
- [ ] alloc、call、getter 的无限循环受同一回调 fuel 限制；累计预算覆盖事件验证和多个插件。
- [ ] 非法/溢出指针、内存增长、超深 JSON、重复键、超大响应和事件洪泛均有明确限额与结果。
- [ ] 含 pending 事件的存档恢复后继续执行一致；validate_event 不依赖恢复时的瞬时状态。
- [ ] 缺包、同版本不同摘要、错误 schema、非法状态或执行策略不兼容时，候选恢复失败且原会话保留。
- [ ] 中途发布失败和其他 Fault 停止会话，不错误声称完成事务回滚或生成有效故障存档。
- [ ] 安装失败清理临时内容；同版本冲突不覆盖；安装新版不修改活动会话引用。
- [ ] 所有发布限额均已填写；大状态、大量事件和目标设备数据有记录。
- [ ] 对计划发布的每个平台分别验证编译、加载、调用和恢复；未测试的平台不列为正式支持。
- [ ] SDK 版本、工具链、运行时版本与 profile 固定后，才将本文从 draft 标记为正式规范。

## 15. 实施顺序

先做借用 Context 的最小引擎探针和一个 Rust counter，再完成统一 ABI/显式状态/拒绝语义；用 C counter 验证接口不依赖 Rust 私有布局。随后接入安装目录、插件选择与恢复身份，补齐资源和错误测试，最后发布快速入门与 SDK 兼容矩阵。

运行时与规范可以同步迭代，但对外发布应以“两个语言工件实际运行通过”作为多语言承诺的依据。核心能力由稳定的消息与状态契约决定，内核自身不需要因为支持更多源语言而不断增加业务代码。

## 参考资料

检索日期：2026-12-13。外部资料用于验证技术事实；本文的包格式、ABI、权限、状态和支持计划是万国史诗的拟定设计，不是 WebAssembly 标准自动提供的功能。

- [P1] 当前 kernel-api：[固定提交源码](https://github.com/jcw690290/WanGuoShiShi/blob/c9182db1dadcdcca0a686761e0d679a333a0acb8/crates/kernel-api/src/lib.rs)。
- [P2] 当前执行与失败语义：[固定提交源码](https://github.com/jcw690290/WanGuoShiShi/blob/c9182db1dadcdcca0a686761e0d679a333a0acb8/crates/kernel/src/lib.rs)。
- [P3] 当前快照恢复：[固定提交源码](https://github.com/jcw690290/WanGuoShiShi/blob/c9182db1dadcdcca0a686761e0d679a333a0acb8/crates/kernel/src/snapshot.rs)。
- [S1] Rust：[wasm32v1-none](https://doc.rust-lang.org/rustc/platform-support/wasm32v1-none.html)。
- [S2] Rust：[wasm32-unknown-unknown](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html)。
- [S3] LLVM：[WebAssembly lld port](https://lld.llvm.org/WebAssembly.html)。
- [S4] AssemblyScript：[Concepts](https://www.assemblyscript.org/concepts.html)。
- [S5] TinyGo：[Important Build Options](https://tinygo.org/docs/reference/usage/important-options/)。
- [S6] Go：[Extensible Wasm Applications with Go](https://go.dev/blog/wasmexport)。
- [S7] wasm-bindgen：[官方文档](https://wasm-bindgen.github.io/wasm-bindgen/)。
- [S8] Component Model：[Components](https://component-model.bytecodealliance.org/design/components.html)。
- [S9] CPython：[WASI 构建说明](https://github.com/python/cpython/blob/main/Platforms/WASI/README.md)。
- [S10] Javy：[JavaScript to WebAssembly toolchain](https://github.com/bytecodealliance/javy)。
- [S11] wasmi：[官方 API 文档](https://docs.rs/wasmi/latest/wasmi/)。
- [S12] WebAssembly：[Core specification — Modules](https://webassembly.github.io/spec/core/syntax/modules.html)。
- [S13] wasmi：[Config](https://docs.rs/wasmi/latest/wasmi/struct.Config.html)、[StoreLimitsBuilder](https://docs.rs/wasmi/latest/wasmi/struct.StoreLimitsBuilder.html)。
- [S14] wasmi：[IntoFunc](https://docs.rs/wasmi/latest/wasmi/trait.IntoFunc.html)、[Store](https://docs.rs/wasmi/latest/wasmi/struct.Store.html)、[Caller](https://docs.rs/wasmi/latest/wasmi/struct.Caller.html)。
