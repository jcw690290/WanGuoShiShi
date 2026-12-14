# 王国史诗

从 **1913 年 1 月 1 日** 开始，选择 47 个国家之一，在 660 个州组成的世界里执政。你决定发展哪些产业、如何治理领土、与谁结盟。其余国家由规则 AI 控制。

| 我想做什么 | 从哪里开始 |
| --- | --- |
| 玩一局完整战役 | [启动浏览器单机版](#开始游戏) |
| 安装插件，运行第一个示例 | [玩家插件指南](docs/plugins.md) |
| 自己写一个插件 | [Rust / C 开发指南](sdk/README.md) · [带界面的独立模板（开发版）](https://github.com/jcw690290/WangGuoShiShi/blob/7e7a1206e07dd0c330045b4257c93763960cb9f9/sdk/education/README.md) |
| 了解内核进度 | [路线图](docs/kernel/roadmap.md) · [实测与迁移判断（开发版）](https://github.com/jcw690290/WangGuoShiShi/blob/7e7a1206e07dd0c330045b4257c93763960cb9f9/docs/kernel/scale.md) |

**浏览器版目前不加载插件。** 插件在独立桌面程序 **WGSS Kernel Lab** 中运行。两个程序分别存档，插件示例不会改动你的 1913 战役。

## 开始游戏

安装 [Node.js](https://nodejs.org/) 22.18 或更高版本。下载并解压仓库源码，在包含 `package.json` 的目录打开终端，首次运行以下命令。

```sh
npm ci
npm run dev
```

打开 [localhost:5173](http://localhost:5173)，游玩期间保持终端运行。下次启动只需运行 `npm run dev`。

1. **选国。** 初次游玩可以选择「新手模式」。自由开局请选择「新游戏」→「剧本模式」，设置国家、难度和终局年份。角色扮演模式尚未开放。
2. **查看局势。** 开局暂停。点选州查看详情，用滚轮或双指缩放地图。建议先推进一周，观察人口、产业和财政的变化。
3. **保存进度。** 在「政务」中选择手动档槽。下次从主菜单点击「继续游戏」恢复最近的有效存档。战役保存在当前浏览器的 IndexedDB 中，切换浏览器或清除站点数据会影响读档。

### 关于 1913 剧本

[地图数据](resources/1913-map.json) 指定了 650 个州的开局归属，另有 10 个未分配州。在未分配州启动领土项目需要资金、接壤州或航程内港口的行政支持，还要满足治理法律。**付款后项目才开始，州的归属不会立即改变。**

默认终局为 1936 年，可设为 1914–9999 年。人口、产业、法律和科技采用试玩平衡数据。仓库保留 1820 剧本数据和回归测试，已有 1820 存档请用原版本继续游玩。

[机制与试玩记录](MECHANICS.md) · [地图署名与许可](resources/MAP-LICENSE.md)

## 试用插件

Kernel Lab 可导入本地 `.wgss-plugin` 包，选择模块和版本，再新建会话。主分支提供计数器、观察者和库存示例。开发版另有教育和奖学金面板，需配套的客户端与插件包。

- **已有客户端和插件包**　直接按[玩家插件指南](docs/plugins.md)操作。
- **从源码启动客户端**　安装 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/) 和 Rust，按 [工具链配置](rust-toolchain.toml)准备环境。在仓库根目录执行过 `npm ci` 后运行 `npm run lab`。示例包需[单独构建](docs/plugins.md#从源码准备示例包)。

## 开发与验证

| 任务 | 入口 |
| --- | --- |
| 浏览器游戏测试与构建 | `npm test`、`npm run build` |
| 运行内置模块，无需桌面环境 | `cargo run --locked -p wgss-kernel-lab` |
| 制作插件、声明服务、打包校验 | [SDK 指南](sdk/README.md) · [Wasm 接口与限制](docs/kernel/wasm.md) |
| 开发版 · 添加双语面板、订阅其他插件事件 | [教育与奖学金示例](https://github.com/jcw690290/WangGuoShiShi/blob/7e7a1206e07dd0c330045b4257c93763960cb9f9/sdk/education/README.md) |
| 开发版 · 验证多插件结算、回放和旧档升级 | [微型世界](https://github.com/jcw690290/WangGuoShiShi/blob/7e7a1206e07dd0c330045b4257c93763960cb9f9/docs/kernel/settlement.md) · [存档恢复与迁移](https://github.com/jcw690290/WangGuoShiShi/blob/7e7a1206e07dd0c330045b4257c93763960cb9f9/docs/kernel/recovery.md) |
| 复现持续集成检查 | [Kernel CI](.github/workflows/kernel-ci.yml) |
