# standard-udt-contracts

Rust implementations of sUDT, sUDT metadata, xUDT, xUDT metadata, and xUDT
AccessList contracts for CKB.

This repository contains the on-chain scripts, shared metadata types, shared
script utilities, and ckb-testtool integration tests used to validate the
contracts as a coordinated token system.

## What Is Included

- `sudt`: sUDT type script.
- `sudt-meta`: metadata type script for sUDT.
- `xudt`: xUDT type script.
- `xudt-meta`: metadata type script for xUDT.
- `access-list`: access-list shard type script used by xUDT.
- `lib/types`: shared Molecule-backed metadata and access-list parsers.
- `lib/script-utils`: shared script-side helpers for authorities, supply
  deltas, token cell scanning, and error conversion.
- `tests`: integration tests and helper scripts using `ckb-testtool`.

## Repository Layout

```text
contracts/
  access-list/     AccessList shard lifecycle and full-domain validation
  sudt/            sUDT token type script
  sudt-meta/       sUDT metadata type script
  xudt/            xUDT token type script
  xudt-meta/       xUDT metadata type script
lib/
  script-utils/    Shared no-std script helpers
  types/           Shared metadata schemas, generated Molecule types, parsers
tests/
  plugins/         Dynamic-linking and spawn test fixtures
  src/             ckb-testtool integration tests and builders
scripts/
  ckb-data-hash    Helper used by the Makefile to pass dependent code hashes
  find_clang       Helper used for C/RISC-V plugin builds
```

## Contract Responsibilities

### `sudt-meta`

`sudt-meta` owns the lifecycle and invariants of an sUDT metadata cell.

It validates:

- type-id creation for new metadata cells;
- metadata uniqueness inside the type script group;
- output metadata lock whitelist;
- sUDT metadata decoding and size limits;
- immutable supply-tracking mode;
- initial tracked supply on creation;
- supply delta consistency on update;
- zero-supply metadata destruction in tracked-supply mode;
- admin-controlled roles or individual handovers when Admin is absent;
- metadata field changes;
- metadata authority checks for display fields.

It does not validate transfers or token ownership. Those are handled by `sudt`.

### `sudt`

`sudt` owns token cell movement for a single sUDT type.

It validates:

- ordinary transfers;
- mint classification and untracked-supply mint authority;
- tracked mint coordination with the current metadata input.

For equal or decreasing amounts, sUDT accepts the movement after checking
the amounts. A consumed tracked Meta enforces protocol burn accounting.

For subsequent tracked mint, `sudt` requires the matching metadata input.
On tracked supply updates, `sudt-meta` validates the delta and requires
the input Mint role. Initial issuance uses the creation checks.

An sUDT metadata cell can be destroyed to reclaim CKB only when supply tracking
is enabled, `current_supply` is zero, and `admin_authority` authorizes the
transaction.

### `xudt-meta`

`xudt-meta` owns xUDT metadata, access-mode configuration, pause state, and
extension configuration.

It validates:

- type-id creation for new metadata cells;
- metadata uniqueness inside the type script group;
- output metadata lock whitelist;
- xUDT metadata decoding and size limits;
- immutable supply-tracking mode;
- initial tracked supply on creation;
- supply delta consistency on update;
- zero-supply metadata destruction in tracked-supply mode;
- access mode transitions;
- pause-state changes;
- access authority changes;
- extension list changes;
- role checks for governance, supply and display fields;
- a bound AccessList output on initial activation or later enablement;
- a bound AccessList input on mode replacement, disablement or reclamation
  of active metadata.

The first matching type hash ensures that `access-list` runs. That script
checks the complete shard group and authorizes the list operation. Changing
the Access role itself still requires authorization in `xudt-meta`.
The `xudt` script verifies individual transfer proofs.

### `xudt`

`xudt` owns token cell movement for a single xUDT type.

It validates:

- ordinary transfers;
- mint classification and untracked-supply mint authority;
- protocol-burn classification;
- user destruction;
- paused mode;
- whitelist and blacklist checks;
- access-list inclusion and non-inclusion proofs;
- extension execution;
- tracked supply coordination with current metadata context.

A negative delta with a tracked Meta input is a protocol burn. The Meta
script checks the delta and requires Mint. Otherwise it is holder destruction
and does not restore tracked minting capacity. For xUDT, a positive remaining
output sum still triggers transfer checks. A zero output sum can bypass those
checks even when zero-amount token outputs exist.

A separate xUDT cleanup rule handles a zero input sum. If there are no
same-token outputs, a holder can consume empty cells even after Meta
reclamation. Any zero-valued output keeps a zero-to-zero operation on the
transfer path. A mode change still forbids same-token cells of any amount.

An xUDT metadata cell can be destroyed to reclaim CKB only when supply tracking
is enabled, `current_supply` is zero, and `admin_authority` authorizes the
transaction. Neither Meta may be reclaimed with bound token outputs.
If access mode is enabled, the transaction must also consume
full-domain AccessList inputs and leave no AccessList outputs bound to the
destroyed metadata cell.

### `access-list`

`access-list` owns AccessList shard structure and shard lifecycle.

It validates:

- AccessList shard decoding;
- shard range validity and full 256-bit closed boundaries;
- sorted and unique entries;
- entries staying inside the shard range;
- create, update, split, merge, and destroy lifecycle operations;
- same-contiguous-coverage consistency for partial updates;
- full-domain requirements for AccessList creation, mode replacement, and
  active-mode destruction;
- access for all live list operations, admin only for metadata reclamation.

The token and metadata scripts use AccessList cells, but they do not own the
linked-list/shard invariants. Those invariants belong to the `access-list` type
script.

An active list can start as one full-domain cell. Builders can call
`AccessListShard::split` on just the hot range and `merge` on adjacent shards.
These helpers preserve entries. Before switching modes or disabling a list,
merge adjacent sparse ranges in stages under the current mode. The final
transaction still needs full coverage. Dense lists may exceed transaction
limits even after merging. Each shard holds at most 4096 entries.
Use the complete lock hash, including for mixed-depth CellDep proofs. See
[deployment and integration notes](docs/integration.md) for limits and examples.

For ordinary AccessList updates, input shards and output shards must cover the
same continuous range. Within that range, entries may be inserted or removed
while shards are split or merged in the same transaction.

For live inputs, `access-list` reads the 80-byte header, checks the total
length, entry count and range, and joins adjacent intervals. Each live input
already passed the same type script's full checks when created. Every output
is checked in full, including entry bounds, strict ordering and uniqueness.
Keep this invariant when changing script identity or deployment policy.

## Metadata Model

Metadata is encoded with Molecule schemas under `lib/types/src/schemas`.
The Rust-facing parsed types live under `lib/types/src/metadata`.

### Metadata wire order

Both tables start with `config_flags`, `decimals`, `current_supply`,
`max_supply`, `admin_authority`, `mint_authority` and `metadata_authority`.
xUDT adds `access_authority` and `extensions` next. Both end with
`name`, `symbol`, `uri` and `extra_data`. This is a breaking change
even for deployments with the same field count.

### Size Limits

The shared type parser enforces these limits:

- metadata name: 1024 bytes;
- metadata symbol: 128 bytes;
- metadata URI: 2048 bytes;
- metadata extra data: 16 KiB;
- extensions: 16 entries;
- access-list shard entries: 4096 entries.

The extension limit is intentionally small. Each xUDT extension is an
additional script execution on every covered token operation, so token designs
that need many independent checks should normally aggregate policy inside one
extension script instead of appending many small extensions.

## Config Flags

Config flags are defined in `lib/types/src/metadata/config.rs`.

| Bit | Constant | Applies To | Meaning |
| --- | --- | --- | --- |
| `0b0000_0001` | `CONFIG_SUPPLY_TRACKED` | sUDT, xUDT | Track total supply in metadata. |
| `0b0000_0010` | `CONFIG_ACCESS_ENABLED` | xUDT | Enable AccessList checks. |
| `0b0000_0100` | `CONFIG_ACCESS_WHITELIST` | xUDT | Interpret AccessList as a whitelist. Without this bit, enabled access mode is blacklist mode. |
| `0b0000_1000` | `CONFIG_PAUSED` | xUDT | Reject transfers and subsequent mint. Allow full holder destruction and authorized protocol burns. |

sUDT only accepts `CONFIG_SUPPLY_TRACKED`. xUDT accepts all four flags. xUDT
rejects whitelist mode unless access mode is enabled.

## xUDT Extensions

xUDT extensions are optional validation hooks stored in xUDT metadata. They are
configured through `xudt-meta` and executed by `xudt` during token operations.

The metadata extension list contains up to 16 entries. Each entry has:

- an extension type, using the same ordering as authority locations:
  - `0 = InputLock`;
  - `1 = InputType`;
  - `2 = OutputType`;
  - `3 = DynamicLinking`;
  - `4 = Spawn`;
- a CKB script. For presence extensions, the script hash is the required
input/output script hash. For executable extensions, the script locates and
  configures the extension code, and its args are passed as extension data.

The extension list must be sorted by `(extension_type, script_hash)` and must
not contain duplicates. Changing the extension list requires admin authority.

Presence extensions do not execute extra code. `xudt` only requires that the
transaction contains the configured script hash in the matching source:

- `InputLock`: input lock scripts;
- `InputType`: input type scripts;
- `OutputType`: output type scripts.

The matching input or output script is then executed by normal CKB transaction
validation. Cell dep scripts and output lock scripts are not presence extension
types because they are not executed by CKB as part of the transaction's script
groups.

Executable extensions are `DynamicLinking` and `Spawn`. `xudt` executes all
configured extensions in order for:

- transfer: `operation = 0`, `mint_authority_checked = none`;
- subsequent mint: `operation = 1`, `mint_authority_checked = checked`;
- protocol burn: `operation = 2`, `mint_authority_checked = none`.

Initial issuance in the creation transaction skips the ordinary xUDT pause,
holder proof and extension checks. The Meta creation rules still apply.
Full holder destruction skips extensions. Partial holder destruction with
a positive remaining output sum follows transfer policy.

Dynamic-linking extensions must export:

```c
int udt_validate(
    const unsigned char *script_hash,
    unsigned char operation,
    unsigned char extension_index,
    const unsigned char *extension_data,
    unsigned long extension_data_len,
    unsigned char mint_authority_checked
);
```

Both dynamic entry points (`udt_validate` and `udt_authorize`) return C
`int` (Rust `core::ffi::c_int`). Only a full-width zero accepts the call. Any non-zero return
value, missing extension code, load failure, spawn failure, or malformed
extension metadata rejects the xUDT transaction.

Spawn extensions receive four argv values:

```text
operation extension_index hex(extension_data) mint_authority_checked
```

`mint_authority_checked` is encoded as:

- `1`: mint authority was checked for the current mint path;
- `0`: reserved and never emitted by the current contracts;
- `2`: no mint-authority context is available.

## Supply Tracking

Supply tracking is optional and fixed at token creation time.

- Untracked supply: `CONFIG_SUPPLY_TRACKED` is unset and `current_supply` must
  be zero.
- Tracked supply: `CONFIG_SUPPLY_TRACKED` is set and `current_supply` must match
  the token delta validated in the transaction.

Choose `decimals` at creation. Both metadata scripts reject any later change
with error 37, even during an authorized mint or metadata edit. Keep this
field read-only in update forms and preserve the original byte in every update.

The optional cap follows current supply. Only tracked assets may set a cap.
The cap is immutable, including its presence. It bounds initial and subsequent
`current_supply` in base units. Zero forbids issuance. An empty option means
uncapped. Protocol burns restore headroom, holder destruction does not.
Select codecs by deployment. The decoder accepts only the current wire order.
Existing assets keep their original scripts and codec.

For tracked supply:

- subsequent mint increases supply and requires `mint_authority` through the
  matching metadata update;
- protocol burn decreases supply and requires `mint_authority` through the
  matching metadata update;
- user destruction does not reduce `current_supply`;
- metadata destruction requires tracked supply, zero `current_supply`,
  `admin_authority` and no bound token outputs;
- changing `current_supply` directly without matching UDT cell deltas is
  rejected by the metadata script.

For tracked tokens, consuming the matching Meta input with a negative delta
selects protocol burn. Without it, holder destruction leaves supply unchanged.

Clearing Mint disables subsequent issuance and protocol burn. Only an
existing admin can reappoint Mint. There is no separate permanent issuance switch. For an
initial distribution with no future mint, omit both admin and mint at creation.

## Access Modes

xUDT access mode is controlled by `xudt-meta` metadata flags and enforced by the
combination of `xudt` and `access-list`.

Supported states:

- disabled: no AccessList checks;
- blacklist: access enabled, whitelist bit unset;
- whitelist: access enabled, whitelist bit set.

Whitelist and blacklist use the same AccessList shard structure. They differ
only in how `xudt` interprets holder membership:

- whitelist: checked holder locks must be included in the AccessList;
- blacklist: checked holder locks must not be included in the AccessList.

Transfers, protocol burns and subsequent mints check the holder locks of
every xUDT input and output in the group. A pure mint has only recipients
to prove. A mint that spends existing tokens also needs the senders' proofs.
Capacity-only funding inputs are outside the token group. Full holder
destruction remains available even if the holder is excluded.

Both token scripts read matching Meta inputs first. Only when no matching
input exists do they consult CellDeps. A malformed or duplicate input fails
validation. AccessList uses a Meta CellDep only for edits with neither a
matching Meta input nor a matching Meta output.

Creating an active access mode, destroying an active mode, and switching between
whitelist and blacklist require full-domain AccessList coverage where relevant.
Ordinary AccessList updates can touch only the shard nodes being updated; the
`access-list` type script validates that the consumed and produced shard sets
cover the same continuous range and prevents overlap or ordering violations.
Destroying xUDT metadata while access mode is enabled additionally requires
full-domain AccessList inputs and forbids bound AccessList outputs.

xUDT token movement reads AccessList proofs from CellDeps only. Same-meta
AccessList inputs or outputs are not proof sources; they may appear in the same
transaction when their own AccessList state transition is valid. Matching
CellDep proof shards must be ordered by range and non-overlapping. The xUDT
script indexes proof shards by `start`, `end`, and `dep_index`, then loads full
shard entries only for shards that cover checked holder locks.

## Authorities

Authority values are encoded in metadata and interpreted by shared script
utilities.

Supported authority types:

- `InputLock`: the referenced script hash must appear as an input lock;
- `InputType`: the referenced script hash must appear as an input type script;
- `OutputType`: the referenced script hash must appear as an output type script;
- `DynamicLinking`: the referenced executable script is loaded through dynamic
  linking and asked to authorize;
- `Spawn`: the referenced executable script is spawned and asked to authorize.

Each changed field is checked against the input roles. A role assigned in
the output cannot authorize that transaction. One descriptor can hold multiple roles.

- `admin_authority` assigns and revokes business roles, rotates the admin,
  approves unchanged metadata spends and reclaims eligible zero-supply metadata.
  On xUDT it also pauses and resumes the asset, controls extensions, and
  reclaims shards with the metadata.
- `mint_authority` authorizes subsequent mint and tracked protocol burn.
- `metadata_authority` edits name, symbol, URI and extra data.
- `access_authority` enables, disables and switches lists, maintains entries,
  and splits and merges shards. Only the admin can toggle the global pause.

The input admin alone may rotate or clear Admin and assign, replace or
revoke business roles. A missing admin proof never delegates that power.
If the input has no admin, each existing business role can transfer or
clear itself. Changing several roles requires every affected input role.
Recipients need no separate approval. An empty role stays empty without
an admin. A role transfer and a business operation in one transaction
both use the original authorities.

Omitting or clearing Admin is irreversible. It freezes extensions and pause
state and prevents unchanged Meta spends and reclamation. Renouncing while
paused prevents any future resume. Without Admin, clearing Access while
a list is active leaves that policy permanently in force.

xUDT may have Access without an admin. Starting with an active list requires
output Access authorization and full-domain outputs. Starting paused requires
output Admin authorization. Updates check each affected input role, including
when roles change in the same transaction. See [role rules](docs/authority-design.md).

DynamicLinking and Spawn authorities and extensions accept only Data (0),
Type (1), Data1 (2) and Data2 (4). Metadata validation checks these bytes
before storage. Verify code availability and behavior separately.

Contracts use the shared `AuthorityVerifier` from `lib/script-utils` to perform
authority checks. A validation path reuses one verifier so repeated authority
requirements are cached instead of re-scanning cells or re-running executable
authority code. Consuming a metadata or AccessList state cell requires an
applicable authority even for a no-op update. Transaction builders choose
how to fund state cells and where to send released CKB. Review the amounts,
recipient locks and fee before signing.

## Build Prerequisites

The project uses the Rust toolchain pinned in `rust-toolchain.toml`.

Install the RISC-V target before building contracts:

```bash
rustup target add riscv64imac-unknown-none-elf
```

The Makefile also expects a usable Clang toolchain for C-based test plugins.
`scripts/find_clang` is used to locate the available Clang binary.

## Build

Build all contracts and test plugins in debug mode:

```bash
make build MODE=debug
```

Build all release binaries:

```bash
make build MODE=release
```

`MODE=release` is the default, so this is equivalent:

```bash
make build
```

Build output is written to:

- `build/debug/` for debug mode;
- `build/release/` for release mode.

The top-level Makefile builds dependent contracts in order and passes code
hashes automatically:

- `sudt-meta` receives `SUDT_CODE_HASH`;
- `xudt` receives `ACCESS_LIST_CODE_HASH`;
- `xudt-meta` receives `XUDT_CODE_HASH` and `ACCESS_LIST_CODE_HASH`.

To build a single contract and its required dependencies:

```bash
make build MODE=debug CONTRACT=xudt-meta
```

## Debug And Release Differences

When `MODE=debug`, the Makefile adds:

```text
-C debug-assertions
```

This enables Rust `#[cfg(debug_assertions)]` code inside the contract binaries.
The contracts use this only for test-oriented allowances such as accepting the
ckb-testtool always-success lock code hash in output metadata or AccessList
locks.

Release builds do not include those debug-only branches.

## Test

Build the matching contract binaries before running integration tests:

```bash
make build MODE=debug
MODE=debug make test
```

To show test output:

```bash
MODE=debug make test CARGO_ARGS="-- --nocapture"
```

The test target checks for required binaries under `build/{debug,release}` and
prints a hint if they are missing. The `MODE` value used for tests must match
the build output directory you want the tests to load.

Run Cargo checks directly when you do not need on-chain binaries:

```bash
make check
make clippy
make fmt
```

## Reproducible Builds And Checksums

Generate native SHA-256 checksums for the selected build mode:

```bash
make checksum MODE=release
```

The checksum file is written to:

```text
build/checksums-release.txt
```

Use `MODE=debug` to generate debug checksums instead.

For release verification in a pinned Docker environment, use:

```bash
./scripts/reproducible_build_docker --update
./scripts/reproducible_build_docker
```

The first command rebuilds release artifacts in the pinned
`cryptape/llvm-n-rust` image and updates the root `checksums.txt`. The second
command rebuilds in the same environment and verifies `checksums.txt`.

The Docker image is pinned by digest in `scripts/reproducible_build_docker`, so
LLVM tools such as `clang`, `llvm-ar`, and `llvm-objcopy` come from an
immutable image. Rust toolchain components and Cargo dependencies are still
resolved by `rustup` and Cargo inside the container, using `rust-toolchain.toml`
and `Cargo.lock`; this is a reproducible Docker build path, not a fully
hermetic offline build.

The reproducible build runs the same top-level checksum target. The build still
compiles test plugin fixtures for integration-test compatibility, but
`checksums.txt` records only release contract binaries. `CLANG` and `OBJCOPY`
can be overridden when the local LLVM tools use different names.

## Development Notes

- Contract code is `no_std` for on-chain builds.
- Shared parsers should live in `lib/types` when both contracts and tests need
  the same metadata interpretation.
- Shared script-side logic should live in `lib/script-utils` when multiple
  contracts need the same CKB cell-scanning or authority behavior.
- Type scripts should validate their own state invariants. Consumers should
  check only the proofs or facts they need from another type script.
- Keep debug-only test allowances behind `#[cfg(debug_assertions)]` so they are
  not included in release binaries.

## License

No license file is currently included in this repository.
