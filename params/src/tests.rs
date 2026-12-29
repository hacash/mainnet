use super::*;
use sys::codes;

/// `table_a` carries the pinned CT0 inline values and the old mainnet
/// protocol numbers under the `protocol.params` section name.
#[test]
fn table_a_params_are_readable() {
    let table = table_a();
    let params = table
        .get::<ProtocolParams>()
        .expect("protocol.params present");
    let want = protocol_params();
    assert_eq!(params, want);
    assert_eq!(params.max_tx_size, 16 * 1024);
    assert_eq!(params.max_fee, u64::MAX);
    assert_eq!(params.tx_actions_max, 200);
    assert_eq!(params.ast_tree_depth_max, 6);
    assert_eq!(params.max_type3_signers, 200);
    assert_eq!(params.tex_repeat_times_max, 200);
    assert_eq!(params.tex_repeat_cells_max, 1024);
    assert_eq!(params.tex_repeat_cells_max_per_tx, 1024);
    assert_eq!(params.ast_snapshot_try_gas, 40);
    assert_eq!(params.type1_deprecated_after_height, 33_033);
    assert_eq!(params.fee_size_limit_after_height, 200_000);
    assert_eq!(params.max_fee_size_after_limit_height, 6);
    assert_eq!(params.tex_repeat_disabled_from_height, 800_000);
    assert_eq!(params.tex_repeat_disabled_until_height, 802_500);
    assert_eq!(params.diamond_form_flag, 1);
    assert_eq!(params.tex_diamond_pay_max, 60_000);
    assert_eq!(params.tex_diamond_get_max, 200);
    assert_eq!(params.tex_diamond_get_max_per_tx, 10_000);
    assert_eq!(params.gas_budget_lookup, GAS_BUDGET_LOOKUP_1P07_FROM_138);
    assert_eq!(params.decode_gas_budget(99), 111_911);
    assert_eq!(params.tx_gas_budget_cap_byte, 99);
    assert_eq!(params.initial_fee_purity_floor, 50_000_000_000);
    assert!(params.fee_purity_reductions.is_empty());
}

/// The CT0 inline set is pinned as named consts (exact values).
#[test]
fn pinned_constants_match_contract() {
    assert_eq!(TX_ACTIONS_MAX, 200);
    assert_eq!(AST_TREE_DEPTH_MAX, 6);
    assert_eq!(MAX_TYPE3_SIGNERS, 200);
    assert_eq!(TEX_REPEAT_TIMES_MAX, 200);
    assert_eq!(TEX_REPEAT_CELLS_MAX_PER_TX, 1024);
    assert_eq!(AST_SNAPSHOT_TRY_GAS, 40);
    assert_eq!(TYPE1_DEPRECATED_AFTER_HEIGHT, 33_033);
    assert_eq!(TEX_REPEAT_DISABLED_WINDOW, [800_000, 802_500]);
    assert_eq!(FITSH_OPCODES_DISABLED_WINDOW, [800_000, 802_500]);
    assert_eq!(DIAMOND_FORM_FLAG, 1);
    assert_eq!(TEX_DIAMOND_PAY_MAX, 60_000);
    assert_eq!(TEX_DIAMOND_GET_MAX, 200);
    assert_eq!(TEX_DIAMOND_GET_MAX_PER_TX, 10_000);
    assert_eq!(MAINNET_HACD_CUSTOM_MESSAGE_AFTER, 20_000);
    assert_eq!(MAINNET_HACD_BURN_90_PERCENT_AFTER, 30_000);
    // TEX refusal window semantics through the protocol params helper.
    let p = protocol_params();
    assert!(p.tex_repeat_enabled_at(799_999));
    assert!(!p.tex_repeat_enabled_at(800_000));
    assert!(!p.tex_repeat_enabled_at(802_499));
    assert!(p.tex_repeat_enabled_at(802_500));
}

/// The reward table ports the old 66-entry schedule: step 100_000 blocks,
/// descending from_height order, the last entry (1 HAC) extending to the
/// top, matching the old `unwrap_or(1)` tail rule.
#[test]
fn reward_table_ports_the_66_step_schedule() {
    let table = reward_table();
    assert_eq!(table.steps.len(), 66);
    assert_eq!(BLOCK_REWARD_SCHEDULE.len(), 66);
    for pair in table.steps.windows(2) {
        assert!(pair[0].0 > pair[1].0, "steps sorted desc by from_height");
    }
    assert_eq!(table.steps.first().copied(), Some((6_500_000, 1)));
    assert_eq!(table.steps.last().copied(), Some((0, 1)));
    assert_eq!(table.reward_at(0).unwrap(), 1);
    assert_eq!(table.reward_at(199_999).unwrap(), 1);
    assert_eq!(table.reward_at(200_000).unwrap(), 2);
    assert_eq!(table.reward_at(300_000).unwrap(), 3);
    assert_eq!(table.reward_at(500_000).unwrap(), 8);
    assert_eq!(table.reward_at(1_600_000).unwrap(), 5);
    assert_eq!(table.reward_at(2_600_000).unwrap(), 3);
    assert_eq!(table.reward_at(3_700_000).unwrap(), 2);
    assert_eq!(table.reward_at(4_600_000).unwrap(), 1);
    assert_eq!(table.reward_at(6_500_000).unwrap(), 1);
    assert_eq!(table.reward_at(u64::MAX).unwrap(), 1);
    // Each step value agrees with the schedule index.
    for (idx, &want) in BLOCK_REWARD_SCHEDULE.iter().enumerate() {
        let from = idx as u64 * BLOCK_REWARD_STEP_BLOCKS;
        assert_eq!(table.reward_at(from).unwrap(), u64::from(want));
    }
}

/// Both sections decode back out of the serialized table with the right
/// values: the whole table is chain-spec data (D12).
#[test]
fn encode_all_decode_all_roundtrip() {
    let table = table_a();
    assert_eq!(
        table.section_names(),
        vec!["mint.reward", "protocol.params"],
        "both sections, sorted by name"
    );

    let bytes = table.encode_all();
    let back = ParamTable::decode_all(&bytes).expect("roundtrip decode");
    assert_eq!(back.section_names(), table.section_names());

    let params = back.get::<ProtocolParams>().expect("params section");
    assert_eq!(params, protocol_params());

    let reward = back.get::<RewardTable>().expect("reward section");
    assert_eq!(reward.steps, reward_table().steps);
}

/// The fee variant differs from table A ONLY in `max_fee`; the same
/// process holds both tables side by side (same-process multi-chain
/// test path, contract section 6).
#[test]
fn fee_variant_overrides_only_max_fee() {
    let a = table_a().get::<ProtocolParams>().expect("table A params");
    let variant = table_a_fee_variant(777)
        .get::<ProtocolParams>()
        .expect("variant params");

    assert_eq!(variant.max_fee, 777);
    assert_ne!(
        variant.max_fee, a.max_fee,
        "the two tables differ in max_fee"
    );
    assert_eq!(variant.max_tx_size, a.max_tx_size, "tx cap unchanged");

    // The reward section is identical in both tables.
    let ra = table_a().get::<RewardTable>().expect("table A reward");
    let rv = table_a_fee_variant(777)
        .get::<RewardTable>()
        .expect("variant reward");
    assert_eq!(ra.steps, rv.steps);
}

/// Sections decode into the RIGHT types under the section-name-keyed
/// table: `mint.reward` really yields a `RewardTable` (readable through
/// its own API), not bytes guessed into another shape.
#[test]
fn sections_decode_into_the_right_types() {
    let table = table_a();
    let reward = table.get::<RewardTable>().expect("mint.reward present");
    assert_eq!(reward.steps.len(), 66);
    assert_eq!(reward.reward_at(0).expect("step covers height 0"), 1);
    assert_eq!(reward.reward_at(200_000).expect("second step"), 2);
}

/// A table without a section errors with `missing_param_section` —
/// never a default and never a fallback (D12). Partial tables fail only
/// for the sections they actually lack.
#[test]
fn missing_section_is_an_error() {
    let empty = ParamTable::new();
    let e = empty.get::<ProtocolParams>().unwrap_err();
    assert!(e.is(codes::MISSING_PARAM_SECTION), "got {:?}", e);
    assert!(empty
        .get::<RewardTable>()
        .unwrap_err()
        .is(codes::MISSING_PARAM_SECTION));

    // A table holding only the mint section does NOT fall back for the
    // absent protocol section.
    let mut mint_only = ParamTable::new();
    mint_only.put(reward_table()).expect("fresh table");
    assert!(mint_only
        .get::<ProtocolParams>()
        .unwrap_err()
        .is(codes::MISSING_PARAM_SECTION));
    assert!(
        mint_only.get::<RewardTable>().is_ok(),
        "present section still reads"
    );
}

#[test]
fn mainnet_block_limits_and_target_interval() {
    const MINT: base::consensus::MintParams = super::mint_params();
    let mint = MINT;
    assert_eq!(mint, mainnet_mint_params::mint_params());
    assert_eq!(mint.max_tx_size as u64, protocol_params().max_tx_size);
    assert_eq!(mint.max_block_txs, 1_000);
    assert_eq!(mint.max_block_size, 1_048_576);
    assert_eq!(mint.max_tx_size, 16_384);
    assert_eq!(mint.each_block_target_time, 300);
    assert_eq!(mint.difficulty_adjust_blocks, 288);
    assert_eq!(mint.difficulty_group_blocks, 4);
}

#[test]
fn mainnet_rule_sections_keep_their_wire_values() {
    use field::Encode;
    use sys::ToHex;
    assert_eq!(
        MAINNET_INSCRIPTION_RULES.encode().to_hex(),
        "00000000000000c864004000c8000a00280064"
    );
    assert_eq!(
        MAINNET_DIAMOND_MINT_RULES.encode().to_hex(),
        "00009c4000009c400000a028"
    );
    assert_eq!(
        MAINNET_ASSET_RULES.encode().to_hex(),
        "00000000000badf80000000000000401"
    );
}
