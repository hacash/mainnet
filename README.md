# Hacash mainnet libraries

Keep `base`, `protocol`, `hvm` and this repository as sibling directories.
The mainnet profile accepts address versions 0, 1 and 5 independently of the Cargo working directory.
The node's `mainnet` crate lives in `fullnodenext/mainnet` and assembles the
chain. This workspace contains the parts shared with offline applications.

| Package | Responsibility | Dependency boundary |
| --- | --- | --- |
| [mainnet-mint-params](mint-params/src/lib.rs) | Six block production constants and `const fn mint_params()` | Depends directly on `protocol/base` only. |
| [mainnet-headers](headers/src/lib.rs) | Hashes, historical difficulty and header checks | No actions, storage or execution. Default `verify` enables full checks. |
| [x16rs](x16rs/src/lib.rs) | Shared block and diamond hash backend | Pure Rust by default. `cx16rs` selects the native backend on little-endian 64-bit targets. |
| [hacash-params](params/src/lib.rs) | Chain ID, genesis hash, block limits, difficulty intervals, upgrade heights, rewards and protocol parameters | Default features use protocol types. The optional `actions` feature adds VM wire declarations for action composition. |
| [mainnet-tx](tx/src/lib.rs) | User actions, bindings, policy, encoding, construction and signing | Uses `hacash-params/actions` to select `vmwire/actions` transitively. Works without an execution engine, wallet, network or database. |
| [mainnet-exec-params](exec-params/src/lib.rs) | Height-dependent HVM configuration and rules | Uses HVM parameter types with execution disabled. |

Use `mainnet_exec_params::execution_profile()` for chain ID, mint parameters, the parameter table, compute/resource/storage limits in that order, and activation functions. Use the single-value accessors or constants when the table is unnecessary. Hosts bind their own address policy and execution resources.

The [execution table](exec-params/src/lib.rs) derives the VM fee floor and its reductions from [protocol_params](params/src/lib.rs). Apply changes to that schedule once. Both parameter sections retain their own wire formats.

## Verify headers offline

Depend directly on [mainnet-headers](headers/Cargo.toml) for standalone use. The [independent example](examples/check-header/src/main.rs) takes two hex intros, the verification time and, after activation, an anchor hex intro. It requires no fullnodenext checkout. Existing node consumers can still enable `mainnet/headers` and call `mainnet::headers::verify_header`. Both paths use the same [verification code](headers/src/headers.rs). The node passes its cached block hash to the staged claim and target checks.

```sh
cargo run --manifest-path examples/check-header/Cargo.toml -- "$PARENT_HEX" "$HEADER_HEX" "$TIME_SECONDS" "$ANCHOR_HEX"
cargo test -p mainnet-headers
cargo test -p mainnet-headers --features cx16rs
```

Decode each 89-byte intro with `base::types::BlockHeader::decode_intro`. Starting from a trusted parent, pass the candidate, parent, validation time in seconds and an optional anchor to `mainnet_headers::verify_header`. Through height 738,654 inclusive, pass `None`. For later blocks, supply the verified header at 738,654 from the same branch. The caller tracks that branch and authenticates the anchor. Success returns the computed block hash. The checks cover linkage, time, claimed proof of work and the historical difficulty rules. Body validation, coinbase checks and state execution remain with the full node.

The [historical tests](headers/src/headers/tests.rs) cover the compact target transition at 46,080 and the ASERT transition at 738,654.

Arrows indicate package dependencies. The diagram shows the main paths between
workspaces and omits utility crates.

```mermaid
flowchart TD
  F[fullnode] --> M[mainnet in fullnodenext]
  F -->|http-api| A[fullnode-api]
  F -->|mining| R[miner]
  A --> N[node-api]
  A --> V[hvm-api]
  N --> S[api-service]
  V --> S
  S -->|without HTTP| B[hacash-api]
  N -->|http| B
  V -->|http| B
  A --> M
  V --> H[hvm]
  A --> T[mainnet-tx]
  SDK[hacash-sdk] --> CORE[sdk] --> T
  SDK --> P[hacash-params]
  SDK --> VIEW[fitsh-view]
  C[fitshc] -->|deploy| T
  C --> D[fitsh-compiler]
  C -->|online-quote| Q[ureq]
  C -->|simulation| DEV[devchain] --> H
  C -->|simulation| E[mainnet-exec-params]
  M --> E
  M --> HD[mainnet-headers]
  HD --> X[x16rs]
  M --> X
  HD --> MP[mainnet-mint-params]
  P --> MP
  M --> P
  M -->|execute| H
  E -->|parameter types| H
  E --> P
  T --> P
  P -->|actions| W[vmwire]
  D --> VIEW
  D --> W
  H -->|execution| W
```

## Migrating local consumers

- Move the `x16rs` dependency from `fullnodenext/x16rs` to `mainnet/x16rs`.
  Keep existing `cx16rs` forwarding for host builds.

- Replace `fullnodenext/params` with `mainnet/params`. Import VM rules from
  `mainnet-exec-params`. Node-specific admission and bidding policy stay with the node.
- Point `server` at package `hacash-api` under `base/api`, and `api` at package
  `node-api` under `kit/api`. Import `api_service::ChainQuery` or
  `node_api::ChainQuery` to use chain-specific methods on `Query`.
- The `hvm-api` package now lives at `fullnodenext/hvm-api` and can be used
  without a transaction pool or node routes.
- Import `MAINNET_INSCRIPTION_RULES`, `MAINNET_DIAMOND_MINT_RULES` and
  `MAINNET_ASSET_RULES` from `hacash_params`. Their types and historical wire
  constants stay in `protocol`.
- [USER_TX_TYPES](tx/src/policy.rs) lists the envelopes available for wallet
  construction. Decoding a historical transaction can support additional types.
- Existing wallet code can keep `sdk::SdkAction` and `sdk::SdkTransaction`.
  New offline consumers can use `mainnet_tx::UserAction` and
  `mainnet_tx::UserTransaction` directly.

## Checks

Run `cargo test --workspace --all-features --locked` here. Inspect each package
separately with `cargo tree --locked -p PACKAGE -e normal` to avoid Cargo feature
unification across consumers. The sibling SDK checks its WebAssembly graph and
the node tests the assembled HTTP routes.
