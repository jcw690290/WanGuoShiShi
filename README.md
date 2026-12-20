# 万国史诗 · Epic of the World

[下载安装包](https://github.com/jcw690290/WanGuoShiShi/releases) · [Windows 桌面启动](docs/launch.md#windows-桌面客户端) · [Android 客户端](docs/launch.md#android-原生客户端) · [各端启动与排错](docs/launch.md)

这里开发《万国史诗》的 Rust 模拟内核、Wasm 玩法插件、SDK 和 Tauri 桌面客户端。主菜单提供新游戏、插件、设置和存档。开发者可在「设置」中打开 Kernel Lab。新版还没有完整的 1913 战役。

**想玩原版？** 前往 [WangGuoShiShi-Legacy](https://github.com/jcw690290/WangGuoShiShi-Legacy) 获取浏览器单机版、剧本、地图和存档说明。两个版本独立运行，存档不通用。

## 启动桌面客户端

有发布版时，从 [GitHub Releases](https://github.com/jcw690290/WanGuoShiShi/releases) 下载 Windows x64 安装包或 Android 8.0 及以上的 ARM APK。打开客户端后按[玩家指南](docs/plugins.md)导入插件。

### 从源码运行

安装 Node.js 22.18 或更高版本、rustup 和 [Tauri 2 系统依赖](https://v2.tauri.app/start/prerequisites/)。项目的 [Rust 工具链](rust-toolchain.toml) 由 rustup 选择。在仓库根目录运行以下命令。

```sh
npm ci
npm run lab
```

`npm run dev` 也会启动桌面客户端。仅在浏览器中打开构建产物时会看到启动提示，无法创建原生会话。

## 官方基础插件

点击「新游戏」和「开始游戏」，从 1913 年的 660 州地图开始。点选地区可查看行政州的人口、劳动力和五种商品产出，也可以调整归属。若该州有所属国，还能查看国库、粮食库存和缺口，调整该国的销售税率（0% 至 50%）。人口沿用 Demo 参数。地图和开局分别由两个纯数据包提供，详见[地图与插件说明](official%20plugins/atlas/README.md)。

新局默认启用 1913 经济插件。要关闭经济模拟，在「插件」中取消选择 `official.economy.1913` 后开新局。读档会沿用原有组合，旧档不会自动加入经济插件。


## 试用插件

首次启动默认选中八个模拟与数据插件，并配套独立的 [Classic 界面插件](official%20plugins/classic/README.md)。「插件」里可以[按分类筛选](docs/plugins.md#按分类选择插件)、切换游戏界面、调整组合或导入本地包。游戏内可保存到三个槽位，返回主菜单后可继续当前游戏。

- [玩家指南](docs/plugins.md)介绍本地导入、模块组合、存读档和故障恢复。已有插件包时可直接导入。
- [给学校拨款](docs/plugins.md#给学校拨款)演示两个独立插件如何协作。只有源码时先[构建示例包](docs/plugins.md#从源码准备示例包)。
- 编写新玩法前请阅读[插件设计指南](docs/plugin-design.md)、[内核路线图](docs/kernel/roadmap.md)和[规模测试](docs/kernel/scale.md)。

## 开发与验证

| 任务 | 入口 |
| --- | --- |
| 桌面前端测试与静态构建 | `npm test`、`npm run build` |
| 运行内置模块，无需桌面环境 | `cargo run --locked -p wgss-kernel-lab` |
| 制作插件、声明服务、打包校验 | [SDK 指南](sdk/README.md) · [Wasm 接口与限制](docs/kernel/wasm.md) |
| 添加双语面板、订阅其他插件事件 | [教育与奖学金示例](sdk/education/README.md) |
| 验证多插件结算、回放和旧档升级 | [微型世界](docs/kernel/settlement.md) · [存档恢复与迁移](docs/kernel/recovery.md) |
| 复现持续集成检查 | [Kernel CI](.github/workflows/kernel-ci.yml) |
