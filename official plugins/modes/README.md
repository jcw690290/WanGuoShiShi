# 国家战略与领导人扮演 · 1.0.0

两种模式沿用同一套世界、地图、人口、历法和经济包。正式组合只启用一种模式。游戏内界面按绑定的服务读取报告，界面可以独立更换。要换模式，请新建游戏。

## 试玩

- **国家战略**　新建「双星群岛 · 国家战略」。本国默认为晨星国。选择无主的 Reef 州，将该州归属调为晨星国，推进一步。世界插件发布的归属变更送达后，本局目标达成。不能将州划给他国。
- **领导人扮演**　选择「领导人」组合。在「人物与职务」面板按顺序输入 2、3、4、3，每次提交后推进一步。依次选择沈舟、就任、离任和再次就任。首次任职前也可以输入 1 选择林岚。任内选本国的州（群岛选 Dawn，地球选北京），可以调整本国税率。离任后再试同一操作会被拒绝，历法和经济仍然推进。
- **恢复**　提交离任后先保存。读档时人物仍在任，待处理标记为 1。推进一步后，人物和模式同步变为离任，标记归零。不会多算一届。两个目标达成后均可继续模拟。

## 组合与接口

需要支持包格式 3 的宿主，模拟 API 和 Wasm ABI 均为 1。三个包的状态 schema 均为 1，不参加逐步更新。配套的 Atlas 4.0.0 组合只将历法放入更新顺序。安装包见 [packages](packages/)，发行组合见 [collections](../collections/)。

| 包 | 提供 | 必需 | 可选 |
| --- | --- | --- | --- |
| official.mode.strategy | game.mode v1 | scenario.ownership v1、official.world v2 | official.economy.regional v1 |
| official.mode.leader | game.mode v1 | scenario.ownership v1、game.people v1 | official.economy.regional v1 |
| official.people | game.people v1 | 无 | 无 |

- 模式配置 `{}` 以开局数据的第一个国家为本国。可用 `{"country":"dusk"}` 在双星群岛扮演晚星国。无效国家、未知字段或多余字段将阻止创建。人物插件配置为 `{}`。
- `game.mode` 的 `report {}` 提供 `kind`、`country`、`person`、`in_office`、`terms`、`goal` 和 `won`。指标以 1 表示是、0 表示否。国家战略模式的人物编号为 0，控制权不受职位影响。
- `game.people` 的 `report {}` 提供 `person`、`choices`、`in_office`、`terms` 和 `pending`。人物编号从 1 开始。为使姓名和编号稳定，首届开始后不可重新选择人物。
- 人物插件独占人物选择和职位写入。命令 `office {"amount":3}` 只排定一次变更，未完成前拒绝重复提交。事件 `office` 携带 `person`、布尔值 `in_office` 和 `terms`。人物插件自身与领导人模式在下一步同时接收。变更生效前按原职权操作。替换人物提供者时应保留事件和操作契约，包括开局的 1 号候选人、未就职和任期数 0。
- 授权查询 `authorize` 由宿主在每次派发命令时调用。只认可已绑定的服务和宿主标注的身份。政策、归属操作对玩家与 AI 执行同样的权限检查。玩家人物的任免只接受玩家指令。授权通过后由世界或经济插件继续检查地区、税率范围等业务规则。未列入授权规则的新操作默认拒绝。
- 存档锁定原模式、服务绑定和包内容。升级或回退时保留原包、原宿主和原档，在新局单独验证替换组合。无须转换旧版 1913 存档。

## 构建与验证

使用仓库固定的 Rust 工具链，先为该工具链安装 `wasm32v1-none`。在仓库根目录执行以下命令，最后一项同时使用 Atlas 与经济 v4 目录内的发行包。

```sh
sh "official plugins/modes/build.sh"
cargo test --locked --manifest-path "official plugins/modes/Cargo.toml" --lib
cargo test --release --locked -p wgss-wasm --test modes
```
