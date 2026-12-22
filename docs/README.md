# 文档索引

## 玩游戏和管理插件

| 想完成的事 | 从这里开始 |
| --- | --- |
| 选择 Windows 版本、安装 Android 或启动浏览器原版 | [安装与启动](launch.md) |
| 导入组合、切换界面、找回旧档或修复坏包 | [玩家插件指南](plugins.md) |
| 试玩国家战略或领导人，核对任职和失权 | [游戏模式](../official%20plugins/modes/README.md) |
| 了解地图、人口、税率与月结 | [Atlas](../official%20plugins/atlas/README.md) · [区域经济](../official%20plugins/economy/README.md) |
| 自定义界面与图层 | [Classic](../official%20plugins/classic/README.md) · [展示协议](composition.md#展示操作与交互控件) |

## 制作或验证插件

- **第一次制作模式和界面**　从[双星协约](../sdk/council/README.md)开始。用公开 SDK 在仓库外编译，再按[组合协议](composition.md)替换模式、界面或数据服务。
- **添加玩法**　先确定[数据归属和服务契约](plugin-design.md)，再查 [SDK 构建与打包](../sdk/README.md)和[资源权限](plugin-resources.md)。
- **验证交互**　[Kernel Lab 实验指南](kernel-lab.md)涵盖计数器、教育和奖学金。[库存结算](kernel/settlement.md)演示固定输入回放，[两国六州](../official%20plugins/economy/experiment.md)演示订单和市场。
- **维护宿主**　查阅[内核总览](kernel/README.md)、[Wasm 执行规范](kernel/wasm.md)、[恢复与迁移](kernel/recovery.md)及[成熟路线图](kernel/roadmap.md)。接手当前分支先看[开发交接](handoff.md)。

## 设计与历史

[经济机制改革第三版](design/经济机制改革第三版.md)记录设计取舍和后续设想。[历史资料索引](archive/README.md)收录旧协议、性能对照与验收记录。恢复旧版组合请查[官方插件兼容表](../official%20plugins/README.md#旧版兼容包)。
