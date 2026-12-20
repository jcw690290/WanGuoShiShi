# 1913 全图经济 0.1.0 与六州核心 0.2.0

Windows x64，Rust 1.93.1 GNU，标准 Wasm 策略。原生 20 项通过，含 1,200 个月合成州数据资金和原材料核对。原生与 Wasm Clippy 通过。前端 13 项和生产构建通过。

- [全图复验](ATLAS.md)使用官方七包加经济包，另验证移除经济包开局。全年 1,462 步、12 次月结，通过 660 州、47 国覆盖、普查劳动力对账、五种产出、税率边界和北京移交。第 125 步普查与移交同时待投递时序列化并恢复，第 126 步两局快照一致。全程峰值 12 回调、40,297,325 fuel，经济状态首月 6,175 字节，年末 6,303 字节。
- 六州四日 CLI 回放、劳动服务替换、缺包和配置、16 条劳动通知与日结同一步投递、读档恢复和两轮分步对照通过。[性能记录](PERFORMANCE.md)列出并发编译影响，不将普通步变化推算为全图帧率。
- Tauri IPC 已补充北京税率写入与读档脚本，尚未验证。后续以远端 CI 为准。其他平台和设备未验证。

---

# 历史记录 · 两国六州经济原型 0.1.0

**结论**　独立微型世界通过功能、恢复和资金守恒验收。单步耗时波动较大，本轮没有验证正式 1913 全图的性能。

## 运行条件

Windows x86_64，Rust 1.93.1 GNU，目标 `wasm32v1-none`，release 宿主，执行策略 `wasmi-2.0.6-core32-draft2`。分支 `codex/economy-prototype` 基于 `7defafb`。使用公开 SDK 打包，在临时目录安装真实插件。参见[安装说明](README.md)和[服务契约](CONTRACT.md)。

默认组合为 `official.economy.basic`、`official.economy` 与可选的 `official.economy.labor`，均为 0.1.0。只有经济核心逐步更新。宿主长局使用三包、基础配方、种子 42、无外部命令。4 步为一天，30 天为一月，360 天为一年。

## 复验结果

| 项目 | 实测结果 |
| --- | --- |
| Rust 原生 | 6 项撮合、13 项经济测试通过。含 1,296 组订单对照、拒绝无副作用、采购冻结与退款、收购、扩建、复工和政策切换回放 |
| 包与服务 | 缺必需数据包、未知配方和篡改现金的存档被拒绝。移除劳动包仍可开局。切换缺矿配方后第 4 天钢产量下降 |
| 面板与恢复 | 面板与直接命令的逐步快照一致。下单并积压劳动通知后存读档，交付后再恢复，未重复扣款。三项真实 Wasm 宿主测试全部通过 |
| 原生十年 | 3,600 日逐日核对现金与商品。总现金含冻结款 31,600 金元，累计粮食损耗 114，未满足口粮 69。末日粮、布、铁矿、钢、武器产出依次为 60、12、4、2、2 |
| Wasm 十年 | 14,400 步，每年恢复并比对快照。十个年末核心状态字节数依次为 3501、3501、3502、3502、3499、3502、3502、3502、3502、3497。峰值 8,579,834 fuel，单步 P95 为 119.82 ms |
| 同一步突发 | 16 条劳动力快照与日结采购重叠，峰值 35 次回调、100,832,268 fuel，低于 draft2 的 256 次和 3 亿上限。更大突发未验证 |
| 工程检查 | 根工作区与插件格式检查、插件原生及 Wasm 入口 Clippy 通过。前端 11 项测试和构建通过。首次地图校验失败源于 CRLF 转换，恢复 Git 原始字节并固定官方插件数据文本为 LF 后通过，未改预期摘要 |

## 四天试玩

`play.py` 通过宿主 CLI 运行，逐步存读档的轨迹与连续推进一致。另将相同劳动服务实现打成不同 ID 的包，经济核心无需重新编译，各步查询结果一致。

| 日 | 操作 | 甲进口粮 | 甲缺粮 | 甲政府存粮 | 乙钢产量 | 甲布产量 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 通商 | 10 | 0 | 30 | 1 | 6 |
| 2 | 封关 | 0 | 10 | 30 | 1 | 6 |
| 3 | 甲发粮 10 | 0 | 0 | 20 | 0 | 6 |
| 4 | 恢复贸易，甲纺织州劳动力降至 15 | 15 | 0 | 20 | 1 | 1 |

乙钢厂靠已有原料维持了一天。甲国发粮能补当地口粮，无法解决乙国缺矿。第 4 日钢厂复工，甲国纺织厂每批需要 8 人，只能开 1 批。

## 单独计时

两轮均重新开局，不发命令，不在计时内查询。CLI 的 days 字段在这里表示逻辑步。下表字节数包含宿主与服务信息，与仅统计核心状态的年末数字口径不同。

| 逻辑步 | 首轮 P95 | 复测 P95 | 完整快照字节 | 峰值 fuel |
| ---: | ---: | ---: | ---: | ---: |
| 480 | 95.22 ms | 217.34 ms | 5,125 | 7,149,222 |
| 1,440 | 169.39 ms | 19.11 ms | 5,569 | 7,952,852 |

十年测试期间存在并行编译。单独计时仍有明显波动，无法据此确定瓶颈或推断全图吞吐量。下轮固定机器负载，按非日结步、日结、月末分别统计，区分模拟、状态序列化与隐式校验耗时。

## 复现命令

从仓库根目录运行。Windows 可用 `python` 并在宿主路径后加 `.exe`。需要预先安装 Rust 对应目标。

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path "official plugins/economy/Cargo.toml" --all -- --check
cargo test --locked --manifest-path "official plugins/economy/Cargo.toml" --lib --tests -- --nocapture
cargo clippy --locked --manifest-path "official plugins/economy/Cargo.toml" --lib --tests -- -D warnings
cargo clippy --locked --manifest-path "official plugins/economy/Cargo.toml" --release --target wasm32v1-none --examples -- -D warnings
python3 "official plugins/economy/build.py"
cargo test --release --locked -p wgss-wasm --test economy -- --ignored --nocapture
cargo build --release --locked --bin wgss-plugin
python3 "official plugins/economy/play.py" target/release/wgss-plugin --bench
npm ci
npm test
npm run build
```

**未验证**　远端 CI、全仓 Rust 回归、1913 全图经济、Tauri 真实 IPC 和窗口操作、Android、其他操作系统及设备。未做正式存档迁移。回退时关闭实验会话，使用原版本宿主和插件打开原档。
