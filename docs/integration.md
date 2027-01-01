# 合约变更与前端接入清单

当前发布构建使用源码提交 `489cb847621fe6dbb78266fb85600fa1062618d2`。相对 `557829a`，五份合约的 Data2 代码哈希均已变化。交易编码、授权规则和状态锁 args 策略不变。

## 一、部署版本和依赖

下表中的 **CKB data hash** 用作 `Data2` 脚本的 `codeHash`。文件完整性使用 [checksums.txt](../checksums.txt) 中的 SHA-256。A、B 仅记录本轮 OffCKB 临时链的测试部署，不能用作其他网络的 CellDep。

| 程序 | CKB data hash | 测试输出 | 编译时绑定 |
| --- | --- | --- | --- |
| sudt | `0xd6a7d35b5aa562d438c8135a7a44363a07fd521a392c0292fb8ce45d099d8805` | A[0] | 无 |
| sudt-meta | `0x3c8085dd34717533f0621f78a34503737fe4cbfc7be8ac50d3bcb0a44f93b770` | A[1] | sudt |
| always_success | `0x3b521cc4b552f109d092d8cc468a8048acb53c5952dbe769d2b2f9cf6e47f7f1` | A[2] | 已有状态锁，独立校验 |
| xudt | `0x6cc5fd86a67af5eae6900119f49267ef47bef75e4bdb3d11e04d89cefdf5e951` | B[0] | access-list |
| xudt-meta | `0xf513a46fefb0870bca87392384a53c1fbf5c46903c24c68947bf393546a89c80` | B[1] | xudt、access-list |
| access-list | `0xd717446a2376b1c6ce41789e82d202b610479de8f6c0cee2be8949d52f4412cc` | B[2] | 无 |

本次测试链创世块哈希为 `0xd4cef48181d67b02e518b4628aa094f6f48396e2b417d78fbe652a2e816bbf3d`。

- A 为 `0x21531fc9f6fd84b9b67aa418c566d8fe437d27e0121c745d72bf785f934b4db4`。
- B 为 `0xa0834cc4e199525775e72ddce4dc2b0bf2d4d78c9e1789102e68df33c6fc30ab`。
- Meta 的 args 仍为 32 字节 Type ID，用第一笔输入及 Meta 输出索引计算。Token 与 AccessList 的 args 均为完整 Meta type script hash。状态输出锁用表中 always_success，合约允许任意有效 args，测试中使用空 args。普通持有人用自己的锁。
- 组装时按执行的脚本加入代码 CellDep、输入锁依赖、实际授权和扩展依赖。只读状态另加当前 Meta 或名单证明的 live CellDep。消费 Meta 或名单输入时需要相应 type 代码及状态锁代码。不可把测试插件或 debug 专用锁当作发布依赖。

### 版本选择

- [ ] 新部署须同步五份程序的代码哈希和实际 outpoint，核对网络 genesis、脚本 hashType、代码 Cell 数据及编译时依赖。未知部署拒绝签名。
- [ ] 沿用 `557829a` 的 Meta 布局、权限和参数编码。旧部署的 Data2 资产不会原地升级，须保留旧版本的部署映射。不能依靠字段数、总长度或首偏移区分版本。
- [ ] 接入方分别固定源码版本和发布校验清单。部署前核对客户端构建脚本、扩展测试夹具和部署缓存。对照旧版本可读取 `git show 557829a:docs/integration.md` 和 `git show 557829a:checksums.txt`。

## 二、Meta 编码和供应上限

按 [Molecule Schema](../lib/types/src/schemas/metadata.mol) 的顺序定义字段。两张表的前七项和末四项共用，xUDT 把访问角色和扩展插在两组之间。配置与精度各一字节，后接当前供应与上限。这样可在读取长字符串前定位常用字段。本次未改变字段和编码。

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
- [ ] 错误按脚本及错误码展示。现行合约可返回的错误编号保持不变，已停用的编号不复用。共享库的 `ScriptError` 仅供内部分类，链上退出码由各合约映射。共享解析会先拒绝无效输出，故把上限降至低于供应时可先得到 35。

| 脚本 | 码 | 含义 |
| --- | --- | --- |
| 读取 Meta 的五个脚本 | 34 | 设置上限但未开启 tracking |
| 同上 | 35 | current_supply 超过 max_supply |
| 两个 Meta | 36 | 新增、删除或修改创建时的上限 |
| 两个 Meta | 37 | 创建后修改 decimals，即使已获授权也会拒绝 |
| 两个 Meta | 30 / 31 / 32 | 数据无效 / 供应差额或算术错误 / 修改跟踪模式 |
| 两个 Meta 和 access-list | 50 / 51 | 所需角色缺失 / 授权失败 |
| access-list | 60 / 61 | 单片数据无效 / 分片集合或覆盖无效 |
| xudt-meta | 60 / 61 | 指定一侧缺少绑定名单 Cell / 模式切换混入同资产 token |
| sudt、xudt | 41 / 42 / 43 | 缺少 Meta / 同一来源有多个匹配 Meta / tracked 增发缺少 Meta 输入 |
| xudt | 45 | Meta 状态不匹配，暂停时转账或增发会触发 |
| xudt | 60 / 61 | 证明数据或顺序错误、黑名单缺证明 / 访问被拒、白名单缺证明 |

DynamicLinking、Spawn 的角色和扩展仅接受 `hash_type` 为 0、1、2、4（Data、Type、Data1、Data2）。其他值在 Meta 解码时返回 30，即使该角色本次无需执行。该检查不保证依赖可用或插件逻辑正确。签名前仍须核验目标代码和参数。

创建即启用或后续启用时，`xudt-meta` 在输出中查找绑定名单。黑白切换、关闭或回收活跃 Meta 时，它在输入中查找。完整 Type Hash 必须匹配固定的 access-list 代码、Data2 和当前 Meta Type Hash 参数。仅提供 CellDep 无效。首次命中即停止查找，`access-list` 负责检查两侧分片和授权。Access 角色任免、暂停和 Meta 回收授权仍由 Meta 校验。

缺少绑定名单时，Meta 返回 60。存在绑定分片但缺少全域覆盖、切换缺少替换输出或回收仍有残留时，名单脚本返回 61。若两个脚本都会失败，应结合失败的脚本组解释错误码。

### 单人使用与分权

- [ ] 创建页面建议先收一个 Admin 地址，并让用户勾选需要的能力。后续增发和协议减供对应 Mint，编辑资料对应 Metadata，使用名单对应 Access。默认将勾选的角色填为同一个 InputLock，只有选择委派时才需输入其他地址。不要自动打开未勾选的增发权限。
- [ ] 将这些描述符同笔写入创建输出即可。它们都是可选的 Meta 字段，无需另建角色 Cell。一个锁可以承担当笔交易所需的多项授权。角色置空代表当前无人可执行该项业务，不能隐式回退到 Admin。
- [ ] 确认页列出实际角色、地址及占用容量。一个地址兼任多个角色仍要逐字段编码。更换 Admin 不会自动更新其他角色，需按用户选择同步改派。

### 权限与交接

- [ ] 创建表单增加 Admin，编码沿用其他权限的可选描述符。InputLock 示例为 `{ kind: 0, hash: owner.hash() }`，使用完整锁脚本哈希。无 Admin 时提示不能补设空缺角色或回收 Meta。xUDT 可独立设置 Access 并启用名单，初始启用须证明输出 Access 和全域覆盖。无 Admin 时不可初始暂停。
- [ ] 放弃时将输出 Admin 设为 None，由输入 Admin 授权。仅放弃时逐字段保留其余配置。组合变更仍验证各输入角色。签名前展示最终角色、扩展、名单和暂停状态。未授权放弃返回 51，放弃后尝试补设返回 50。确认后永久无法补设 Admin、修改扩展、切换暂停、原样重建或回收 Meta。保留的 Mint、Metadata、Access 可以自行交接或放弃。处于暂停或活跃名单没有 Access 时，须明确提示可能永久无法转账。
- [ ] 按[角色权限表](authority-design.md)更新 `permission()`、`authorization()` 和交易构建器。增发和 tracked 协议减供使用 Mint，更新资料使用 Metadata。修改扩展、暂停及恢复当前 xUDT、原样重建及回收 Meta 用 Admin。
- [ ] 每个发生变化的业务角色都按输入 Meta 选授权人。Admin 存在时只能由 Admin 任免，即使本笔同时放弃 Admin。Admin 未通过时不可回退。无 Admin 时使用该字段原持有人的证明，填入新角色或清空均可。缺少原角色返回 50，原角色验证失败返回 51。接收方无需单独签名。
- [ ] 无 Admin 时清空角色不可撤销。Mint 清空后无法再增发或协议减供，Metadata 清空后无法再编辑资料。名单仍启用时放弃 Access 将永久固定名单。若要退出名单，保留原 Access 授权并先行或同笔关闭。
- [ ] 名单启用、关闭、黑白切换、增删条目和拆合均由 Access 授权。创建时初始暂停需要输出 Admin，启用名单需要输出 Access，二者同时设置时两项都要验证。只预设角色不启用这些状态时无需额外授权。
- [ ] 区分“暂停该资产”和“关闭名单”。bit 3 单独表示全局暂停。暂停或恢复由当前 Admin 消费 Meta，仅设置或清除该位，不需要 Access 或分片。tracked 无名单时为 `0x01 → 0x09 → 0x01`，启用白名单时为 `0x07 → 0x0f → 0x07`。恢复后原名单仍生效。暂停阻止该资产的转账与后续增发，协议减供和持有人全部销毁沿用原规则。
- [ ] bit 1 表示启用名单，bit 2 表示白名单。关闭时同时清除这两位，保留 bit 3。若同时变更名单模式和暂停状态，则必须同时证明输入 Admin 与输入 Access。
- [ ] Access 为空时禁用名单操作。只有仍有 Admin 才能任命、暂停或恢复。撤销 Access 不会自动解除暂停或关闭名单。若仍有 Admin，可重新任命 Access 处理名单。回收零供应 Meta 时由 Admin 一并消费全域分片。
- [ ] 交接只改 Admin，使用旧 Admin 授权，无须接收方共同证明。独立展示新管理员地址、锁脚本与哈希，并提示填错可能无法恢复。旧管理员持有的其他角色不会自动变更。保留 Admin 时，业务角色可清空后重新任命，撤销 Mint 时显示“当前无法增发和协议减供”。
- [ ] 组合操作分别按输入角色检查。在同一笔中授予角色不能用该新角色通过检查。推荐分笔任命、等待确认后刷新 live Meta 和权限。签名前显示状态 Cell 容量差额和 CKB 去向，交易构造者自由选择容量分配，合约不限定剩余 CKB 接收方。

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
- [ ] 普通拆合使用当前 Meta CellDep 和 access_authority。转账、协议减供和后续增发均取同组输入与输出持有人。纯增发只有接收方需要证明，普通 CKB 资金输入不参与。即使 Mint 授权有效，也不能在增发时夹带被限制的同资产输入。同笔初发走创建校验，无需普通转账的名单证明、暂停检查和扩展。负差额且消费 tracked Meta 时为协议减供。其余负差额为持有人销毁，输出总量为零时豁免上述转账检查，包括存在零数量输出时。部分销毁仍走转账校验。按完整 lock script hash 找片，对当前 live outpoint 去重后按 start 排列 CellDep。可以省略未涉及区间，不能乱序或重叠。名单输入、输出不能充当证明。白名单查存在，黑名单查不存在。并发拆合后重新取片、计算证明并预览。
- [ ] 启用要求全域输出，黑白切换要求全域输入和输出，关闭要求全域输入且无名单输出，以上模式改变不混入同资产 token。启用状态下回收 Meta 仍要求 tracked、供应为零、admin_authority、无绑定 token 输出、全域名单输入且无绑定名单输出。

- [ ] 单独清理零数量 xUDT 时，保留持有人锁的正常授权，不生成同类输出。此时无须 Meta、名单或扩展。保留零数量输出的零进零出交易仍按转账检查。切换模式时禁止同笔出现同资产 Cell，包括零数量。
- [ ] sUDT 和 xUDT 使用匹配的 Meta 输入，仅在没有匹配输入时查找 CellDep。输入重复或损坏即拒绝。名单合约仅在没有匹配 Meta 输入及输出时使用只读 Meta。创建、更新、回收分别按输出 Access、输入 Access、输入 Admin 授权。
- [ ] 动态链接入口 `udt_authorize` 和 `udt_validate` 均返回 C `int`。返回 256 或 −256 也会拒绝。Spawn 退出码的约定不变。

## 四、实测规模与回收策略

五份 Release 合约总大小从 371,272 降至 370,928 字节，合计减少 344 字节。所有程序均使用相同的固定工具链和构建配置。

| 合约 | 557829a 字节 | 489cb84 字节 | 变化 |
| --- | ---: | ---: | ---: |
| sudt | 56,248 | 56,792 | +544 |
| sudt-meta | 69,072 | 68,512 | -560 |
| access-list | 76,816 | 75,744 | -1,072 |
| xudt | 89,120 | 91,640 | +2,520 |
| xudt-meta | 80,016 | 78,240 | -1,776 |

下表为独立 OffCKB 0.5.1、CKB 0.208.0 的 **release 实签并确认** 数据，包含 secp256k1 账户签名和真实状态锁。字节数从签名交易序列化得到，cycles 从节点的 `get_transaction` 读取。257 片样本沿一条路径拆至 256 位，每片一条。4096 条样本单独测试，均匀分为两片再合并。

使用同一份 `tests/offckb.cjs --compare-shards` 和同一创世配置分别启动两条临时链。旧版为 `557829a` 配套发布文件，新版为 `489cb84` 构建结果。每轮 61 笔确认，39 笔按预期拒绝。下表按交易标签对齐，签名后长度一致。变化率为（新版 − 旧版）÷ 旧版。

| 操作 | 交易字节 | 旧版 cycles | 新版 cycles | 变化 |
| --- | ---: | ---: | ---: | ---: |
| 启用单片白名单 | 1,380 | 1,835,577 | 1,837,811 | +0.12% |
| 关闭单片白名单 | 1,018 | 1,834,255 | 1,804,121 | -1.64% |
| 拆分根区间 | 1,152 | 1,724,447 | 1,721,988 | -0.14% |
| 左侧拆至 17 位（共 18 片） | 4,930 | 1,863,859 | 1,866,362 | +0.13% |
| 局部合并左侧 | 1,570 | 1,813,743 | 1,789,636 | -1.33% |
| 合并根区间 | 942 | 1,724,074 | 1,706,728 | -1.01% |
| 两份 CellDep 跨片转账 | 1,074 | 1,753,516 | 1,726,545 | -1.54% |
| 跨片协议减供 | 1,512 | 1,823,851 | 1,852,142 | +1.55% |
| 跨片再增发 | 1,512 | 1,821,164 | 1,843,592 | +1.23% |
| 创建零供应 Meta 并启用 257 片 | 74,432 | 4,858,154 | 4,793,714 | -1.33% |
| 启用 257 片 | 74,476 | 4,889,106 | 4,842,264 | -0.96% |
| 黑转白 257 片 | 85,784 | 6,646,155 | 6,509,888 | -2.05% |
| 关闭 257 片 | 12,282 | 3,534,931 | 3,529,620 | -0.15% |
| 回收零供应 Meta 和 257 片 | 11,960 | 3,263,038 | 3,262,140 | -0.03% |
| 启用单片 4,096 条 | 132,300 | 2,496,095 | 2,503,357 | +0.29% |
| 4,096 条无损拆分 | 132,160 | 2,371,451 | 2,370,242 | -0.05% |
| 4,096 条无损合并 | 131,950 | 2,366,619 | 2,364,943 | -0.07% |
| 关闭单片 4,096 条 | 1,018 | 1,833,981 | 1,806,132 | -1.52% |
| 启用 16 个空片 | 5,038 | 1,968,688 | 1,968,138 | -0.03% |
| 关闭 16 片共 40,960 条 | 1,678 | 1,947,407 | 1,903,698 | -2.24% |

40,960 条样本先启用 16 个空片，分 8 笔写入，每片 2,560 条，再全域关闭。末笔减少 43,709 cycles。257 片黑转白减少 136,267 cycles，跨片协议减供增加 28,291 cycles。

每个场景取一笔实签交易的总 cycles。局部拆合使用 Meta CellDep，不执行 xudt-meta。版本变化会改变交易哈希与签名，单次测量无法将这些波动归因于某个函数。

[调试测试](../tests/src/tests/access_list/scale.rs) 采用 ckb-testtool 的 debug 锁和模拟输入，不含真实签名和节点交易池检查。17、64、257 片模式切换分别为 6,199 / 21,709 / 85,399 字节，3,032,558 / 7,309,068 / 24,885,020 cycles。16 个输入各 2560 条的关闭测试覆盖 40,960 条，交易 1,293 字节，debug cycles 为 1,942,185。不得用 debug 成本预测 release 费用。

**内存与交易大小**。每片原始数据为 `80 + 32 × 条目数` 字节，满片 131,152 字节。密集输入测试的条目总量 1,310,720 字节超过 access-list 配置的 1,258,306 字节动态堆。access-list 对输入只读 80 字节头部，检查结构、总长、数量和区间，16 片共读取 1,280 字节头部。输入已在创建时通过同一 Data2 脚本的输出检查。每个新输出都要全量校验条目在范围内、严格升序且唯一。两侧仍检查顺序、相邻性和覆盖范围。xudt-meta 只查找绑定的类型哈希，不读取分片数据。xudt 保留与证明片数成比例的索引、两片缓存及 64 个锁一批的查证逻辑。以上是缓冲区分析与工作负载实测，未采集分配器峰值。

**操作限制**。257 片是已验证的样本规模。深度 256 不限制全域总片数。输入引用 outpoint，输出需要携带全部数据，例如 257 个满片光输出数据就有 33,706,064 字节。签名、脚本组、容量和其他依赖还会产生开销。不能保证任意名单都能在一笔交易切换或关闭。

1. 每次拆分前估算后续全域交易的大小、容量和 cycles，核对目标链及交易池配置，执行交易预检。示例节点 `max_tx_verify_cycles` 为 70,000,000，勿将其当成所有链的通用限额。
2. 若全域操作过重，先保持原模式，分批合并相邻稀疏片，或局部重新平衡。每步重新查询 live outpoint，校验覆盖及条目总集，再以一笔交易完成全域操作。本次实测先合并左侧局部片，再合并根区间，核对所有条目后成功转账并关闭名单。
3. 条目总数为 N 时，无损压缩至少需 `max(1, ceil(N/4096))` 片。满片合并不能缩减条目字节。新名单过大时优先评估能否一次建立所需策略。不要为拆批临时放开访问或静默删条目。若最小全域交易依然超预算，当前协议无法保证无损切换或回收，应在扩张前保留余量。没有新增分阶段切换协议。

## 五、构建和复验

本轮在 WSL/Linux 下从 `489cb84` 分别导出两份干净源码，保留 LF 和 scripts 执行位。使用 Rust 1.92.0、目标 `riscv64imac-unknown-none-elf` 和仓库内的 Molecule 生成代码。归档源码的 `Cargo.lock`（LF） SHA-256 为 `69b08fd0d462a2a7e4d545f75d7511b4f11e06816c4d9652b9a7f733f15ea725`。

```bash
cargo test -p standard-udt-types
cargo test -p standard-udt-script-utils
make build MODE=debug
MODE=debug make test
MODE=debug cargo test --locked -p tests -- --test-threads=1
MODE=debug cargo test -p tests access_list::scale -- --nocapture
cargo fmt --all -- --check
make clippy
cargo clippy --locked --workspace --all-targets
```

Debug 合约构建后，`MODE=debug cargo test --locked --workspace` 通过 306 项测试，包括 254 项集成测试、43 项共享库测试和 9 项合约单测。另在临时测试副本中，将测试锁替换为表中的生产白名单锁，加载本轮 Release 程序，254 项集成测试通过。

固定镜像为 `docker.io/cryptape/llvm-n-rust@sha256:bafaf76d4f342a69b8691c08e77a330b7740631f3d1d9c9bee4ead521b29ee55`。预取锁定依赖后，两次构建均离线执行，使用 `MODE=release` 默认配置、`CARGO_ARGS=--locked` 和 Makefile 的目标特性 `+zba,+zbb,+zbc,+zbs,-a`。第一份源码用 `./scripts/reproducible_build_docker --update` 生成清单，第二份只复制清单后执行 `./scripts/reproducible_build_docker`。五份程序逐字节一致，表中四处编译时依赖均与实际产物的 Data2 哈希匹配。复验时使用本页配套的 `checksums.txt`，勿用 `--update` 覆盖待核验的摘要。

### 独立链自动化

[tests/offckb.cjs](../tests/offckb.cjs) 在仓库根执行。使用 Node.js 24、`@ckb-ccc/core@1.25.1`、`@offckb/cli@0.5.1`，可通过 `NODE_PATH` 指向已有模块目录。设置 `CKB_BIN` 为本机 CKB 0.208.0 可执行文件路径，`ALWAYS_SUCCESS` 为上表真实状态锁文件路径，然后运行下列命令。

```bash
node tests/offckb.cjs
```

复测对照表时，在两个独立目录中分别放入旧版和新版的五份 release 文件及各自的 checksums.txt，两边使用本次测试脚本，依次执行 `node tests/offckb.cjs --compare-shards`。此模式仅执行两版共用的测试，跳过新增名单拒绝场景、额外角色交接、混合增发和零数量清理用例。对比每个标签的交易字节与 cycles。新版本还须运行上面的完整测试。

测试用 OffCKB 内置 devnet 模板、创世配置和测试账户，直接启动缓存的 CKB，使用 `build/offckb-*` 新目录及本机 19141/19142/19143 端口。仅在新副本开启 IntegrationTest RPC 出块，校验创世块、发布文件及锁哈希，再部署并读取 live cell。结束后停止专用节点。无需启动或重置原 OffCKB 链。

本次新版完整测试确认 80 笔，按预期拒绝 56 笔。拒绝场景包括无绑定名单启用（60）、覆盖不完整（61）、切换时缺少替换分片（61）和仅凭 Admin 代替 Bob 初始化名单（51）。

两种资产均完成单方交接、撤下和恢复 Mint、交回 Admin、再发行。非管理员放弃 Admin 均被拒绝（51）。两种 Meta 均拒绝不支持的可执行 Admin 脚本类型，xUDT 同样拒绝无效扩展（30）。白名单缺证明（61）和逆序（60）各拒绝一次。

sUDT 放弃 Admin 后可以继续增发，原 Mint 成功转交，新 Mint 成功放弃，旧 Mint 无权再操作（51），补设 Admin 和恢复空缺 Mint 均失败（50）。xUDT 暂停后放弃 Admin，补设 Admin 和恢复流通均失败（50），原 Access 仍可关闭名单，持有人仍可全部销毁。另一个零供应 xUDT 从创建起无 Admin，由 Access 启用并关闭名单，回收 Meta 失败（50）。

xUDT 名单与暂停验证中 Alice 持有 Admin 和 Mint，Bob 持有 Access。Bob 尝试暂停及恢复均被拒绝（51）。Alice 成功暂停，并在撤销 Access 后直接恢复。再次授权后 Bob 完成名单启停、拆合、黑转白，并在另一资产创建时启用 257 片。Alice 单独尝试启用、拆分、切换和关闭名单均失败（51）。无名单和有有效白名单证明两种情况下，暂停中转账都被拒绝（45）。Alice 恢复后原分片可直接用于跨片转账。仅持有 Access 的 Bob 回收 Meta 被拒绝（51），Alice 可单独回收零供应 Meta 和 257 片。

业务角色交接测试还验证了三种角色在有 Admin 时均无法单独放弃。无 Admin 时，Alice 和 Bob 分持 Mint、Access，任何一方都无法单独同时修改两个角色。Bob 将 Access 转给 Alice 后，旧持有人无法启用名单。Alice 启停名单后一次放弃两项权限，两者均无法恢复。另一资产的原 Metadata 可同笔转交并修改名称，新持有人只有在交接后才能编辑，放弃后同样无法恢复。

新资产仅将 Bob 加入白名单。Alice 持有 Mint，夹带自己被排除的持仓增发时被拒绝（61），只向 Bob 纯增发成功。关闭名单、分两笔减供至零并回收 Meta 后，原零数量 Cell 继续生成零数量输出被拒绝（41），不产生同类输出时可正常回收。

以下交易哈希仅用于核对本地记录。对照测试与完整测试使用不同的临时链，完整测试会额外消费账户输入。

**新版对照测试**

- cross-shard transfer `0x3fca987155e8a904cc66714c7879690969f6dc39cf882f20b3173dca13f4c0f7`
- merge left only `0x0eceac3c68bfc7052593da407feb91fa4f3ead014dbfc57905ea68dd8e887c31`
- merge root `0xd3be2a2d8e1f6fcb2f14c0e3b2fd7bc65ca5a18193311d77de0632187b244007`
- disable whitelist `0xd0f6acab384cd94f89629a678b2e08ba680270aa784a8b2e6faf66a2aca199b4`
- switch 257 `0x33cc1898db4dc6869ee790ee6bbdb8e2390d97dd481a7332a53f8f723adf892a`
- destroy with 257 `0xbe8cc4239017609cfe25f6fb5deae51bdd0b23d8b86d80d9f5637ba7dda3ba32`
- disable 40960 entries `0x84ee3b26be1c7abba91c192802a9622be0403bd00d3a3f5900ffb0a582235235`

**新版完整测试**

- sudt rotate to Bob `0xe91ca1ebe1d493efc7b21546d30c36c5c07351c84f36dd499f3727576ee8c4cb`
- sudt renounce admin `0xb8d603c86f20236dd3a25ab902cadfa027e95cfe38ec927c0dda0073cf529b68`
- sudt remint 10 `0xb4bbc0aae85a7874dc91df5329474775f3b8587a8d9d32cf05520904e8b77e17`
- sudt mint transfer `0xde138b7695cd7cf814201c89b0a101dcfa528cf77b68dc018b6012baeae5697b`
- sudt mint resign `0xb88d47c8c71ba58bf259246c35e9cab40556f107af78a0fe10a70ed84d8f1933`
- xudt rotate to Bob `0xcc2bf4476f9da90c94beb4475288e74fb08e195b69639b5806072d17b93a6c03`
- xudt restore mint `0x9fb034960e5d13657f083eb403daf296ad98240a64bf9d933a178fc31dbd6ae2`
- admin pause `0xe0b83990b4c24318693bbb5744406eee04a39123a2355639c0a59fda8f902748`
- restore access `0xe55cea976bc1f1845d6cfe633a40cd2d8ed6f1b7e6342b953a3231aff0d9b201`
- admin resume without access `0x4d27a0015ef8c6066eb94764e09f25bc3c5627e79e2f7644d25fdcf1f360ca32`
- renounce while paused `0x1eca06907a002c4417e86cee1ec097c86c578315836b2bc951d1181120ca5d7e`
- retained access disables list `0x418a9fe3a1224137996df2bccc649f2e28df3c0c3b58e08aaf0d03ea9082913c`
- create active list without admin `0xc25b3208b2fd7c8c4d97fdbfae991dddcea4fcb9697dfaa5fc27e4b3f7d98fda`
- access transfer `0x6103a9085898eb6af4ecc23efb4fb868a4929a5f8c8a9afa7b3ddebb00eb3446`
- new access enables `0x02b701b396fc0179d4de65e4ffabba18bdd813decf915a87f982fa7df58f9d51`
- mint and access resign together `0xf15358adf1c6ea01a02b50343e878edfc338585353134f6b65ef5bbfcb2ab730`
- outgoing editor transfers and edits `0xafd386b6bf5fd7295bb7244251fdaadd3af8871396487ee8a7d1e794e512e4f0`
- new editor edits `0x2eda557f990fbad901db27816b3a9a857b80c312b48980f4c5eb6f8f54d528ee`
- editor resigns `0x0e627115c9432bcdd8b162dd37b293237d75c58b32cf2e26d729d50400716169`
- pure mint to Bob `0xac14569d64dadca087ddfa6815095e2ca32521e50685bc906e07ae2229d73564`
- reclaim before zero cleanup `0x8d5d3bd1f227e3a044f2ad17658e929e8c59903eecc489c7d328df82257bd2f5`
- zero cleanup after meta reclamation `0x91ae8a44f9d8828fc5dbe6c38ff34232ad61a2261614179a022c05495a7ba598`
