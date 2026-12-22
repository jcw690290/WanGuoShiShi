# Kernel Lab 实验指南

通过「设置 → 开发者工具」打开 Kernel Lab。这里适合测试单个模块、输入原始消息，或运行没有游戏模式的旧组合。试玩正式组合请看[玩家指南](plugins.md)。

## 创建实验局

1. 点击「导入本地插件包」，逐个导入 `.wgss-plugin`。也可以先在主菜单的「插件」页批量导入。实验台和正式局共用已安装的插件。
2. 点击「清空选择」，按示例顺序勾选模块和版本。展开模块查看清单和缺少的依赖。只有声明逐步更新的模块才出现在更新顺序中。
3. 「配置」按模块 ID 填写，「服务提供者」按服务名填写。默认都用 `{}`。同一服务有多个候选时，指定提供者，例如 `{"inventory":"stock.b"}`。参见[库存服务实验](../sdk/README.md#服务绑定与库存实验)。
4. 保存当前实验进度，再点「新建会话」。用「命令与查询」输入 JSON。命令会经过当前模式授权，查询只读。看到拒绝时先查返回原因。

**切换会话**　进入实验台会挂起正式局，返回主菜单会挂起实验局。两局共用下次开局的选择与配置。回到「新游戏」后可重新选择预设，恢复它推荐的包和配置。

**存档**　「保存实验局」写入 `lab.json`，再次保存会覆盖它。「读取实验局」从这个文件恢复。「读取第一格副本」能把旧的 `session.json` 载入实验局，后续实验保存仍只写 `lab.json`。读取会替换当前实验进度。故障后用上次保存的有效文件恢复。早期依赖内建测试模块的旧档需要配套的历史宿主。

## 第一次试玩 · 计数器与观察者

没有成品包时，先看[源码构建步骤](#从源码准备示例包)。

1. 导入 `counter-rust.wgss-plugin` 和 `observer-standalone.wgss-plugin`。也可用 `counter-c.wgss-plugin` 代替 Rust 版。两个计数器的 ID 和版本相同，只装一个。
2. 点击「清空选择」，只勾选 `example.counter` 1.0.0 和 `example.observer` 1.1.0。配置和服务提供者都保留 `{}`，点击「新建会话」。
3. 在「命令与查询」中输入以下消息，点击一次「发送命令」，给外部计数器加 7。

   ```json
   {"module_id":"example.counter","name":"add","schema":1,"payload":{"amount":7}}
   ```

4. 换成下面的消息，点击「发送查询」。这时结果中的 `Applied` 为 `null`。可以先保存实验局，关闭后再读回。点击「推进一步」后再次查询，应看到 `seq` 和 `step` 均为字符串 `"1"`，`value` 为 7。观察者会在下一步收到计数器发来的变化通知。

   ```json
   {"module_id":"example.observer","name":"summary","schema":1,"payload":{}}
   ```

## 给学校拨款

建议从同一版本的源码构建客户端和配套示例包。

本例需要支持决策面板的客户端和以下七个 **1.0.0** 包。已有包可直接导入，只有源码时见[构建步骤](#从源码准备示例包)。

| 文件名 | 勾选的模块 | 作用 |
| --- | --- | --- |
| `world-production.wgss-plugin` | `world.production` | 生产粮食 |
| `world-warehouse.wgss-plugin` | `world.warehouse` | 记录库存 |
| `education.wgss-plugin` | `school.education` | 接受拨款，计算入学人数 |
| `world-a.wgss-plugin`、`world-b.wgss-plugin`、`world-c.wgss-plugin` | `world.a`、`world.b`、`world.c` | 微型世界的三个买方 |
| `scholarship.wgss-plugin` | `school.scholarship` | 根据招生结果发放奖学金 |

点击「清空选择」，按表格顺序勾选这七个模块。更新顺序应显示 `world.production → world.warehouse → school.education`。其余四个模块接收事件，不出现在更新顺序中。配置和服务提供者都保留 `{}`，点「新建会话」。

1. 在第 0 步，把「命令与查询」中的原有文字全部替换为下面一行，点击一次「发送命令」。这会安排一次生产。

   ```json
   {"module_id":"world.production","name":"produce","schema":1,"payload":{}}
   ```

2. 在「公共教育」面板输入 **20**，点击「确认拨款」。可用经费应从 100 变为 80。再试拨 99，会看到「可用经费不足」，余额仍为 80。
3. 反复点击「推进一步」，直到顶部显示第 **30** 步。「上月入学人数」应为 **10**。本例每两单位拨款支持一名学生，供餐容量也会限制人数。
4. 点击「保存实验局」→「关闭」→「读取实验局」。再推进一步，到第 **31** 步，「奖学金」面板应显示 **2** 人获奖。两个面板相差一步，因为招生结果在下一步送达奖学金插件。

## 从源码准备示例包

已有客户端与成品包的玩家可以跳过此节。准备好 [SDK 构建工具](../sdk/README.md#构建与一致性测试) 后，在仓库根目录运行以下命令。

```sh
rustup target add wasm32v1-none
sh sdk/build.sh
```

输出在 `sdk/dist/`。要运行教育示例，继续执行 `sh sdk/education/external.sh` 生成教育和奖学金两个包，另外五个由上面的脚本生成。只需安装对应示例的文件。更多示例见[教育插件契约](../sdk/education/README.md)和[六州经济实验](../official%20plugins/economy/experiment.md)。
