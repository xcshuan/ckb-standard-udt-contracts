# 合约变更与前端接入清单

基线 `d6e6da01`，合约源码和独立链测试 `9b5e2b6`。本说明只覆盖这批合约。前端仍使用旧基线。

## 一、部署版本和依赖

五份新程序均使用 `Data2`。下表是程序内容的 **CKB data hash**，可用于脚本的 `codeHash`。文件完整性另用 [checksums.txt](../checksums.txt) 中的 SHA-256。表中位置只描述本次临时链部署，接入其他链须重新取得实际 live outpoint。

| 程序 | CKB data hash | 测试输出 | 编译时绑定 |
| --- | --- | --- | --- |
| sudt | `0xbdbaaa571b5dfc09ae88c85431530a42446cfd6fe980e87ae2027cfb42a12f10` | A[0] | 无 |
| sudt-meta | `0xdd9f1a59cf566f68dfa783b78b5a6dc66c3369a63fc28ec3fdca330a13abda63` | A[1] | sudt |
| always_success | `0x3b521cc4b552f109d092d8cc468a8048acb53c5952dbe769d2b2f9cf6e47f7f1` | A[2] | 已有状态锁，独立校验 |
| xudt | `0xb2dc0ab3404cd24aea5aad2ebe423b5691df25bcca59ec9a2510d12d188d0b5f` | B[0] | access-list |
| xudt-meta | `0x3ce96aa0133b4664b4abaea4b78dcfea4a99114840000c53b6305f01c6cf3936` | B[1] | xudt、access-list |
| access-list | `0x6a097d920932dea7862fc76a52b0834c7a47beae611a77323fd3f28246c2d732` | B[2] | 无 |

- A 为 `0x1a5722a86d9c44cfe4102829ea6eda2f42295fe2235ec396609fb79e89e08546`。
- B 为 `0x0a166f5488c3d078858acdc32a61948ffb7ceec612ab6430789264f6da739c73`。
- Meta 的 args 仍为 32 字节 Type ID，用第一笔输入及 Meta 输出索引计算。Token 与 AccessList 的 args 均为完整 Meta type script hash。状态输出锁用表中 always_success，测试中 args 为空。普通持有人用自己的锁。
- 组装时按执行的脚本加入代码 CellDep、输入锁依赖、实际授权和扩展依赖。只读状态另加当前 Meta 或名单证明的 live CellDep。消费 Meta 或名单输入时需要相应 type 代码及状态锁代码。不可把测试插件或 debug 专用锁当作发布依赖。

### 版本选择

- [ ] 在 `chain.ts`、构建脚本、部署清单和缓存中更新五个程序。用网络 genesis、Meta 的 hashType 和 codeHash 确定部署，核对每个 live outpoint、数据哈希和绑定参数。未知部署拒绝签名。
- [ ] 本次直接采用新顺序，不要求维护旧布局的兼容分支。上次 `04fb7e8` 与本次均为 11/13 字段，但位置不同。不能按字段数、总字节数或首偏移选版本。旧资产保留原规则，不会原地升级。上版 `9ac592e` 的字段顺序与本次相同，暂停权限由 Access 改为 Admin。应按 xudt-meta 的代码哈希选权限规则。
- [ ] 新版单独固定提交与 SHA-256，部署前检查 `scripts/build-contracts.sh`、`scripts/setup.ts` 中的旧提交、摘要、代码哈希、扩展测试夹具和部署缓存。不要用旧部署验证新版。

## 二、Meta 编码和供应上限

按 [Molecule Schema](../lib/types/src/schemas/metadata.mol) 的顺序定义字段。两张表的前七项和末四项共用，xUDT 把访问角色和扩展插在两组之间。配置与精度各一字节，后接当前供应与上限。这样可在读取长字符串前定位常用字段。此次调整不改变空表大小。

| 从 0 起算的序号 | sUDT | xUDT |
| --- | --- | --- |
| 0–3 | config_flags, decimals, current_supply, max_supply | 同左 |
| 4–6 | admin_authority, mint_authority, metadata_authority | 同左 |
| 7–8 | name, symbol | access_authority, extensions |
| 9–10 | uri, extra_data | name, symbol |
| 11–12 | 无 | uri, extra_data |

下列 CCC 编码器与 [OffCKB 脚本](../tests/offckb.cjs) 一致。`supply`、`cap`、`editor` 和 `extra` 分别对应 `current_supply`、`max_supply`、`metadata_authority` 和 `extra_data`。

```ts
const m = ccc.mol
const auth = m.option(m.table({ kind: m.Uint8, hash: m.Byte32, script: m.option(ccc.Script) }))
const common = {
  flags: m.Uint8,
  decimals: m.Uint8,
  supply: m.Uint128LE,
  cap: m.option(m.Uint128LE),
  admin: auth,
  mint: auth,
  editor: auth,
}
const display = { name: m.Bytes, symbol: m.Bytes, uri: m.Bytes, extra: m.Bytes }
const codecs = {
  sudt: m.table({ ...common, ...display }),
  xudt: m.table({
    ...common,
    access: auth,
    extensions: m.vector(m.table({ kind: m.Uint8, script: ccc.Script })),
    ...display,
  }),
}
```

字段数和首偏移分别为 11/48、13/56。最小表长分别为 82、94 字节。空 option 保留表偏移，非空 cap 增加 16 字节，InputLock 角色各增加 49 字节。按序列化结果计算 Cell capacity。

可用以下样例校验编码。空表与生成绑定中的默认字节逐字节一致。设 `flags=1`、`decimals=8`、`supply=0n`、`cap=100n`，展示字段均为空字节，扩展为空向量。仅设置一个 InputLock Admin 的 sUDT 为 147 字节。另设一个 InputLock Access 的 xUDT 为 208 字节。

| 值 | max_supply 字段的完整 payload |
| --- | --- |
| `undefined` 无上限 | `0x` |
| `0n` 禁止正发行 | `0x00000000000000000000000000000000` |
| `100n` | `0x64000000000000000000000000000000` |

- [ ] 创建时允许 `decimals` 取 0 至 255。后续所有操作从输入 Meta 原样复制精度，预览和签名前检查一致，编辑页面只读。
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
| 两个 Meta 和 access-list | 50 / 51 | 所需角色缺失 / 授权失败 |
| 两个 Meta | 53 | 禁止清空已有 Admin |
| access-list | 60 / 61 | 单片数据无效 / 分片集合或覆盖无效 |
| xudt-meta | 60 / 61 | 缺少合法全域名单 / 模式切换混入同资产 token |
| xudt | 45 | Meta 状态不匹配，暂停时转账或增发会触发 |
| xudt | 60 / 61 | 证明数据或顺序错误、黑名单缺证明 / 访问被拒、白名单缺证明 |

### 单人使用与分权

- [ ] 创建页面建议先收一个 Admin 地址，并让用户勾选需要的能力。后续增发和协议减供对应 Mint，编辑资料对应 Metadata，使用名单对应 Access。默认将勾选的角色填为同一个 InputLock，只有选择委派时才需输入其他地址。不要自动打开未勾选的增发权限。
- [ ] 将这些描述符同笔写入创建输出即可。它们都是可选的 Meta 字段，无需另建角色 Cell。一个锁可以承担当笔交易所需的多项授权。角色置空代表当前无人可执行该项业务，不能隐式回退到 Admin。
- [ ] 确认页列出实际角色、地址及占用容量。一个地址兼任多个角色仍要逐字段编码。更换 Admin 不会自动更新其他角色，需按用户选择同步改派。

### 权限与交接

- [ ] 创建表单增加 Admin，编码沿用其他权限的可选描述符。InputLock 示例为 `{ kind: 0, hash: owner.hash() }`，使用完整锁脚本哈希。无 Admin 时确认角色永久固定且不可回收 Meta。此时 xUDT 禁止设置 Access、暂停或启用名单。
- [ ] 按[角色权限表](authority-design.md)更新 `permission()`、`authorization()` 和交易构建器。Mint 仅负责后续增发和 tracked 协议减供，移除对其他操作的回退。更新资料需要 Metadata。任免角色、修改扩展、暂停及恢复当前 xUDT、原样重建及回收 Meta 用 Admin。不要添加永久停发位。
- [ ] 名单启用、关闭、黑白切换、增删条目和拆合均由 Access 授权。创建时初始暂停需要输出 Admin，启用名单需要输出 Access，二者同时设置时两项都要验证。只预设角色不启用这些状态时无需额外授权。
- [ ] 区分“暂停该资产”和“关闭名单”。bit 3 单独表示全局暂停。暂停或恢复由当前 Admin 消费 Meta，仅设置或清除该位，不需要 Access 或分片。tracked 无名单时为 `0x01 → 0x09 → 0x01`，启用白名单时为 `0x07 → 0x0f → 0x07`。恢复后原名单仍生效。暂停阻止该资产的转账与后续增发，协议减供和持有人全部销毁沿用原规则。
- [ ] bit 1 表示启用名单，bit 2 表示白名单。关闭时同时清除这两位，保留 bit 3。若同时变更名单模式和暂停状态，则必须同时证明输入 Admin 与输入 Access。
- [ ] Access 为空时只禁用名单操作，保留 Admin 任命、暂停及恢复入口。撤销 Access 不会自动解除暂停或关闭名单。若名单限制仍然阻止转账，需要另行任命 Access 处理名单。回收零供应 Meta 时由 Admin 一并消费全域分片。
- [ ] 交接只改 Admin，使用旧 Admin 授权，无须接收方共同证明。独立展示新管理员地址、锁脚本与哈希，并提示填错可能无法恢复。旧管理员持有的其他角色不会自动变更。业务角色可清空后重新任命，撤销 Mint 时显示“当前无法增发和协议减供”。
- [ ] 组合操作分别按输入角色检查。在同一笔中授予角色不能用该新角色通过检查。推荐分笔任命、等待确认后刷新 live Meta 和权限。签名前显示状态 Cell 容量差额和 CKB 去向，授权更新没有新增容量保护。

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
- [ ] 普通拆合使用当前 Meta CellDep 和 access_authority。转账和协议减供取输入与输出持有人，后续增发只取输出，纯持有人全部销毁沿用原豁免。按完整 lock script hash 找片，对当前 live outpoint 去重后按 start 排列 CellDep。可以省略未涉及区间，不能乱序或重叠。名单输入、输出不能充当证明。白名单查存在，黑名单查不存在。并发拆合后重新取片、计算证明并预览。
- [ ] 启用要求全域输出，黑白切换要求全域输入和输出，关闭要求全域输入且无名单输出，以上模式改变不混入同资产 token。启用状态下回收 Meta 仍要求 tracked、供应为零、admin_authority、无绑定 token 输出、全域名单输入且无绑定名单输出。

## 四、实测规模与回收策略

下表为独立 OffCKB 0.5.1、CKB 0.208.0 的 **release 实签并确认** 数据，包含 secp256k1 账户签名和真实状态锁。字节数从签名交易序列化得到，cycles 从节点的 `get_transaction` 读取。257 片样本沿一条路径拆至 256 位，每片一条。4096 条样本单独测试，均匀分为两片再合并。

| 操作 | 交易字节 | cycles |
| --- | ---: | ---: |
| 仅拆左侧至 17 位，全域共 18 片 | 4,930 | 1,939,521 |
| 两份 CellDep 跨片转账 | 1,074 | 1,764,461 |
| 跨片协议减供 / 再增发 | 1,512 / 1,512 | 1,884,510 / 1,908,524 |
| 启用 257 片 | 74,476 | 8,769,521 |
| 黑转白 257 片 | 85,784 | 14,622,415 |
| 关闭 257 片 | 12,282 | 7,748,362 |
| 回收零供应 Meta 和 257 片 | 11,960 | 6,159,382 |
| 4096 条无损拆分 | 132,160 | 3,050,601 |
| 4096 条无损合并 | 131,950 | 3,063,565 |

[调试测试](../tests/src/tests/access_list/scale.rs) 使用 ckb-testtool 的 debug 锁和模拟输入，不含真实签名和节点交易池检查。17、64、257 片模式切换分别为 6,199 / 21,709 / 85,399 字节，7,218,511 / 21,746,686 / 81,434,875 cycles。16 个输入各 2560 条的关闭测试共读 40,960 条，交易仅 1,293 字节但耗费 292,985,657 debug cycles。不得用 debug 成本预测 release 费用。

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

共享库分别通过 19、23 项，集成测试 232 项在默认并发和单线程下均通过。全仓 Clippy 在未改动的 `tests/plugins/dl-allow/src/main.rs:27` 因 `clippy::not_unsafe_ptr_arg_deref` 失败。排除该测试插件执行 `make clippy CARGO_ARGS="--workspace --exclude dl-allow"` 通过，仍有生成绑定等警告。

本次在固定镜像 `docker.io/cryptape/llvm-n-rust@sha256:bafaf76d4f342a69b8691c08e77a330b7740631f3d1d9c9bee4ead521b29ee55` 上执行 `./scripts/reproducible_build_docker --update`。审核 xudt-meta 的校验变更后，另一干净目录用相同 Git 归档和生成的校验文件独立执行 `./scripts/reproducible_build_docker`，五项均 OK。复验已提交版本只运行后者。脚本仍需 Rust 和 Cargo 依赖源。

### 独立链自动化

[tests/offckb.cjs](../tests/offckb.cjs) 在仓库根执行。使用 Node.js 24、`@ckb-ccc/core@1.25.1`、`@offckb/cli@0.5.1`，可通过 `NODE_PATH` 指向已有模块目录。设置 `CKB_BIN` 为本机 CKB 0.208.0 可执行文件路径，`ALWAYS_SUCCESS` 为上表真实状态锁文件路径，然后运行下列命令。

```bash
node tests/offckb.cjs
```

测试用 OffCKB 内置 devnet 模板、创世配置和测试账户，直接启动缓存的 CKB，使用 `build/offckb-*` 新目录及本机 19141/19142/19143 端口。仅在新副本开启 IntegrationTest RPC 出块，校验创世块、发布文件及锁哈希，再部署并读取 live cell。结束后停止专用节点。无需启动或重置原 OffCKB 链。

本次 43 笔交易确认，27 笔按预期拒绝。两种资产均完成单方交接、撤下和恢复 Mint、交回 Admin、再发行。两种资产合计拒绝 16 笔精度、上限和角色越权交易。白名单缺证明（61）和逆序（60）各拒绝一次。

xUDT 名单与暂停验证中 Alice 持有 Admin 和 Mint，Bob 持有 Access。Bob 尝试暂停及恢复均被拒绝（51）。Alice 成功暂停，并在撤销 Access 后直接恢复。再次授权后 Bob 完成名单启停、拆合、黑转白，并在另一资产创建时启用 257 片。Alice 单独尝试启用、拆分、切换和关闭名单均失败（51）。无名单和有有效白名单证明两种情况下，暂停中转账都被拒绝（45）。Alice 恢复后原分片可直接用于跨片转账。仅持有 Access 的 Bob 回收 Meta 被拒绝（51），Alice 可单独回收零供应 Meta 和 257 片。

以下交易哈希仅用于核对本次本地记录。

- sudt rotate to Bob `0x5d2599229f7184d5d8b575860be95ee06194bfcf9115fecfbdbacdfe84e485f3`
- xudt rotate to Bob `0x200026d83ca2007d9f0051e119488e31b67682ab72aa2c5bfdb50ba5413a1be8`
- xudt restore mint `0x348fded1e9aa3bd6cdeb35477f107b513cbc0a6adb4901f1b8c51a7305282f2c`
- Admin 暂停 `0xa9015cf77d2bfcd4e575b75aabb1ba579c10baa01a50ff8b960158c51e471d39`
- Admin 重新任命 Access `0x463f8b0caab0921db6f4c896c902b67cd9d23765b2313c1646dd6b4ea9567d46`
- Admin 在无 Access 时恢复 `0xb44c7b541a6a37b378875227d3d2fefbab3cd7eaedc298675f7458e2e52002f2`
- 跨片转账 `0x17a7b47cb1ea1f2fd7f871c1c69f4900f270d4eea5a9f9a1ee9ae3ac4cbcc70f`
- 257 片切换 `0x4b156e778c2e30b5448c6d3cdad42237cea9b29e4832237bc1b99aac5641bd86`
- 257 片回收 `0xfd972fcf479d5380521016ab017fd5b185318c12969ce2fd8f00a03ce9647935`
