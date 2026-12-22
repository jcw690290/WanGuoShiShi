# 区域经济 · 1.0.0

四个官方预设都启用 `official.economy.regional`。它在地球和双星群岛使用同一份 Wasm。安装时选择 [v4/packages/atlas-economy.wgss-plugin](v4/packages/atlas-economy.wgss-plugin)。目录名 v4 表示配套的 Atlas 代际，经济包版本为 1.0.0。

| 想做什么 | 对应入口 |
| --- | --- |
| 运行国家战略或领导人模式 | [预设选包表](../README.md#按组合选择文件)与本页 |
| 读取含 `official.economy.1913` 的旧档 | [旧版全图经济 0.2.0](ATLAS.md)，配合原始七包 |
| 测试逐厂订单、封关、工资或救济 | [两国六州实验](experiment.md)与[实验契约](CONTRACT.md) |
| 查看设计中的后续机制 | [经济设计稿](../../docs/design/经济机制改革第三版.md) |

## 试玩调税与权限

1. 新建双星群岛国家战略，选择本国的朝岬 Dawn，查看所属国税率。将税率调至 20。税率立即写入国家账本，下次月结按新值计税。
2. 存档，推进至第 126 步，查看首次月结。读回存档后推进相同步数，比较税率、产量和国库。
3. 改开领导人模式，按[任职步骤](../modes/README.md#试玩)就任、离任，每次操作后推进一步。同一调税命令在离任生效后应被拒绝。继续推进时人口和经济仍按月结算。

## 数据和时序

[清单](v4/atlas-economy.json)提供 `official.economy.regional` v1，依赖 `official.population` v3、`official.world` v2，以及 `map.geography`、`scenario.ownership`、`scenario.year` v1。该插件按事件运行，更新顺序中只放历法。

- 开局由人口插件发布分州数据。经济收齐初始批次后 `ready` 变为真，此时已结算月数仍为 0。
- 每月历法发布通知，人口在下一步更新并发布 `district_census`。每片最多 128 州，单条载荷不超过 4096 字节。经济在再下一步按顺序接收，检查地图、布局、月份、片号、偏移量、列长与总数。未完成批次随状态保存，收齐后再结算。[接收与记账代码](v4/src/accounts.rs)
- 归属由世界插件维护，经济按 `transferred` 更新本地索引。地区归属尚未同步时，界面会隐藏不匹配的国家操作。

消息 schema 为 1。`report {}` 返回月份计数、劳动力总数、产量和跨国粮食交易量等。`region {"region":"Dawn"}` 查询州详情。`tax {"country":"aurora","rate":20}` 调整晨星国税率，范围为 0–50 的整数。所有命令先由模式授权，再由[经济模块](v4/src/lib.rs)校验。

## 复验

在仓库根目录准备 Rust、Python 3 和 Node.js 24。脚本使用现有发行包核对新旧年末结果，再替换劳动参与率并交换两州人口分布。

```sh
rustup target add wasm32v1-none
python3 "official plugins/economy/v4/build.py"
cargo build --locked --release --bin wgss-plugin
python3 scripts/verify-compositions.py target/release/wgss-plugin
```
