# 分区回归输入

`regions-1913.json.gz` 是原版种子 1913 的 660 州、17 分区的只读测试向量。仅用于验证状态大小、写回和恢复，无地图几何、可执行脚本或战役入口。保留[地图署名](MAP-LICENSE.md)。新版运行和测试无需下载原版。

复核时在独立的 [Legacy 仓库](https://github.com/jcw690290/WangGuoShiShi-Legacy/tree/4b2200f36381f3d79f04ec3333f2a541c0b19700) 使用 Node 24 和 `npm ci`，再运行以下命令。生成器会逐行验证压缩表示能还原开局数据。

```sh
node tools/kernel-lab/regions.mjs --emit > /tmp/opening1913.json
sha256sum /tmp/opening1913.json
gzip -n -9 -c /tmp/opening1913.json > /tmp/regions-1913.json.gz
```

更新基线时需一起复核数据来源、解压后摘要和性能记录。仅替换测试向量，不从原版引入游戏源码。新版的 [读取脚本](../regions.mjs) 验证解压后摘要、行数与各区容量。
