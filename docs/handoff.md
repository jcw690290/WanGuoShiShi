# 开发交接

这是一份当前交接，不是发布日志。保留接手下一轮需要的信息；已过时的内容替换掉，详细历史见 Git 和 PR。

## 当前交接 · v0.2.0 发布

- **位置**　`release/v0.2.0` 基于 main 的 `b3a5887`，纳入 #130 的文档合并提交 `ef783d1`。标签 `v0.2.0` 同步 Tauri、宿主和前端版本。插件、协议和存档版本保持不变。
- **入口**　[文档索引](README.md)按任务导航。正式局看[玩家指南](plugins.md)，单模块和原始命令看 [Kernel Lab](kernel-lab.md)。[历史资料](archive/README.md)保留原版本、测试环境和限制，经济[设计稿](design/经济机制改革第三版.md)与[当前规则](../official%20plugins/economy/README.md)分开。
- **兼容**　[组合预设](../official%20plugins/README.md) 1.1.0 配套世界与地图 4.1.0、地图展示 1.1.0。旧档必须保留原包及其内容，禁止以新内容覆盖同版本。实验台和正式局共用插件目录及下次开局配置。实验台可读第一格副本，保存只写 `lab.json`。[迁移演练](kernel/recovery.md)在副本上执行。
- **功能验证**　#129 的 660 州回放完成 14,610 步和 120 次月结，恢复成功。`86a925c` 修正 `select_lab` 的返回类型。旧版经济包重建后 Wasm 字节可能不同，CI 保留随附包并对原包与副本分别验证。两者均通过 1,462 步整年回放，Linux Tauri 单元测试通过。完整 IPC 与各平台打包结果见 [Kernel CI](https://github.com/jcw690290/WanGuoShiShi/actions/runs/51090722218) 和[安装包工作流](https://github.com/jcw690290/WanGuoShiShi/actions/runs/51090722357)。
- **文档验证**　仓库和独立 SDK 的本地链接、JSON 示例、六个发行文件名均已核对。按安装表在四个空目录分别导入组合，均通过首次月结及恢复。计数器、教育与奖学金、双星协约、六组命令行回放、前端 7 个测试文件和生产构建通过。命令见 #130。
- **发布验证**　#129 的 Kernel CI、Windows 双版本和 Android 测试构建均通过。正式签名及发布状态见 [v0.2.0 工作流](https://github.com/jcw690290/WanGuoShiShi/actions/workflows/client-release.yml?query=branch%3Av0.2.0) 和 [Release](https://github.com/jcw690290/WanGuoShiShi/releases/tag/v0.2.0)。
- **下一步**　将发布分支的版本和文档同步回主线。Windows 安装与升级、Android 触摸和后台恢复、设备渲染性能仍需实机验证。

## 更新时保留这几项

- 改了什么；改动在哪个分支、提交或 PR。
- 哪些决定会影响后续工作，为什么这样做。
- 实际跑过哪些检查、结果如何；哪些没跑，哪些仍被卡住。
- 接手后最先做什么。未完成、未推送和未验证分别标明，不当成已交付。
