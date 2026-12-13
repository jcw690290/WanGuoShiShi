# Wasm 插件快速入门 · 0.2 试验版

已有新版验证客户端的玩家直接导入打好的包。只有制作包时才需要安装对应编译器。原浏览器单机游戏保持原样。请仅使用可信来源的试验包，内容摘要不验证发布者身份。

## 在原生验证页运行

1. 启动新版 WGSS Kernel Lab。开发者可在仓库根目录运行 `npm ci` 和 `npm run lab`，先安装 Tauri 2 系统依赖。
2. 在“导入本地插件包”依次选择 **counter-rust.wgss-plugin 或 counter-c.wgss-plugin 之一** 和 observer.wgss-plugin。计数器两个实现故意使用相同 ID 与版本，不可在同一安装目录互相覆盖。
3. 勾选 fixture.counter、example.counter、example.observer。保留空配置，点击“新建会话”。观察者同时订阅内置计数器与外部计数器。下方内建计数器有自己的数值。
4. 用默认消息点击“发送命令”。返回值中的 sample 是 64 位十进制字符串。此时点击“保存”“关闭”“读取”。把消息改为下方查询，点击“发送查询”，结果应为 null。推进一步再查询，应收到 seq 和 step 均为字符串 1、value 为 7 的记录。

```json
{"module_id":"example.observer","name":"summary","schema":1,"payload":{}}
```

## 构建与一致性测试

下列命令在源码仓库根目录执行。Linux 实测工具为 rustc/cargo 1.93.1、Clang 和 wasm-ld 19.1.7、Python 3。将 clang-19 和 wasm-ld-19 放入 PATH。已安装 Wasm 目标后可仅运行 `sh sdk/build-rust.sh` 构建 Rust 工件。根工作区的普通测试不要求这些 guest 工具。

```sh
cargo build --locked --bin wgss-plugin
rustup target add wasm32v1-none
sh sdk/build.sh
python3 sdk/verify.py target/debug/wgss-plugin
```

宿主只构建一次。生成包在 sdk/dist 下。verify.py 在独立临时目录分别运行两种语言工件，按 vectors.json 比对结果，并检查冲突、旧版本选择、错误包及恢复行为。也可以单独执行以下命令。

```sh
LAB=$(mktemp -d)
target/debug/wgss-plugin check sdk/dist/counter-rust.wgss-plugin
target/debug/wgss-plugin install "$LAB" sdk/dist/counter-rust.wgss-plugin
target/debug/wgss-plugin install "$LAB" sdk/dist/observer.wgss-plugin
target/debug/wgss-plugin list "$LAB"
target/debug/wgss-plugin demo "$LAB"
```

demo 只用于提供的对照样例，使用固定种子 42。要运行自定义 ID，请从原生页选择具体版本并使用消息输入框。CLI 安装目录与原生页面的应用目录分开。

## 制作自己的包

复制 counter-rust 或 counter-c 及 counter.json，修改 ID、版本、消息和状态声明。Rust 模板通过 wgss_guest::plugin! 导出入口，使用 applied、read、reject、fault 和 random。C 模板包含 c/wgss.h，通过 WGSS_PLUGIN 封装四个导出，使用 FIELD、unsigned_field、PUT 和 number 读取字段、写入固定 JSON 和整数。C 头文件针对宿主已经检查的紧凑 JSON 与 ASCII 键，未封装任意业务字符串转义。Rust 的分配器与 C 的输入输出缓冲仅在单次调用中有效。

参考 build.sh 的编译参数，使用以下方式将清单与产物打包，再执行 check。pack.py 只打包原始字节，不替代校验。相同版本的清单或代码只要任一字节改变，就需要更换版本。

```sh
python3 sdk/pack.py my-manifest.json my-code.wasm my.wgss-plugin
target/debug/wgss-plugin check my.wgss-plugin
```

## 样例业务接口

- example.counter 的 add 命令接收 `{"amount":7}`。只接受正 u32 且累计值不溢出。先抽一个随机数，再检查参数，专门测试拒绝后随机流恢复。成功发布 changed，载荷与 value 查询及持久状态相同，均为 `{"value":7}` 结构。查询参数为 `{}`。
- example.observer 的 summary 查询返回最后一次 changed 的值、序号和处理步骤。未收到时为 null。命令、查询、事件和状态 schema 均为 1。字段约束见 messages.schema.json，各定义用 $defs 名称引用，十进制字符串还要检查 u64 上界。
- 样例只展示计数与事件。旧游戏未向外部插件开放玩法、地图、存档或 UI 权限。
