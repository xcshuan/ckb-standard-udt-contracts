# 合约变更与前端接入清单

基线 `d6e6da01`，合约源码和独立链测试 `92e759e`。本说明只覆盖这批合约。前端仍使用旧基线。

## 一、部署版本和依赖

五份新程序均使用 `Data2`。下表是程序内容的 **CKB data hash**，可用于脚本的 `codeHash`。文件完整性另用 [checksums.txt](../checksums.txt) 中的 SHA-256。表中位置只描述本次临时链部署，接入其他链须重新取得实际 live outpoint。

| 程序 | CKB data hash | 测试输出 | 编译时绑定 |
| --- | --- | --- | --- |
| sudt | `0xcf09b73fdfd870fa827837fbabf52c27229db050b20d8aa6404e991c75cd1e59` | A[0] | 无 |
| sudt-meta | `0xe71744ae44a4dce925155f19fdc4bf539f950501deae9f4f578f90f42da000e6` | A[1] | sudt |
| always_success | `0x3b521cc4b552f109d092d8cc468a8048acb53c5952dbe769d2b2f9cf6e47f7f1` | A[2] | 已有状态锁，独立校验 |
| xudt | `0x2468cb1a9315b354cf1bbd548e07ea7316a26eb786c7a24e6fe2a96ac4bf148e` | B[0] | access-list |
| xudt-meta | `0x2e09bf052618391d8fb60227e4763decb014d25528a61210c7b38e821206192c` | B[1] | xudt、access-list |
| access-list | `0x436a79bf41c77f9925c971640a34c8aa132a9d29216452a5c3cc13442e95d0b8` | B[2] | 无 |

- A 为 `0x489ed0684a1c81b7a20b6b155dbad7e44f024510ad7fe4a3df5d16e2768707cf`。
- B 为 `0xa8984666c52368c49587d25283f68cd79317aee7ccee54967d1c511ab96abf3a`。
- Meta 的 args 仍为 32 字节 Type ID，用第一笔输入及 Meta 输出索引计算。Token 与 AccessList 的 args 均为完整 Meta type script hash。状态输出锁用表中 always_success，测试中 args 为空。普通持有人用自己的锁。
- 组装时按执行的脚本加入代码 CellDep、输入锁依赖、实际授权和扩展依赖。只读状态另加当前 Meta 或名单证明的 live CellDep。消费 Meta 或名单输入时需要相应 type 代码及状态锁代码。不可把测试插件或 debug 专用锁当作发布依赖。

### 版本选择

- [ ] 在 `chain.ts`、构建脚本、部署清单和资产缓存中支持并存的版本。以网络 genesis、Meta `hashType` 和 `codeHash` 选定整套程序、编解码器和部署。再校验实际 live cell 数据哈希、绑定参数和版本。独立本地链可以有相同 genesis，仍须核对 outpoint。未知部署拒绝签名。
- [ ] 留存原部署及旧 9/11 字段解码器。新版严格解析 10/12 字段，固定旧样本分别为 74/86 字节，均被新版拒绝。不要按总字节数猜版本，不要把字段缺失解释为新版的空值。旧资产保持原 type、余额和规则，替换代码哈希会改变资产身份。无原地升级或自动迁移。需要新属性的资产须另行创建和规划迁移。
- [ ] 新版单独固定提交与 SHA-256，部署前检查 `scripts/build-contracts.sh`、`scripts/setup.ts` 中的旧提交、摘要、代码哈希、扩展测试夹具和部署缓存。不要用旧部署验证新版。

## 二、供应上限

[Schema](../lib/types/src/schemas/metadata.mol) 在两种表的最后追加 `max_supply: Uint128Opt`。sUDT 在 metadata_authority 后，xUDT 在 extensions 后。Rust 的 `Option<u128>` 表示最小单位。已有配置位和精度字节编码不变。两种 Meta 的 decimals 仅能在创建时设置。

```ts
const m = ccc.mol
const maxSupply = m.option(m.Uint128LE)
const metadata = m.table({ ...fields, maxSupply })
const extended = m.table({ ...fields, access: authority, extensions, maxSupply })
```

其中 `fields` 是原来的九个字段，`extensions` 沿用原向量编码。空 option 依然占用一个表偏移，字段数和首偏移分别为 10/44、12/52。相对旧编码，空值多 4 字节，有值多 20 字节。重新计算所有偏移与 Cell capacity。

| 值 | 最后字段的完整 payload |
| --- | --- |
| `undefined` 无上限 | `0x` |
| `0n` 禁止正发行 | `0x00000000000000000000000000000000` |
| `100n` | `0x64000000000000000000000000000000` |

- [ ] 创建时允许 `decimals` 取 0 至 255。后续所有操作从输入 Meta 原样复制精度，预览和签名前检查一致，编辑页面只读。上一批 `cbde9f7` 的 Meta 布局相同但允许更改精度，仅通过 Meta 的代码哈希区分。旧资产不会自动获得新约束。
- [ ] 给 `protocol.ts` 的 Meta、创建表单、校验、预览和序列化增加可选上限。区分空白与 0，使用 `!== undefined` 判断。数量换算用十进制字符串与 BigInt，限制在 0 至 2^128−1。现有正数解析器不接受 0，需要单独处理。JSON 使用十进制字符串。更新资料、权限、名单或暂停状态时原样保留该字段，禁止编辑或移除。
- [ ] 只有 tracked（flags bit 0）可设上限。untracked 的 current_supply 仍须为 0。创建时校验同笔绑定 token 输出总和，后续按输出总和减输入总和更新 Meta。保持原授权、差额和溢出检查。创建后的 tracked 增发、协议减供须消费当前 Meta，输出新 Meta 并通过 mint_authority。
- [ ] 可增发量为 `max_supply - current_supply`。上限 100、已发 100 时增发 1 失败。协议减供 10 后可再发 10。持有人不消费 Meta 自行销毁 10 时仍记录 100，增发 1 仍失败。不要用存活余额推算额度。自行销毁可能使记录供应长期非零，进而影响要求零供应的 Meta 回收。
- [ ] 错误按脚本及错误码展示。原错误码保留。共享解析会先拒绝无效输出，故把上限降至低于供应时可先得到 35。

| 脚本 | 码 | 含义 |
| --- | --- | --- |
| 读取 Meta 的五个脚本 | 34 | 设置上限但未开启 tracking |
| 同上 | 35 | current_supply 超过 max_supply |
| 两个 Meta | 36 | 新增、删除或修改创建时的上限 |
| 两个 Meta | 37 | 创建后修改 decimals，即使已获授权也会拒绝 |
| 两个 Meta | 30 / 31 / 32 | 数据无效 / 供应差额或算术错误 / 修改跟踪模式 |
| 两个 Meta | 50 / 51 | 缺少授权 / 授权失败 |
| access-list | 60 / 61 | 单片数据无效 / 分片集合或覆盖无效 |
| xudt-meta | 60 / 61 | 缺少合法全域名单 / 模式切换混入同资产 token |
| xudt | 60 / 61 | 证明数据或顺序错误、黑名单缺证明 / 访问被拒、白名单缺证明 |

当前权限规则及后续设计见 [Authority 管理方案](authority-design.md)。提案中的管理员与永久停发标志尚未实施。

## 三、按需拆合和证明

名单编码保持 `table { range: struct { start: Byte32, end: Byte32 }, entries: Byte32Vec }`。哈希是完整 32 字节大端字典序，区间双端包含。没有额外深度字段。旧的 00–2f 之类连续区间可以直接表示，合并也不限同深度兄弟。

- [ ] 改掉 `access.ts` 的首半字节正则、`boundary`、`cuts` 枚举、`rangeText` 标识及 `protocol.ts` 的 0 至 15 切点限制。统一使用 0x 加 64 位小写十六进制。交易选择以完整区间和 live outpoint 为准。展示至少给出能区分相邻片的位数。起止首字节相同的两片必须仍可分别选中。
- [ ] 启用可从一片全域开始。由交易构造方在插入将超限、热点增长或显式操作时拆分。只消费需要调整的连续区间。合约不会主动生成空片。给定非零切点 c，其最短前缀长度为 256 减末尾零 bit 数。任何 `lo < c <= hi` 均可作为右片首值，左片终点为 `c - 1`。以下算法取端点首个不同位，在标准前缀上恰好多一位，在跨前缀区间内裁剪。

```ts
function split(lo: bigint, hi: bigint) {
  if (lo < 0n || lo >= hi || hi >= 1n << 256n) throw Error("invalid range")
  const bit = BigInt((lo ^ hi).toString(2).length - 1)
  const cut = (hi >> bit) << bit
  return [[lo, cut - 1n], [cut, hi]]
}
const hash32 = (n: bigint) => "0x" + n.toString(16).padStart(64, "0")
```

全域默认拆成 00–7f 与 80–ff，00–0f 拆成 00–07 与 08–0f，00 这一整字节的域拆成 0000–007f 和 0080–00ff。省略部分起点补 00、终点补 ff。单点合法且不可拆。全 ff 无后继。相邻判断做完整 256 位进位，禁止截断回绕。

- [ ] 普通更新两侧均非空，各自按 start 升序、相邻无洞、首尾一致。按 `entry < cut` 分配，等于切点归右。每片最多 4096 个有序、唯一且片内的哈希。纯拆合要比对前后展平的条目，合约同时允许授权增删。可用 Rust 的 `AccessListShard::split/merge` 生成无损结果。达到 4096 时应先在内存中规划分区，避免构造 4097 条的临时链上片。相邻两片总数超限不能直接合成一片，可重分配到多片。
- [ ] 普通拆合使用当前 Meta CellDep 和 access_authority 或 mint_authority。转账和协议减供取输入与输出持有人，后续增发只取输出，纯持有人全部销毁沿用原豁免。按完整 lock script hash 找片，对当前 live outpoint 去重后按 start 排列 CellDep。可以省略未涉及区间，不能乱序或重叠。名单输入、输出不能充当证明。白名单查存在，黑名单查不存在。并发拆合后重新取片、计算证明并预览。
- [ ] 启用要求全域输出，黑白切换要求全域输入和输出，关闭要求全域输入且无名单输出，以上模式改变不混入同资产 token。启用状态下回收 Meta 仍要求 tracked、供应为零、mint_authority、无绑定 token 输出、全域名单输入且无绑定名单输出。

## 四、实测规模与回收策略

下表为独立 OffCKB 0.5.1、CKB 0.208.0 的 **release 实签并确认** 数据，包含 secp256k1 账户签名和真实状态锁。字节数从签名交易序列化得到，cycles 从节点的 `get_transaction` 读取。257 片样本沿一条路径拆至 256 位，每片一条。4096 条样本单独测试，均匀分为两片再合并。

| 操作 | 交易字节 | cycles |
| --- | ---: | ---: |
| 仅拆左侧至 17 位，全域共 18 片 | 4,930 | 1,943,697 |
| 两份 CellDep 跨片转账 | 1,074 | 1,750,904 |
| 跨片协议减供 / 再增发 | 1,410 / 1,410 | 1,864,542 / 1,867,907 |
| 启用 257 片 | 74,374 | 8,724,454 |
| 黑转白 257 片 | 85,682 | 14,590,288 |
| 关闭 257 片 | 12,180 | 7,735,554 |
| 回收零供应 Meta 和 257 片 | 11,960 | 6,156,146 |
| 4096 条无损拆分 | 132,160 | 3,044,737 |
| 4096 条无损合并 | 131,950 | 3,022,473 |

[调试测试](../tests/src/tests/access_list/scale.rs) 使用 ckb-testtool 的 debug 锁和模拟输入，不含真实签名和节点交易池检查。17、64、257 片模式切换分别为 6,146 / 21,656 / 85,346 字节，7,044,716 / 21,572,891 / 81,261,080 cycles。16 个输入各 2560 条的关闭测试共读 40,960 条，交易仅 1,240 字节但耗费 292,811,810 debug cycles。不得用 debug 成本预测 release 费用。

**内存与交易大小**。每片原始数据为 `80 + 32 × 条目数` 字节，满片 131,152 字节。密集输入测试的条目总量 1,310,720 字节超过 access-list 配置的 1,258,306 字节动态堆。逐片加载和借用解析后不保留历史条目，累计区间大小固定。xudt-meta 只读匹配分片的前 80 字节，条目由 access-list 验证。xudt 保留与证明片数成比例的索引、两片缓存及 64 个锁一批的查证逻辑。以上是缓冲区分析与工作负载实测，未采集分配器峰值。

**操作限制**。257 片是已验证的样本规模。深度 256 不限制全域总片数。输入引用 outpoint，输出需要携带全部数据，例如 257 个满片光输出数据就有 33,706,064 字节。签名、脚本组、容量和其他依赖还会产生开销。不能保证任意名单都能在一笔交易切换或关闭。

1. 每次拆分前估算后续全域交易的大小、容量和 cycles，核对目标链及交易池配置，执行交易预检。示例节点 `max_tx_verify_cycles` 为 70,000,000，勿将其当成所有链的通用限额。
2. 若全域操作过重，先保持原模式，分批合并相邻稀疏片，或局部重新平衡。每步重新查询 live outpoint，校验覆盖及条目总集，再尝试全域操作。
3. 条目总数为 N 时，无损压缩至少需 `max(1, ceil(N/4096))` 片。满片合并不能缩减条目字节。新名单过大时优先评估能否一次建立所需策略。不要为拆批临时放开访问或静默删条目。若最小全域交易依然超预算，当前协议无法保证无损切换或回收，应在扩张前保留余量。没有新增分阶段切换协议。

## 五、构建和复验

在 WSL/Linux 的干净 LF 源码副本上运行，保留 scripts 执行位。Windows 可使用 `git -c core.autocrlf=false archive --format=tar HEAD` 导出到文件后在 Linux 解包。工具链为 Rust 1.92.0。Molecule 绑定由 moleculec 0.8.0 生成，保留仓库的 `crate::molecule` 导入。

```bash
cargo test -p standard-udt-types
cargo test -p standard-udt-script-utils
make build MODE=debug
MODE=debug make test
MODE=debug cargo test -p tests access_list::scale -- --nocapture
cargo fmt --all -- --check
make clippy
```

共享库分别通过 17、23 项，集成测试通过 221 项。全仓 Clippy 在未改动的 `tests/plugins/dl-allow/src/main.rs:27` 因 `clippy::not_unsafe_ptr_arg_deref` 失败。排除该测试插件执行 `make clippy CARGO_ARGS="--workspace --exclude dl-allow"` 通过，仍有生成绑定等警告。

本次在固定镜像 `docker.io/cryptape/llvm-n-rust@sha256:bafaf76d4f342a69b8691c08e77a330b7740631f3d1d9c9bee4ead521b29ee55` 上执行 `./scripts/reproducible_build_docker --update`。审核两份 Meta 的校验变更后，另一干净目录用相同 Git 归档和生成的校验文件独立执行 `./scripts/reproducible_build_docker`，五项均 OK。复验已提交版本只运行后者。脚本仍需 Rust 和 Cargo 依赖源。

### 独立链自动化

[tests/offckb.cjs](../tests/offckb.cjs) 在仓库根执行。使用 Node.js 24、`@ckb-ccc/core@1.25.1`、`@offckb/cli@0.5.1`，可通过 `NODE_PATH` 指向已有模块目录。设置 `CKB_BIN` 为本机 CKB 0.208.0 可执行文件路径，`ALWAYS_SUCCESS` 为上表真实状态锁文件路径，然后运行下列命令。

```bash
node tests/offckb.cjs
```

测试用 OffCKB 内置 devnet 模板、创世配置和测试账户，直接启动缓存的 CKB，使用 `build/offckb-*` 新目录及本机 19141/19142/19143 端口。仅在新副本开启 IntegrationTest RPC 出块，校验创世块、发布文件及锁哈希，再部署并读取 live cell。结束后停止专用节点。无需启动或重置原 OffCKB 链。

本次 29 笔交易确认，8 笔按预期拒绝（两种资产各一次 37、两次 35，白名单缺证明 61、逆序 60）。测试中白名单拆合保留原条目，恢复后再次转账。以下交易哈希仅用于核对本次本地记录。

- 跨片转账 `0x4f1013f9a1a175ff7e33250f3d7c3d0de92ecd333840608b31268301d66e4fbd`
- 257 片切换 `0xa606827535fb0103de2a161f61c2dceae2249f38aa82d7ec2370903a2c485019`
- 257 片回收 `0xdaac02e88bad4988fe5029bd1add167ec0aba647f4bd621d3852671e4e399c8a`
