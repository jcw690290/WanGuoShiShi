# 经济试验 · 两国六州

本试验使用[独立实验局](../../docs/kernel-lab.md)，正式组合请看[区域经济](README.md)。

这是 [V3.1 设计稿](../../docs/design/经济机制改革第三版.md)的独立微型世界。它不会自动装入 1913 战役。先在 Kernel Lab 比较两个国家能够互相买卖与突然封关时的差别，再试着发粮、采购和调整税率。

## 安装与第一局

在仓库根目录使用 Rust 1.93.1、Python 3 和 SDK 构建。Windows 可把 `python3` 换成 `python`。

```sh
rustup target add wasm32v1-none
python3 "official plugins/economy/build.py"
```

1. 在客户端进入「设置 → 开发者工具」。从 `official plugins/economy/target/packages/` 逐个导入 `basic.wgss-plugin`、`clock.wgss-plugin` 和 `economy.wgss-plugin`。需要模拟征兵或复员时再导入 `labor.wgss-plugin`。
2. 点击「清空选择」，只勾选本组实验包。核心为 0.2.0，其他包为 0.1.0。配置和服务提供者都保留 `{}`，更新顺序只有 `official.economy.clock`。
3. 点「新建会话」。以下每个独立实验都从新会话开始。换实验前可点「保存实验局」保留当前进度。接口与旧档规则见[组合契约](CONTRACT.md)。

| 启用项 | 说明 |
| --- | --- |
| official.economy.clock | 必需的日钟。提前一步排入日结通知 |
| official.economy.basic | 必需的格式 2 纯数据包。六州开局和两组配方 |
| official.economy | 必需的 Wasm 核心。每 4 步结算 1 日，30 日结月，12 个月为实验年 |
| official.economy.labor | 可选，不参加逐步更新。调用命令后在下一步向经济核心交付全量劳动供给 |

**第一天**　新局推进 4 步。正常开局甲国从乙国进口 10 粮，乙国从甲国进口 2 铁矿。两国各收 85 金元销售税，自动买入并消耗 1 武器。面板展示甲国。读完整账本用下面的查询。

```json
{"module_id":"official.economy","name":"ledger","schema":1,"payload":{}}
```

**封关和救济**　另开默认局，发送下面的命令再推进 4 步。甲国三州合计缺粮 10。再用甲国面板发粮 10，继续推进 4 步。甲国可以靠储备补齐当天缺口，但乙国钢厂已经耗尽原料。把 `open` 改成 `true` 后继续观察。

```json
{"module_id":"official.economy","name":"trade","schema":1,"payload":{"open":false}}
```

**采购和读档**　另开默认局，发送下单命令。甲国现金从 5,000 降到 4,940，60 在冻结账户。此时保存并恢复，推进 4 步。按卖价 4 成交 10 粮，实际花费 40，解冻 20。该日甲国的政府采购名额已经用完，自动军购暂停。直接抢购也可能挤占居民口粮，购买后要决定是否发放。

```json
{"module_id":"official.economy","name":"purchase","schema":1,"payload":{"country":0,"good":0,"units":10,"limit":6}}
```

**劳动力**　带上 labor 包新建会话。发送下面的命令后立即保存。恢复后推进 1 步，州 2 可用工人变为 15。累计推进 4 步，纺织厂 2 只能开 1 个生产批次，州内无岗位的人仍会消费。复员时把 15 改回 50。缺少这个包时，按开局文件的劳动供给运行。

```json
{"module_id":"official.economy.labor","name":"supply","schema":1,"payload":{"workers":[50,50,15,50,50,50]}}
```

**替换配方**　只把经济核心的配置从 `{}` 改为 `{"recipe":"scarce"}` 后新开一局。钢铁的铁矿投入从 2 提高到 3。两家钢厂带有一天缓冲，即使正常贸易也会陆续缺料。对比第 4 天两组产出。不能在已有存档中替换配方。

## 账本和操作

商品数组依次是粮、布、铁矿、钢、武器，数量单位是整数。账户 0–5 为各州居民，6–7 为甲乙国库，8–17 为工厂 0–9。国库存货集中记在各国首州，企业所在州见 `catalog` 的 `opening.plants`。居民按州共同持有现金，每州 100 人，每天需要 10 粮、2 布。每州的厂按开局顺序分配工人。每批次实付工资见配方的 `wage`，所需人数见 `jobs`。

送给 `official.economy` 的命令均为 schema 1。表中展示消息的 `name` 和 `payload`。成功返回甲国面板数据。拒绝不扣款。国家号 0、1，可用政府现金必须留出 500 金元。

| 名称 | 示例载荷 | 规则 |
| --- | --- | --- |
| trade | `{"open":false}` | 实验开关，切换两国共用市场或各自交易 |
| tax | `{"country":1,"rate":25}` | 销售税整数 0–50%，按卖方所在地入库，保留不足 1 金元的计税余数 |
| purchase | `{"country":0,"good":3,"units":1,"limit":70}` | 每国每日最多一笔有效订单。数量、限价各 1–1000。未成交当日释放，不能重复下单 |
| relief | `{"country":0,"amount":10}` | 发放 1–30 粮，优先存粮最少的州。省略国家时默认为甲国 |
| grant | `{"plant":3,"amount":100}` | 从本国政府给企业注资。金额为正，不计营业收入 |
| operate | `{"plant":3,"running":false}` | 只允许停开国企，已产出的库存仍可出售 |
| quote | `{"plant":3,"price":65}` | 设置国企卖价，1–1000 金元。买方出价不足时产品留在企业仓库 |
| acquire | `{"plant":0}` | 有偿收购私企，支付企业现金加每单位产能 60 给本国居民，保留厂房、现金和库存 |
| expand | `{"plant":3}` | 政府消耗 1 钢，支付 60 给所在州居民，国企增加 1 产能，最多达到开局三倍 |

查询 `report`、`ledger`、`catalog` 都接收 `{}`。依次返回甲国面板、全世界可变状态、开局与当前配方。劳动包另有 `report` 查询。基础试验提供两国的完整操作权限，并不模拟领导人模式的报告偏差。

- `orders` 中的订单按数量乘限价计入冻结现金。世界资金总量等于全部账户现金加冻结额。账户数组的 `stock` 是持有人实际存货。
- `firms` 中 `target` 是计划批次，`output` 是上日实际批次。`constrained` 依次以 0、1、2、3、4 表示达到计划、缺原料、缺工、缺工资、政府停产。
- `last` 记录上日的生产、使用、损耗、成交量与成交额、进口、采购、工资、税收、缺口和增加值。上日成交均价可用 `value / sold` 计算，零成交时没有当日价格。
- `last.food_gap` 是消费后仍然缺少的粮食，其中 `unfunded_food` 是因开盘现金不足未能按基准价报单的部分。其余缺口表示出价未成交，可能缺货、断路或对方要价过高。
- `reference_cents` 是交易参考价，每 100 对应 1 金元。按成交量加权，低于开局日产能时由旧参考价补足剩余权重，四舍五入到分。未成交时不变。参考价供观察，不会自动提高买方预算。
- `current` 累计本月 GDP、销售税与缺粮量，`history` 保留最近 12 个完整月份。GDP 使用配方基准价减中间投入，排除存货转手、工资和财政转移。
- 日结后发布 `economy.market` 的 `settled` 事件，载荷为 `{"day":1,"food_gap":[0,0,0,0,0,0]}`，schema 1。下步交给订阅者。

## 结算与边界

日内前三步允许命令和外部事件改变准备状态。第四步先接收已到期的劳动力快照，再按开盘现金生成买单，撮合可售存货，结算实收实付，随后生产、发工资和消费。新产出与新工资从下一次拍卖起可用。每次日结核对每种商品的期初库存、产出、消耗、损耗和结存，核对现金总额。

- 企业默认按配方基准价卖货，政府可调整国企报价。居民优先买粮，政府可高价竞购。按买价降序、卖价升序处理，成交按卖价。同价边际订单按申报量分配，余数按最大余数和稳定 ID 处理。连通市场内即日交付。
- 企业每周根据成品库存调节目标，停工仍保留厂房。私营企业在持续缺货、盈利且有足够周转金时尝试购买钢材扩产。月末从经营所得中扣留周转金，私企向本国三州均分可分现金，国企上缴。粮食每月损耗 1%，不足一单位的损耗累计。
- 原型刻意限定两国六州、十座工厂和五个商品位置。自动买单使用基准价。统一金元、即时扩建、固定军需与工资是实验假设。没有自动增发、借贷、运输时间、完整定价反馈、破产、真实人口变化、独立国家 AI 或 1913 地图迁移。仓库容量仅设数值安全上限。

## 复验

查看[历史验收记录](../../docs/archive/economy/ACCEPTANCE.md)，包含四日对照、两次短局复测和十年存档结果。运行下方试玩脚本时，在命令末尾追加 `--bench` 可复测 480 步和 1,440 步。

不启动桌面客户端也可以试玩。以下命令通过真实宿主 CLI 向临时插件目录安装包。脚本对比第 1 日通商、第 2 日封关、第 3 日救济、第 4 日恢复贸易并减少纺织工人，逐步读档重放，再换一个提供同一服务的模块 ID。Windows 的宿主路径为 `target/release/wgss-plugin.exe`。

```sh
python3 "official plugins/economy/build.py"
cargo build --release --locked --bin wgss-plugin
python3 "official plugins/economy/play.py" target/release/wgss-plugin
```

完整测试命令如下。

```sh
cargo test --locked --manifest-path "official plugins/economy/Cargo.toml" --lib --tests
python3 "official plugins/economy/build.py"
cargo test --release --locked -p wgss-wasm --test economy -- --ignored --nocapture
```

最后一条命令在临时插件目录安装真实包，验证面板、命令、事件、恢复、数据依赖和 14,400 步长局。耗时由设备决定。打包产物在忽略的 target 内，未列入默认发行包。
