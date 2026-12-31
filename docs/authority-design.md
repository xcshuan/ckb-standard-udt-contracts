# Admin 与业务权限

本页适用于按配置、供应、角色、扩展和展示字段排序的新版 sUDT 和 xUDT。旧部署仍按旧脚本执行。版本选择、编解码与验证记录见[前端接入清单](integration.md)。

## 谁能做什么

| 操作 | 所需权限 | 附加条件 |
| --- | --- | --- |
| 建币及同笔初始发行 | 创建路径，无须预先证明 Mint | 校验 Type ID、初始供应和上限。若初始暂停或启用名单，验证创建输出的 Access |
| 后续增发 | Mint | tracked 消费 Meta 并核对差额。untracked 可只读当前 Meta |
| tracked 协议减供 | Mint | 消费 Meta 和相应 token，仍须满足持有人锁 |
| 持有人自行销毁 | 持有人 | 不回补 tracked 发行额度，部分销毁仍受适用的转账规则约束 |
| 名称、符号、URI、extra_data | Metadata | 角色无权自行转授 |
| 任免 Mint、Metadata、Access 或转交 Admin | 当前 Admin | 只检查输入管理员，新管理员无需同笔参与 |
| 配置 xUDT 扩展 | Admin | 保留扩展类型、数量和去重检查 |
| 启停名单、切换黑白模式 | Access | 改变模式检查全域覆盖，不能混入同资产 token |
| 活跃名单同模式增删条目、拆分、合并、原样重建 | Access | 即使重写全域也要 Access，支持只读 Meta CellDep |
| 暂停 xUDT | Access | 阻止转账和后续增发 |
| 恢复 xUDT | Access | 暂停时协议减供和纯持有人全部销毁仍按原规则处理 |
| 原样消费并重建 Meta、回收 Meta | Admin | 回收须 tracked、零供应、无同资产 token 输出。活跃名单须全域消费且无名单输出 |
| 改变 decimals、供应跟踪模式、max_supply 或清空已有 Admin | 禁止 | 包括管理员操作 |

## 交接和撤权

1. 两种 Meta 均新增可选 Admin。创建时不设 Admin 就不能事后补设、改派角色或回收 Meta。xUDT 此时还要求 Access 为空、名单关闭、未暂停。预设扩展无法再改。建议创建表单默认明确选择管理员并单独确认无管理员模式。
2. 转交只需把管理描述符从 A 改为 B，交易用 A 授权。无需 B 的输入、签名或接受交易。确认后 A 仅保留其他明确赋予的业务角色。转交不会自动迁移这些角色。合约检查描述符结构，无法确认新地址可用。填错地址、丢失密钥或依赖不可用可能永久失去管理能力。
3. Admin 可清空业务角色并重新指定。Mint 为空时后续增发和协议减供都会停止。没有额外的永久停发开关。若建币时只需一次性分发且永不再授予 Mint，可同时省略 Admin 和 Mint，须接受无法回收或重新授权等限制。
4. 每项变动都要通过输入角色的验证。Admin 不能代替业务授权，但可先把业务角色授予自己，等确认后再操作。一次交易既改派 Mint 又增发需要输入 Admin 和输入 Mint。只改派时不需要原 Mint 同意。若同一描述符担任多个角色，可复用证明。
5. 建议将 Admin 设为独立治理锁。默认使用 InputLock 并提供相应输入。InputType、OutputType 只证明相应脚本出现，需核对它们实际执行的约束。动态链接和 Spawn 需提供目标代码依赖。授权角色不会绕过持有人锁。

## Access 的撤销和恢复

- 仅有 Admin 无法启停名单、更改模式、维护条目、拆合、暂停或恢复。只要保留 Meta，关闭名单仍要输入 Access。只有在合法回收 Meta 时，Admin 才能一并回收活跃分片。
- Admin 可任免 Access，撤销不会改变原名单或暂停状态。若暂停时撤销 Access，先由 Admin 独立任命可用的 Access，再由新 Access 消费已确认的 Meta 恢复。若一笔交易同时调整角色和访问状态，必须同时满足输入 Admin 和输入 Access。
- Access 能改变整个资产的流通条件。建议独立保管管理员和操作员密钥，界面显示当前名单模式、目标模式和受影响的持有人。

## 接入风险

状态锁仍使用允许的 always-success。授权业务更新时合约没有新增容量守恒要求。预览应分别展示 Meta 和分片的输入输出容量、释放的 CKB、接收锁和手续费。普通业务操作员有能力影响所消费状态 Cell 的剩余容量。若产品需要链上限制剩余 CKB 去向，需另行设计。

实现见 [sUDT Meta](../contracts/sudt-meta/src/update.rs)、[xUDT Meta](../contracts/xudt-meta/src/update.rs)、[创建检查](../contracts/xudt-meta/src/state/token.rs)、[名单授权](../contracts/access-list/src/entry.rs) 和[验证器](../lib/script-utils/src/authority.rs)。[独立链测试](../tests/offckb.cjs) 分别用两个账户验证转交、拒绝越权、撤销和恢复 Mint、Access 独立操作及 Admin 越权拒绝。
