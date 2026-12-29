# hacash-params

[Shared parameters](src/lib.rs) define mainnet identity, upgrade heights,
transaction limits, rewards and the fee profile. The default feature set is empty.
Enable `actions` to compose the node and offline profiles from the same ordered
action groups. The offline profile omits call-only actions.

[Execution parameters](../exec-params/src/lib.rs) supply the HVM rules.
[User transactions](../tx/src/lib.rs) implement the offline profile.
Run `cargo test --locked -p hacash-params --all-features` from the mainnet workspace.
