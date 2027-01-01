# Architecture

This document describes how the standard UDT contracts in this repository fit
together. It focuses on script boundaries, ownership of invariants, and the
transaction-level coordination between token cells, metadata cells, AccessList
cells, authorities, and extensions.

## Goals

The system is organized around five type scripts:

- `sudt`
- `sudt-meta`
- `xudt`
- `xudt-meta`
- `access-list`

The main architectural goals are:

- keep token movement checks inside token type scripts;
- keep metadata state checks inside metadata type scripts;
- keep AccessList shard invariants inside the AccessList type script;
- share parsing and low-level script utilities without sharing ownership of
  business rules;
- make mint, burn, user destruction, access control, and supply tracking
  explicit transaction-level protocols.

## Layering

```text
tests
  ckb-testtool fixtures, transaction builders, integration tests

contracts
  sudt        token movement for sUDT
  sudt-meta   metadata state for sUDT
  xudt        token movement, access checks, extensions for xUDT
  xudt-meta   metadata state, access-mode governance, extension config for xUDT
  access-list AccessList shard structure and lifecycle

lib/script-utils
  reusable no-std helpers for authorities, token deltas, cell scans, errors

lib/types
  Molecule schemas, generated types, strict parsed metadata structs
```

The lower libraries provide reusable mechanics. They do not decide which
contract owns a protocol invariant. Ownership stays in the contract type script.

## Cell Families

The system uses three important cell families.

### Token Cells

Token cells are typed by `sudt` or `xudt`.

Token type scripts own:

- input and output amount conservation;
- mint detection;
- protocol burn and holder destruction classification for xUDT;
- untracked-supply mint authority checks;
- tracked-supply metadata participation checks for subsequent mint;
- access checks for xUDT;
- extension execution for xUDT.

When token scripts or metadata scripts need to identify cells bound to a
metadata cell, they match the candidate type script by all binding fields:

- `hash_type = Data2`;
- type args equal to the metadata type hash;
- code hash equal to the expected token or AccessList script code hash.

### Metadata Cells

Metadata cells are typed by `sudt-meta` or `xudt-meta`.

Metadata type scripts own:

- metadata type-id creation;
- uniqueness inside the type script group;
- metadata decoding and size limits;
- output metadata lock restrictions;
- immutable supply-tracking mode;
- tracked supply consistency;
- metadata authority checks;
- mint authority changes;
- xUDT access-mode governance;
- xUDT pause-state governance;
- xUDT extension-list governance.

The metadata scripts do not validate token ownership or transfer semantics.

### AccessList Cells

AccessList cells are typed by `access-list`.

The AccessList type script owns:

- shard decoding;
- shard range validity;
- full 256-bit closed boundaries;
- sorted and unique entries;
- entry range containment;
- non-overlapping ordered shards;
- create, update, split, merge, and destroy lifecycle rules;
- output shard lock restrictions;
- full-domain requirements for global access-mode changes.

Consumers use AccessList facts and proofs. They do not revalidate the shard
lifecycle rules.

## State Cell Locks and Unlock Authority

Metadata cells and AccessList cells are state cells. Their locks are not the
authorization policy for state changes. Authorization is encoded in metadata
authority descriptors and enforced by the type scripts.

Consuming an existing metadata or AccessList cell requires authority even when
the output data is unchanged. A no-op state-cell update is still an unlock of
governed state. The scripts therefore do not rely on capacity preservation or
lock script ownership to protect the state cell. The transaction builder may
redistribute available capacity, subject to ordinary CKB transaction rules.

To make that ownership boundary explicit, newly produced metadata and AccessList
state cells must use an always-success lock. The accepted production lock is
identified by:

- `hash_type = Data2`;
- `code_hash` equal to the whitelisted always-success code hash.

Lock args are not part of this restriction. Debug builds additionally whitelist
the ckb-testtool always-success code hash for integration tests; release builds
compile that allowance out.

## Metadata Types

The canonical parsed metadata structs live in `lib/types`.

Both tables use a shared prefix in wire order. Config flags and decimals
occupy one byte each, followed by current supply, optional maximum supply,
admin, mint and metadata authorities. XUDT adds access authority and
extensions. Name, symbol, URI and extra data come last in both tables.
The fixed-width prefix keeps current supply independent of variable-length
fields. Reordering fields alone does not reduce the serialized size.

The type layer validates shape-level constraints:

- allowed config bits;
- untracked supply must have zero `current_supply`;
- whitelist mode cannot be enabled without access mode;
- metadata byte field size limits;
- authority encoding shape;
- extension ordering and uniqueness;
- AccessList range and entry shape.

Contract scripts then validate transaction-level constraints using these parsed
types.

## Config State

The config flags are small, explicit state bits.

```text
CONFIG_SUPPLY_TRACKED    supply is tracked in metadata
CONFIG_ACCESS_ENABLED    xUDT AccessList checks are active
CONFIG_ACCESS_WHITELIST  active AccessList is interpreted as whitelist
CONFIG_PAUSED            xUDT transfers and subsequent mint are paused
```

sUDT accepts only supply tracking. xUDT accepts all four flags.

The access-state model is:

```text
disabled   access_enabled = false
blacklist  access_enabled = true, whitelist = false
whitelist  access_enabled = true, whitelist = true
```

Whitelist and blacklist use the same AccessList data structure. Only the
interpretation differs:

- whitelist requires membership proof for each checked holder lock;
- blacklist requires non-membership proof for each checked holder lock.

Transfers, protocol burns and subsequent mints check every xUDT input and
output holder lock in the group. Funding cells outside that group need no
proof. Pure mints only have output holders. Full holder destruction remains
available without holder access.

## Script Responsibility Matrix

| Responsibility | Owner | Consumers |
| --- | --- | --- |
| Token amount conservation | `sudt`, `xudt` | metadata scripts observe deltas |
| Mint authority for subsequent untracked issuance | `sudt`, `xudt` | metadata scripts validate matching supply when tracked |
| Mint/protocol-burn authority for tracked supply changes | `sudt-meta`, `xudt-meta` | tracked mint requires a metadata input |
| Negative token deltas | `xudt` checks movement policy | `sudt` accepts decreases. Both tracked Meta scripts account for burns when consumed |
| Metadata creation type-id | `sudt-meta`, `xudt-meta` | token scripts may consume output metadata facts |
| Metadata uniqueness in group | `sudt-meta`, `xudt-meta` | token scripts look for current metadata context |
| Metadata field mutation | `sudt-meta`, `xudt-meta` | token scripts do not inspect display fields |
| Supply tracking mode immutability | `sudt-meta`, `xudt-meta` | token scripts use parsed mode |
| Tracked supply value | `sudt-meta`, `xudt-meta` | tracked updates must match token deltas |
| xUDT pause mode | `xudt-meta` configures, `xudt` enforces | extensions receive operation context |
| xUDT access mode | `xudt-meta` configures, `xudt` enforces | `access-list` validates shards |
| AccessList shard lifecycle | `access-list` | `xudt-meta` requires a bound group and `xudt` reads CellDep proofs |
| Extension list governance | `xudt-meta` | `xudt` executes configured extensions |
| Authority execution mechanics | `lib/script-utils` helper | contracts decide when authority is required |

## Supply Coordination

Supply coordination is deliberately split between token and metadata scripts.

The token type script sees token cells and classifies the operation:

```text
outputs > inputs  mint
outputs = inputs  transfer, empty-cell cleanup or metadata-only update
outputs < inputs  protocol burn or user destruction
```

A negative delta with a tracked Meta input is a protocol burn. The Meta
script checks the delta and requires Mint. Otherwise it is holder destruction
and does not restore tracked minting capacity. For xUDT, a positive remaining
output sum still triggers transfer checks. A zero output sum can bypass those
checks even when zero-amount token outputs exist.

A separate xUDT cleanup rule handles a zero input sum. If there are no
same-token outputs, a holder can consume empty cells even after Meta
reclamation. Any zero-valued output keeps a zero-to-zero operation on the
transfer path. A mode change still forbids same-token cells of any amount.

The metadata type script sees metadata cells and validates `current_supply`.
For tracked updates, each matching type hash contributes to both the amount
and the presence check in one scan per side. Even a zero-valued input counts
for the mode-change restriction. Untracked mode changes and reclamation
use a type-hash presence check without reading amounts.

Both metadata scripts compare input and output `decimals` before applying
supply deltas or checking update authorities. A difference returns
`ImmutableDecimals` (37) regardless of the signer or tracking mode. Creation
retains the original byte encoding and range. No token amounts are rescaled.

The shared codec rejects untracked caps (34) and current supply above the
cap (35), including on initial issuance. Both metadata scripts reject a
change to the optional cap (36) even with mint authority. A valid cap does
not replace the independent delta and authorization checks.

For tracked supply updates, both sides must agree:

1. The token type script validates that the token delta is allowed.
2. Subsequent tracked mint requires a metadata input. A tracked metadata
   input with a negative delta selects protocol burn.
3. The metadata type script calculates the same transaction token delta.
4. The metadata output `current_supply` must equal input supply plus that delta,
   and `mint_authority` must authorize the supply change.

This prevents a metadata-only transaction from changing tracked supply without
matching token cell movement. It also prevents token mint or protocol burn from
claiming a supply change that the metadata cell does not record.

For untracked supply, metadata `current_supply` must remain zero.

User destruction is intentionally different from protocol burn. It allows a
holder to destroy their own token cells without mint authority. User destruction
does not reduce tracked `current_supply`; only protocol burn does.

Metadata reclamation requires tracked supply, `current_supply == 0`,
`admin_authority` and no bound token outputs. For xUDT metadata,
if access mode is still enabled, the same transaction must consume full-domain
AccessList inputs and must leave no AccessList outputs bound to the destroyed
metadata cell.

## Mint Flow

Mint creates additional token amount.

For an existing token:

```text
transaction
  inputs:
    existing token cells, metadata input if tracked supply is updated
  outputs:
    increased token amount, metadata output if tracked supply is updated
```

For subsequent issuance, the scripts divide validation as follows.

- `sudt` or `xudt` detects the positive token delta;
- for untracked supply, the token script requires `mint_authority`;
- for tracked supply, the token script requires metadata input participation;
- if supply is tracked, the metadata output must increase by the same delta and
  the metadata script requires `mint_authority`;
- the metadata script independently verifies the delta and authority-sensitive
  metadata changes.

Initial issuance uses output metadata and needs no Mint authorization. The
creation checks enforce tracked supply and its cap.

For untracked supply, `current_supply` remains zero and mint does not need to
consume the metadata cell. The token script may load the current metadata from a
cell dep as read-only context, allowing independent mints without serializing on
the metadata cell.

## Protocol Burn Flow

Protocol burn reduces token amount and tracked supply. It requires a negative
token delta and the matching tracked metadata input.

```text
transaction
  inputs:
    token cells, metadata input
  outputs:
    reduced token amount, metadata output with reduced current_supply
```

Validation split:

- sUDT accepts a decrease. xUDT applies burn policy for a tracked Meta input;
- the metadata script verifies `current_supply` decreases by the same amount
  and requires `mint_authority`.

Holder destruction leaves tracked supply unchanged.

## Transfer Flow

Transfer preserves token amount.

For sUDT:

- `sudt` checks amount conservation;
- no metadata is required for an ordinary transfer.

For xUDT:

- `xudt` checks amount conservation;
- `xudt` loads current metadata context;
- if paused, transfer is rejected;
- if access mode is enabled, `xudt` requires ordered CellDep AccessList proofs
  for input and output holder locks;
- configured extensions are executed for the transfer operation.

## Access Mode Transitions

`xudt-meta` owns access-mode state changes.

The important transition classes are:

```text
disabled -> blacklist
disabled -> whitelist
blacklist -> disabled
whitelist -> disabled
blacklist -> whitelist
whitelist -> blacklist
```

Rules:

- enabling access mode requires full-domain AccessList outputs;
- disabling active access mode requires full-domain AccessList inputs;
- switching between whitelist and blacklist requires full-domain inputs and
  outputs because the interpretation is inverted;
- active-mode transitions cannot be mixed with same-token xUDT cells;
- ordinary AccessList updates do not require full-domain consumption.
- destroying active xUDT metadata requires full-domain AccessList inputs and no
  bound AccessList outputs.

xUDT token movement uses AccessList proof shards from CellDeps only. Same-meta
AccessList inputs or outputs are not proof sources; they may appear in the same
transaction when their own AccessList state transition is valid. Matching
CellDep proof shards must be ordered by range and non-overlapping; xUDT builds
a lightweight `{start, end, dep_index}` index and loads full shard entries only
for shards covering checked holder locks.

The two scripts enforce these rules together. A list group only runs when a
matching type script appears in inputs or outputs. `xudt-meta` requires the
first matching output on initial activation or enablement, or a matching input
on replacement, disablement or active reclamation. It compares the complete
type hash built from the pinned AccessList code hash, Data2 and the current
Meta type hash as args. A CellDep or a list for a different asset cannot count.

`access-list` checks both sides of that group, including full coverage and
absence of residual outputs on removal. It verifies output Access on creation,
input Access on mode changes and input Admin on reclamation. `xudt-meta`
still authorizes role assignments, pause changes and metadata reclamation.

## AccessList Shard Lifecycle

AccessList shards divide the lock-hash domain into ranges. A shard stores sorted
entries inside its range.

The `access-list` script supports:

- create;
- insert/delete within a range;
- split or merge of the same covered range;
- simultaneous entry changes and split/merge inside the same covered range;
- destroy.

Bounds are inclusive, ordered as big-endian 256-bit strings. Each cut is the
first hash of the right child. Every nonzero cut starts a binary prefix at
depth 256 minus its trailing zero count. This admits singletons and arbitrary
contiguous unions (including old multi-prefix ranges). The default cut clears
the bits below the highest differing bit of the upper endpoint. Splitting a
prefix thus adds one bit. No depth field is stored.

For live inputs, `access-list` reads the 80-byte header, checks the total
length, entry count and range, and joins adjacent intervals. Each live input
already passed the same type script's full checks when created. Every output
is checked in full, including entry bounds, strict ordering and uniqueness.
Keep this invariant when changing script identity or deployment policy.
The lifecycle script retains only the combined interval for each side.
For global transitions, xudt-meta locates the required input or output by
its exact type hash. Only access-list verifies full coverage. xudt shares
the header reader for CellDeps, permits gaps between proofs, and validates
each queried shard on cache fill. The two-slot cache
retains immutable, verified bytes and searches the entry slice in place.

Both Meta scripts and access-list check the first 49 bytes of the node's
serialized output lock (table header, code hash, hash type). Data2 and the
allowlisted code hash are required. Args remain unrestricted. AccessList
performs this check while validating each output range.

Local updates can consume only the affected shard nodes. This is enough because
the type script validates that input shards and output shards cover the same
continuous range, and that each side is ordered, non-overlapping, and locally
continuous. Entries may change freely inside that covered range. Per-shard entry
validity is guaranteed by the parsed `AccessListShard` type: entries must be
inside the shard range, sorted, and unique.

Full-domain consumption is reserved for global state changes:

- initial active AccessList creation;
- access mode replacement;
- active AccessList destruction.

## Authority Model

Metadata stores authority descriptors. Shared script utilities perform the
mechanical checks.

Authority kinds:

- `InputLock`: matching script hash appears as an input lock;
- `InputType`: matching script hash appears as an input type;
- `OutputType`: matching script hash appears as an output type;
- `DynamicLinking`: referenced executable is loaded and asked to authorize;
- `Spawn`: referenced executable is spawned and asked to authorize.

Contracts decide when an authority is required.

Single checks use `require_authority`. Each Meta update uses one
`AuthorityVerifier` to cache proofs across fields. Both Meta scripts share
the role selection rule in `contracts/meta_governance.rs`. Each script
supplies its own list of roles and decides which business operations need
additional proofs.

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

## Extension Architecture

xUDT supports dynamic extensions configured in metadata.

`xudt-meta` owns the extension list:

- extension metadata must decode correctly;
- extensions must be sorted and unique;
- changing the extension list requires admin authority.

`xudt` owns extension execution:

- it loads the current metadata context;
- it runs extensions for transfers, subsequent mint and protocol burn.
  Initial issuance skips extensions, holder proofs and the transfer pause
  check. Full holder destruction also skips extensions;
- it passes operation context and mint-authority context to extension code;
- deny or failing extensions reject the transaction.

Extensions are therefore configured by metadata governance but enforced by the
token script during token operations.

## Visible Metadata

Token scripts use current metadata context to decide how ordinary token
operations should be validated.

Both token scripts prefer a unique matching input. A matching CellDep is
consulted only when that input is absent. A malformed or duplicate input
stops validation.

AccessList reads the actual Meta pair. Creation requires output Access,
updates require input Access, and reclamation requires input Admin. Only
local edits with neither side present may use the read-only Meta dependency.
A dependency cannot replace either side of a lifecycle transition.

The token scripts use this current metadata as read-only context. Metadata
output cells are read only in location-specific flows such as initial token
creation, where no metadata input exists yet. The metadata type scripts remain
responsible for validating actual metadata creation and updates.

This separation lets token scripts enforce transfer-time behavior without
duplicating metadata lifecycle rules.

## Debug-Only Test Allowances

Some output locks are accepted only in debug builds so integration tests can use
ckb-testtool always-success locks.

These allowances are guarded by:

```rust
#[cfg(debug_assertions)]
```

The top-level Makefile enables this cfg only for `MODE=debug` by passing:

```text
-C debug-assertions
```

Release builds do not include those branches.

## Error Boundaries

Each contract maps its own validation failures to contract-local error codes.

The codebase uses separate error categories for:

- syscall failures;
- argument and group-shape failures;
- duplicate metadata cells;
- metadata decoding failures;
- supply failures;
- authority failures;
- access-list failures;
- extension failures.

Shared libraries return structured helper errors where possible. Contracts map
those helper errors into the contract's public error surface.

## Design Principles

The architecture follows these rules:

- A type script validates the state it owns.
- A consumer validates only the proof or fact it needs from another type.
- Metadata scripts validate metadata state, not token ownership.
- Token scripts validate token movement, not AccessList shard lifecycle.
- AccessList scripts validate shard lifecycle, not token transfer policy.
- Shared libraries provide parsing and mechanics, not business-rule ownership.
- Debug-only behavior must be compiled out of release binaries.
