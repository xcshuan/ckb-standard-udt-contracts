# Agent Development Guide

This guide is for coding agents working on this repository. It explains how to
change the project without breaking contract boundaries, test assumptions, or
CKB-specific build behavior.

Read this together with:

- `agents.md` for hard repository constraints;
- `README.md` for project overview and commands;
- `Architecture.md` for contract responsibility boundaries.

## First Principles

The repository implements multiple cooperating CKB type scripts. Most bugs come
from putting a check in the wrong script or duplicating another script's
responsibility.

Use these rules before editing:

- A type script validates the state it owns.
- Consumers validate only the fact or proof they need from another type script.
- Metadata scripts validate metadata state.
- Token scripts validate token movement.
- AccessList validates AccessList shard lifecycle.
- Shared libraries provide parsing and mechanics, not business-rule ownership.

When in doubt, identify the owner of the invariant before writing code.

## Working With The Worktree

The worktree may already be dirty.

Before editing:

```bash
git status --short
```

Do not revert changes you did not make. If unrelated files are dirty, leave
them alone. If a dirty file overlaps with your task, inspect it and work with
the existing changes.

Prefer focused commits:

- one behavior change per commit;
- documentation-only changes in their own commit when practical;
- avoid mixing refactors with semantic changes unless the refactor is required.

## Repository Map

```text
contracts/
  sudt/            sUDT token type script
  sudt-meta/       sUDT metadata type script
  xudt/            xUDT token type script
  xudt-meta/       xUDT metadata type script
  access-list/     AccessList shard type script
  meta_governance.rs  input role selection shared by both Meta scripts
  build_support.rs    host-only generation of pinned script hashes
lib/
  types/           Molecule-backed parsed metadata and AccessList types
  script-utils/    shared no-std script helpers
tests/
  src/             ckb-testtool integration tests
  plugins/         test extension and authority scripts
docs/superpowers/
  specs/           design notes
  plans/           implementation plans
```

New on-chain script crates should be generated through the repository template
flow. Do not hand-roll contract crate skeletons.

## Script Template Basics

On-chain script crates in this repository are based on
`ckb-script-templates`. Use the root Makefile wrapper instead of calling
`cargo generate` manually unless you have a concrete reason.

Generate a new contract under `contracts/`:

```bash
make generate CRATE=my-contract
```

What the wrapper does:

- calls `cargo generate` with the `contract` template from
  `https://github.com/cryptape/ckb-script-templates`;
- writes the generated crate under `contracts/<CRATE>`;
- appends the generated crate to the workspace `Cargo.toml`;
- moves generated template tests into the repository test layout when present;
- removes `.cargo-generate` template metadata after extraction.

The root Makefile exposes these knobs:

```text
CRATE        generated crate name
TEMPLATE     template name, default: contract
DESTINATION  output parent directory, default: contracts
```

Examples:

```bash
make generate CRATE=my-contract
make generate CRATE=my-plugin DESTINATION=tests/plugins
```

Only put production on-chain contracts under `contracts/`. Test-only scripts
belong under `tests/plugins/`, but they should still use the template flow so
their `Cargo.toml`, `Makefile`, `main.rs`, allocator setup, and target build
settings match the rest of the repository.

Generated contract crates usually contain:

- `Cargo.toml`;
- `Makefile`;
- `src/main.rs`;
- `src/lib.rs`;
- `src/entry.rs`;
- `src/error.rs`;
- a generated README stub.

Keep the template plumbing intact:

- do not replace `src/main.rs` unless the entry/allocator contract changes;
- put validation behavior in `src/entry.rs` and focused modules;
- add contract-local modules under `src/`;
- add shared parsing to `lib/types`;
- add shared CKB helper logic to `lib/script-utils`;
- update the root `Makefile` dependency ordering only when the new script needs
  another script's code hash at build time.

The per-contract template Makefile builds RISC-V binaries with:

```text
cargo build --target=riscv64imac-unknown-none-elf
```

The root Makefile is responsible for copying built binaries into
`build/<MODE>/` and passing dependent code hashes such as `SUDT_CODE_HASH`,
`XUDT_CODE_HASH`, and `ACCESS_LIST_CODE_HASH`.

Native simulators can be generated with:

```bash
make generate-native-simulator CRATE=my-contract
```

Do this only when the project needs a simulator package. Most contract changes
should be covered by script unit tests and `ckb-testtool` integration tests.

## Contract Responsibility Checklist

Use this checklist before moving validation logic.

### `sudt`

Owns:

- sUDT amount conservation;
- mint detection;
- untracked mint authorization after creation;
- metadata input checks for subsequent tracked mint.

A decrease passes the sUDT amount check. When a tracked Meta is consumed,
sUDT Meta validates the decrease and requires the input Mint role.

Does not own:

- metadata cell shape;
- metadata type-id creation;
- metadata authority;
- metadata output lock policy.

### `sudt-meta`

Owns:

- sUDT metadata type-id creation;
- metadata group uniqueness;
- metadata decoding and size limits;
- output metadata lock whitelist;
- immutable supply-tracking mode;
- tracked supply consistency;
- metadata field changes;
- admin, metadata and mint checks for metadata updates.

Does not own:

- token amount conservation;
- holder transfer rules;
- user destruction classification.

### `xudt`

Owns:

- xUDT amount conservation;
- mint detection;
- protocol burn detection;
- user destruction detection;
- paused-mode enforcement;
- whitelist and blacklist proof checks;
- extension execution;
- supply coordination with visible xUDT metadata.

Does not own:

- AccessList shard lifecycle;
- access-mode transition governance;
- metadata type-id creation;
- extension list governance.

### `xudt-meta`

Owns:

- xUDT metadata type-id creation;
- metadata group uniqueness;
- metadata decoding and size limits;
- output metadata lock whitelist;
- immutable supply-tracking mode;
- tracked supply consistency;
- pause-state governance;
- access-mode transition governance;
- access authority changes;
- extension list changes.

Does not own:

- individual transfer proof checks;
- AccessList shard insert/delete/split/merge details;
- token amount conservation.

### `access-list`

Owns:

- shard range validity;
- full 256-bit closed boundaries;
- entry sorting and uniqueness;
- entry range containment;
- create, update, split, merge, and destroy flows;
- local replacement consistency;
- full-domain create/replacement/destroy requirements;
- AccessList update authority.

Does not own:

- token transfer policy;
- whitelist vs blacklist interpretation during transfer;
- metadata supply state.

## Shared Library Rules

### `lib/types`

Put shared data interpretation here when both contracts and tests need it.

Good fits:

- Molecule schema wrappers;
- strict parsers;
- metadata size checks;
- config flag validation;
- authority shape validation;
- AccessList range and entry shape validation.

Avoid:

- transaction-specific business rules;
- CKB cell scans;
- contract-local error-code policy.

### `lib/script-utils`

Put shared script mechanics here.

Good fits:

- amount decoding;
- token delta scanning;
- authority checking mechanics;
- script hash matching;
- syscall error normalization.

Avoid:

- deciding when authority is required;
- deciding which contract owns an invariant;
- AccessList lifecycle policy;
- metadata update policy.

## Metadata Parsing

Use parsed types from `lib/types`.

Do not hand-parse Molecule tables in contracts or tests when a shared parser is
available. Hand parsing is acceptable only for deliberately malformed test data
where the point of the test is to bypass normal builders.

Preferred pattern:

```rust
let meta = XudtMeta::from_slice(&data)?;
```

Avoid duplicating parsed structs inside contract-local utility modules. If a
parsed representation is generally useful, move it to `lib/types`.

## Authority Rules

Authority descriptors are data. Authority requirement is policy.

Shared utilities can answer:

- is the authority shape valid?
- is the referenced lock/type present?
- did the dynamic-linking or spawn authority approve?

Contracts must decide:

- whether authority is needed for this operation;
- which input roles must authorize each change.

Current policy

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


Holder destruction without a metadata input requires no mint authority.

## Supply Rules

Supply tracking is optional and immutable after token creation.

When `CONFIG_SUPPLY_TRACKED` is unset:

- metadata `current_supply` must be zero;
- metadata updates must not create nonzero supply state.

When `CONFIG_SUPPLY_TRACKED` is set:

- mint must increase metadata supply by the token delta;
- protocol burn must decrease metadata supply by the token delta;
- user destruction must not decrease metadata supply;
- metadata-only transactions must not change supply unless matching token cells
  are present.

A negative delta with a tracked Meta input is a protocol burn. The Meta
script checks the delta and requires Mint. Otherwise it is holder destruction
and does not restore tracked minting capacity. For xUDT, a positive remaining
output sum still triggers transfer checks. A zero output sum can bypass those
checks even when zero-amount token outputs exist.

A separate xUDT cleanup rule handles a zero input sum. If there are no
same-token outputs, a holder can consume empty cells even after Meta
reclamation. Any zero-valued output keeps a zero-to-zero operation on the
transfer path. A mode change still forbids same-token cells of any amount.

Both token and metadata scripts participate. Do not try to make only one side
responsible for tracked supply.

## AccessList Rules

Whitelist and blacklist use the same shard structure. They differ only at
interpretation time:

- whitelist requires membership proof;
- blacklist requires non-membership proof.

For access-mode changes, `xudt-meta` excludes same-token cells and requires
an exact bound AccessList type hash. Require an output on initial activation
or enablement and an input on switch, disablement or active reclamation.
Stop at the first match. Keep shard validation and list authorization in
`access-list` and Access role changes in `xudt-meta`. Test missing groups,
unrelated scripts and incomplete partitions separately.

For subsequent mints, test both input and output holders
alongside pure mint and initial issuance. Token scripts must consult matching
Meta inputs before CellDeps. Only a local shard edit with neither Meta input
nor Meta output uses the Meta dependency as its authority source.

Shard lifecycle belongs to `access-list`.

For live inputs, `access-list` reads the 80-byte header, checks the total
length, entry count and range, and joins adjacent intervals. Each live input
already passed the same type script's full checks when created. Every output
is checked in full, including entry bounds, strict ordering and uniqueness.
Keep this invariant when changing script identity or deployment policy.

Ordinary shard updates can be local. Do not require full-domain inputs and
outputs for normal insert/delete/split/merge updates. Full-domain requirements
are reserved for global access-mode changes and active AccessList destruction.

## Extension Rules

Use `core::ffi::c_int` for dynamic `udt_validate` and `udt_authorize`.
Keep nonzero return tests that would become zero if truncated to a byte.
Spawn exit codes retain their original ABI.

xUDT extension configuration belongs to `xudt-meta`.

xUDT extension execution belongs to `xudt`.

When changing extensions:

- preserve sorted and unique extension metadata;
- require admin authority for extension list changes;
- keep extension execution fail-closed;
- pass operation context consistently to dynamic-linking and spawn extensions.

## Error Code Rules

Keep error names specific enough to explain the failing invariant.

Guidelines:

- syscall mappings should preserve syscall category where possible;
- argument/group-shape failures can use argument errors;
- duplicate cells should use duplicate-specific errors;
- metadata decoding failures should not be reported as authority or supply
  failures;
- supply mismatch and amount overflow should map to supply errors;
- authority denial and invalid authority shape should remain distinguishable
  when the contract error surface supports it.

When removing an error variant, check numeric codes. Either renumber within a
clear category or leave intentional gaps for future variants.

## Build And Test Workflow

Testing in this repository has two layers:

- normal Rust unit tests for shared libraries and host-buildable code;
- `ckb-testtool` integration tests that execute compiled RISC-V script
  binaries from `build/<MODE>/`.

The integration tests do not automatically rebuild on-chain binaries. If a
contract changes, rebuild first.

### Prepare The Toolchain

Install the RISC-V target once:

```bash
make prepare
```

This runs:

```bash
rustup target add riscv64imac-unknown-none-elf
```

The build also needs a Clang toolchain. The Makefile discovers it through
`scripts/find_clang`.

### Fast Host Checks

Use host checks when changing shared libraries or when you only need compiler
feedback:

```bash
make check
cargo test -p standard-udt-types
cargo test -p standard-udt-script-utils
```

These do not prove the RISC-V contract binaries used by integration tests are
up to date.

### Contract Integration Test Loop

For contract changes, build RISC-V binaries before integration tests:

```bash
RUSTUP_TOOLCHAIN=1.92.0 make build MODE=debug
RUSTUP_TOOLCHAIN=1.92.0 MODE=debug make test
```

For focused tests:

```bash
RUSTUP_TOOLCHAIN=1.92.0 MODE=debug cargo test -p tests xudt_meta_ -- --nocapture
```

Other useful focused filters:

```bash
RUSTUP_TOOLCHAIN=1.92.0 MODE=debug cargo test -p tests sudt_meta_ -- --nocapture
RUSTUP_TOOLCHAIN=1.92.0 MODE=debug cargo test -p tests access_list_ -- --nocapture
RUSTUP_TOOLCHAIN=1.92.0 MODE=debug cargo test -p tests xudt_ -- --nocapture
RUSTUP_TOOLCHAIN=1.92.0 MODE=debug cargo test -p tests sudt_ -- --nocapture
```

Use `MODE=debug` when tests rely on debug-only allowances such as the
ckb-testtool always-success lock. Use `MODE=release` when validating release
binary behavior.

The `MODE` environment variable used by tests selects which build directory the
test loader reads from:

```text
MODE=debug    tests load build/debug/*
MODE=release  tests load build/release/*
```

If tests fail with missing binaries, run the matching build first:

```bash
RUSTUP_TOOLCHAIN=1.92.0 make build MODE=debug
```

If a test keeps returning an old error code after code changes, suspect stale
RISC-V binaries and rebuild with `make build MODE=debug`.

### Release Checks

Use release mode when validating production-like binaries:

```bash
RUSTUP_TOOLCHAIN=1.92.0 make build MODE=release
RUSTUP_TOOLCHAIN=1.92.0 MODE=release make test
```

Release binaries do not include `#[cfg(debug_assertions)]` branches. If behavior
depends on debug-only test locks, it should not be expected to pass in release
mode.

### Formatting And Static Checks

Run whitespace checks before committing:

```bash
git diff --check
```

Format Rust code when source files changed:

```bash
cargo fmt
```

Run Clippy when touching shared libraries or broad contract logic:

```bash
make clippy
```

For documentation-only changes, `git diff --check` is usually enough unless the
docs describe behavior that should be verified against tests or code.

## Test Writing Guidelines

Integration tests should describe one invariant per test.

Prefer:

- transaction builders next to the scenarios they serve, with contract-specific
  fixtures shared within each suite;
- reusable Cell, script, metadata and access-list builders under
  `tests/src/test_helpers`;
- assertions from `tests/src/assertions.rs` that compare numeric validation
  codes directly. Use `expect_input_type_failure` to check the input index
  and type script when the failure source matters;
- pass tests for accepted flows and fail tests for rejected flows.

Avoid:

- copying large helper blocks between test files;
- relying on whichever script happens to fail first when two scripts could
  reject the transaction;
- asserting only generic failure when the error code is part of the contract
  surface;
- building malformed Molecule bytes by hand when normal builders can express
  the state.

When a transaction involves multiple scripts, isolate the intended failure.
For example, if testing metadata supply mismatch, make sure the token type
script itself would otherwise accept the token delta.

## Refactoring Guidelines

Keep the transaction path easy to audit. Use named functions for Meta
lookups, role selection and authorization. Keep the source order and failure
paths visible. Short closures for iterator operations and error conversion
are fine. Keep the numeric exit codes visible in each script's `error.rs`.

Rename modules when the name hides the responsibility boundary. Good names in
this repo describe owned state or protocol role, not just data shape.

Examples:

- `script-utils::meta` for unique Meta lookups and group loading;
- `script-utils::amount` for amount prefix decoding and group totals;
- `script-utils::supply` for bound token totals, cell presence and net supply changes;
- `lib/types/src/metadata/token.rs` for sUDT and xUDT Meta fields and their Molecule encoding;
- `sudt-meta/src/lifecycle.rs` for sUDT Meta creation, update and destruction;
- `xudt-meta/src/lifecycle.rs` for xUDT Meta creation, update, destruction and access mode transitions;
- `xudt/src/entry.rs` for amount comparison, transfer, mint and destruction rules;
- `xudt/src/access.rs` for batched holder checks against AccessList proofs;
- `xudt/src/extensions.rs` for operation codes, mint context and extension execution;
- `access-list/src/entry.rs` for selecting the Meta source, modes and required authority;
- `access-list/src/shards.rs` for validating shard data, output locks and coverage across mode changes.

Keep mechanical renames separate from semantic changes when practical.

## Documentation Guidelines

Use root-level docs for broad project orientation:

- `README.md`: overview, commands, high-level usage;
- `Architecture.md`: responsibility boundaries and flows;
- `AgentDevelopmentGuide.md`: agent workflow and development practices.

Use `docs/superpowers/specs` and `docs/superpowers/plans` for design and plan
artifacts tied to a specific feature or refactor.

Keep docs factual. Avoid documenting intended future behavior as current
behavior unless the text clearly says it is planned.

## Before Finishing A Task

Check:

- Did you preserve script responsibility boundaries?
- Did you avoid duplicating another script's invariant?
- Did you use shared parsers instead of local ad hoc parsing?
- Did you update tests for behavior changes?
- Did you run the narrowest meaningful test?
- Did you run broader tests for shared behavior?
- Did you run `git diff --check`?
- Did you leave unrelated dirty worktree changes untouched?

Report exactly what was changed and exactly what was verified.
