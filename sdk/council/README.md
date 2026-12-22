# 仓库外制作模式、界面与组合

解压 WGSS-Mode-SDK.zip，在含 rust-toolchain.toml 的目录执行以下命令。需要 rustup、Rust 1.93.1 和 Python 3.10 以上。首次编译需要下载 Rust 依赖。

```sh
rustup target add wasm32v1-none
python3 sdk/council/build.py
```

在客户端的插件管理页导入 sdk/dist 中的三个包。使用纯客户端时，先将 WGSS-Collections.zip 解压，从 atlas/v4/packages 导入 islands、islands-opening、world、calendar、population，再从 economy/v4/packages 导入 atlas-economy。使用标准版可直接复用这些包。按 [data/collection.json](data/collection.json) 核对版本。只将历法加入更新顺序。无需安装官方模式、地图展示和 Classic。

选择「双星协约」和「协约签署簿」。点击「邀请签署」，aurora 签署后保存。退出并读档，此时应轮到 dusk。再次点击后出现「协约生效」，按钮消失。世界可继续推进，模式拒绝后续签署和调税。

## 从示例改起

- [mode.json](mode.json) 把 sign 命令绑定到 game.mode v1。模式只读 scenario.ownership v1 的 countries 数组，按原有顺序处理 1 到 256 个唯一的非空国家 ID。模式只保存已签数，不记录无界历史。替换剧本时同时选择兼容的地图和数据服务。
- [examples/council.rs](examples/council.rs) 用 authorize 检查宿主传入的身份和目标服务，用 command 检查国家与签署次序。report 向 UI 返回 countries、signed、next 和 won。终局仍然要在模式内拒绝命令。
- [data/ui.layout.json](data/ui.layout.json) 绑定 game.mode，表格显示名单，按钮从 mode.next 取标量构造命令。用 when 切换操作和结局。界面没有面板依赖，也不保存签署进度。
- 分发自己的作品前，修改三个清单的 id 和 name，同步修改组合里的版本引用。改动包内容需提升该包版本。使用其他模式时从新局替换模式与界面，旧档请保留原版本和摘要。移除这三个包不会改变其他组合。
- 可用 wgss-plugin check 文件路径检查单包，再在客户端预检整套组合。更详细的包规则见[组合协议](../../docs/composition.md)和[资源契约](../../docs/plugin-resources.md)。两份说明均包含在 SDK 内。附带的源码链接指向对应版本的 GitHub 文件，离线构建无需打开这些链接。
