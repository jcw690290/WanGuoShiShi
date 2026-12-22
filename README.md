# 万国史诗 · Epic of the World

[文档索引](docs/README.md) · [下载安装包](https://github.com/jcw690290/WanGuoShiShi/releases) · [Windows 桌面启动](docs/launch.md#windows-桌面客户端) · [Android 客户端](docs/launch.md#android-原生客户端) · [各端启动与排错](docs/launch.md)

这里开发《万国史诗》的 Rust 模拟内核、Wasm 玩法插件、SDK 和 Tauri 桌面客户端。主菜单提供新游戏、插件、设置和存档。开发者可在「设置」中打开 Kernel Lab。新版还没有完整的 1913 战役。

**想玩原版？** 前往 [WangGuoShiShi-Legacy](https://github.com/jcw690290/WangGuoShiShi-Legacy) 获取浏览器单机版、剧本、地图和存档说明。两个版本独立运行，存档不通用。

## 启动桌面客户端

有发布版时，从 [GitHub Releases](https://github.com/jcw690290/WanGuoShiShi/releases) 下载 Windows x64 安装包或 Android 8.0 及以上的 ARM APK。标准版随附官方组合，Windows 纯版可按[玩家指南](docs/plugins.md)导入所需插件。

### 从源码运行

安装 Node.js 22.18 或更高版本、rustup 和 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)。项目的 [Rust 工具链](rust-toolchain.toml) 由 rustup 选择。在仓库根目录运行以下命令。

```sh
npm ci
npm run lab
```

`npm run dev` 也会启动桌面客户端。仅在浏览器中打开构建产物时会看到启动提示，无法创建原生会话。

## 官方基础插件

标准版在「新游戏」中选择地球 1913 或双星群岛 1820，分别可玩国家战略或领导人扮演。默认组合是地球国家战略，含州经济。领导人模式增加人物和任职规则。两种模式复用地图、开局、历法、世界、人口和经济。详见[组合与替换](docs/composition.md)。

## 试用插件

「插件」里可以切换游戏界面、启用地图展示、调整模拟组合、导入或卸载本地包。模拟组合变更在下次开局生效，游戏界面可单独替换。游戏内可保存到三个槽位。

- [玩家指南](docs/plugins.md)介绍本地导入、模块组合、存读档和故障恢复。已有插件包时可直接导入。
- [给学校拨款](docs/kernel-lab.md#给学校拨款)演示两个独立插件如何协作。只有源码时先[构建示例包](docs/kernel-lab.md#从源码准备示例包)。
- 编写新玩法前请阅读[插件设计指南](docs/plugin-design.md)、[内核路线图](docs/kernel/roadmap.md)和[内核总览](docs/kernel/README.md)。

## 开发与验证

| 任务 | 入口 |
| --- | --- |
| 桌面前端测试与静态构建 | `npm test`、`npm run build` |
| 运行内置模块，无需桌面环境 | `cargo run --locked -p wgss-kernel-lab` |
| 在仓库外制作模式和界面 | [双星协约模板](sdk/council/README.md) · [组合协议](docs/composition.md) |
| 制作插件、声明服务、打包校验 | [SDK 指南](sdk/README.md) · [Wasm 接口与限制](docs/kernel/wasm.md) |
| 添加双语面板、订阅其他插件事件 | [教育与奖学金示例](sdk/education/README.md) |
| 验证多插件结算、回放和旧档升级 | [微型世界](docs/kernel/settlement.md) · [存档恢复与迁移](docs/kernel/recovery.md) |
| 复现持续集成检查 | [Kernel CI](.github/workflows/kernel-ci.yml) |
