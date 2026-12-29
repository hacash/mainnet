#![forbid(unsafe_code)]

//! Shared mainnet values and canonical action order for node and offline tooling.

/// The network selects its admission, signing and execution rules independently.
pub const ADDRESS_ADMISSION: chain_policy::AddressPolicy =
    chain_policy::AddressPolicy::new((1 << 0) | (1 << 1) | (1 << 5)).unwrap();
pub const SIGNER_POLICY: chain_policy::Signer = chain_policy::Signer::ReservedLow32(0);
pub const VM_ADDRESS_POLICY: hvm_address::VmPolicy = hvm_address::VmPolicy::Versions {
    contract: 1,
    script: 5,
};
pub fn address_policy() -> chain_policy::ChainPolicy {
    VM_ADDRESS_POLICY
        .bind(chain_policy::ChainPolicy::new(ADDRESS_ADMISSION, SIGNER_POLICY).unwrap())
        .unwrap()
}

// Resolve contract groups against the same vmwire used by the profile.
#[cfg(feature = "actions")]
#[doc(hidden)]
pub use vmwire as __vmwire;

/// Event selectors for the same mainnet action set.
#[cfg(feature = "actions")]
pub mod receipt {
    pub use protocol::mainnet::receipt::*;
    pub const CONTRACT_LOG: &[base::receipt::Selector] = &[vmwire::receipt::LOG.selector()];
    pub const MAINCALL_RETURN: &[base::receipt::Selector] =
        &[vmwire::receipt::MAIN_CALL_RETURN.selector()];
}

#[cfg(feature = "actions")]
#[macro_export]
macro_rules! mainnet_actions {
    ($($settings:tt)*) => {
        protocol::compose_actions! {
            groups: [
                protocol::action_sets::Transfers,
                protocol::action_sets::Guards,
                $crate::__vmwire::action_sets::EnvFuncs,
                protocol::action_sets::Tex,
                protocol::action_sets::Ast,
                $crate::__vmwire::action_sets::Contracts,
                protocol::mainnet::action_sets::Exclusive,
            ],
            $($settings)*
        }
    };
}

use base::params::ParamTable;
pub use mainnet_mint_params::{
    mint_params, DIFFICULTY_ADJUST_BLOCKS, DIFFICULTY_GROUP_BLOCKS, EACH_BLOCK_TARGET_TIME,
    MAX_BLOCK_SIZE, MAX_BLOCK_TXS, MAX_TX_SIZE,
};
use protocol::mainnet::params::{AssetRules, DiamondMintRules, InscriptionRules};
use protocol::params::RewardTable;
use protocol::ProtocolParams;

/// Mainnet inscription rules (old hacash-params `mint_rules.inscription`).
pub const MAINNET_INSCRIPTION_RULES: InscriptionRules = InscriptionRules {
    cooldown_blocks: 200,
    content_max_bytes: protocol::mainnet::consts::INSCRIPTION_CONTENT_MAX_BYTES,
    readable_type_max: protocol::mainnet::consts::INSCRIPTION_READABLE_TYPE_MAX,
    max_per_diamond: protocol::mainnet::consts::INSCRIPTION_MAX_PER_DIAMOND,
    append_free_max: 10,
    append_tier1_max: 40,
    append_tier2_max: 100,
};

/// Mainnet diamond-mint windows (old hacash-params `mint_rules.diamond`;
/// the two wire-rule windows are `consts::HACD_CUSTOM_MESSAGE_AFTER` /
/// `consts::HACD_BURN_AFTER`).
pub const MAINNET_DIAMOND_MINT_RULES: DiamondMintRules = DiamondMintRules {
    average_bid_burn_after: 40_000,
    visual_gene_block_hash_after: 40_000,
    visual_gene_bid_fee_after: 41_000,
};

/// Mainnet asset windows (old `mint_rules.asset_alive_height` /
/// `asset_mainnet_min_serial`).
pub const MAINNET_ASSET_RULES: AssetRules = AssetRules {
    alive_height: 765_432,
    min_serial: 1025,
};

pub const MAINNET_CHAIN_ID: u32 = 0;
pub const GENESIS_HASH: [u8; 32] = [
    0x00, 0x00, 0x00, 0x07, 0x77, 0x90, 0xba, 0x2f, 0xcd, 0xea, 0xef, 0x4a, 0x42, 0x99, 0xd9, 0xb6,
    0x67, 0x13, 0x5b, 0xac, 0x57, 0x7c, 0xe2, 0x04, 0xde, 0xe8, 0x38, 0x8f, 0x1b, 0x97, 0xf7, 0xe6,
];

pub const COMPUTE_LIMIT_BYTE: u8 = 72;
pub const RESOURCE_LIMIT_BYTE: u8 = 56;
pub const STORAGE_LIMIT_BYTE: u8 = 99;

// --- CT0 inline parameter set (orchestrator contract, D12 values) ----------

/// Top-level action count cap (old `MAINNET_PARAMS.protocol.tx_actions_max`).
pub const TX_ACTIONS_MAX: u32 = 200;
/// AST tree depth cap (old `MAINNET_PARAMS.protocol.ast_tree_depth_max`).
pub const AST_TREE_DEPTH_MAX: u32 = 6;
/// Type-3 deterministic signer set cap (old `max_type3_signers`).
pub const MAX_TYPE3_SIGNERS: u32 = 200;
/// Per-action `TexCellRepeat` times ceiling (old `tex_repeat_times_max`).
pub const TEX_REPEAT_TIMES_MAX: u16 = 200;
/// Per-action expanded `times x cells` ceiling (old `tex_repeat_cells_max`).
pub const TEX_REPEAT_CELLS_MAX: u32 = 1024;
/// Tx-wide `times x cells` ceiling over repeat actions only
/// (old `tex_repeat_cells_max_per_tx`).
pub const TEX_REPEAT_CELLS_MAX_PER_TX: u32 = 1024;
/// Gas charged before every AST child run (old `ast_snapshot_try_gas`).
pub const AST_SNAPSHOT_TRY_GAS: i64 = 40;
/// Type-1 transactions are rejected above this height
/// (old `MAINNET_PARAMS.protocol.type1_deprecated_after_height`).
pub const TYPE1_DEPRECATED_AFTER_HEIGHT: u64 = 33_033;
/// Height at which a HAC self-transfer starts requiring a positive amount
/// and sufficient balance (old `base/src/ledger/operate.rs` self-transfer rule).
pub const HAC_SELF_TRANSFER_BALANCE_CHECK_FROM: u64 = 200_000;
/// `TexCellRepeat` refusal window `[from, until)` (old
/// `base/runtime/upgrade.rs` `TEX_REPEAT_DISABLE_{FROM,UNTIL}_HEIGHT`,
/// `[800_000, 802_500)` — E-T3 corrected the profile to the old constant).
pub const TEX_REPEAT_DISABLED_WINDOW: [u64; 2] = [800_000, 802_500];
/// Fitsh opcode refusal window `[from, until)` (old
/// `FITSH_OPCODES_DISABLE_{FROM,UNTIL}_HEIGHT`).
pub const FITSH_OPCODES_DISABLED_WINDOW: [u64; 2] = [800_000, 802_500];

/// Consensus-flag mask that enables named-diamond owned-list maintenance
/// (old `MAINNET_PARAMS.protocol.diamond_form_flag`).
pub const DIAMOND_FORM_FLAG: u64 = 1;
/// Upper bound of the diamonds one `DiaPay` may commit (old
/// `tex_diamond_pay_max`).
pub const TEX_DIAMOND_PAY_MAX: u32 = 60_000;
/// Upper bound of one `DiaGet` cell (old `tex_diamond_get_max`).
pub const TEX_DIAMOND_GET_MAX: u32 = 200;
/// Upper bound of the sum of every `DiaGet` in one transaction (old
/// `tex_diamond_get_max_per_tx`).
pub const TEX_DIAMOND_GET_MAX_PER_TX: u32 = 10_000;

// --- remaining mainnet protocol values (old MAINNET_PARAMS.protocol) --------

/// Maximum offered fee in zhu. Source: the old `MAINNET_PARAMS.protocol` section has
/// no fee-cap field; `protocol::ProtocolParams::default()` carries the
/// uncapped mainnet value `u64::MAX`.
pub const MAX_FEE: u64 = u64::MAX;
/// Fee encoding size limit activation height (old
/// `MAINNET_PARAMS.protocol.fee_size_limit_after_height`).
pub const FEE_SIZE_LIMIT_AFTER_HEIGHT: u64 = 200_000;
/// Fee byte cap active above [`FEE_SIZE_LIMIT_AFTER_HEIGHT`] (old
/// `MAINNET_PARAMS.protocol.max_fee_size_after_limit_height`).
pub const MAX_FEE_SIZE_AFTER_LIMIT_HEIGHT: u32 = 6;
/// `gas_max` byte whose budget row is the maximal fundable budget (old
/// `MAINNET_PARAMS.protocol.tx_gas_budget_cap_byte`).
pub const TX_GAS_BUDGET_CAP_BYTE: u8 = 99;
/// Fee purity floor in the chain pricing unit (old
/// `MAINNET_PARAMS.protocol.vm.initial_fee_purity_floor`,
/// 5 x 10^10 u232 = legacy 50,000 u238/byte).
pub const INITIAL_FEE_PURITY_FLOOR: u64 = 50_000_000_000;
/// Gas budget lookup table (old `GAS_BUDGET_LOOKUP_1P07_FROM_138`,
/// re-exported from `protocol` so the profile and the inline protocol default
/// share one table).
pub const GAS_BUDGET_LOOKUP_1P07_FROM_138: [u32; 256] = protocol::GAS_BUDGET_LOOKUP_1P07_FROM_138;

// --- HACD diamond mainnet rule gates (C8-DEFER resolution, values side) -----

/// Height/number gate above which `HacdMint` carries the custom-message hash
/// on the wire (old `MAINNET_PARAMS.mint_rules.diamond.custom_message_after`
/// = 20_000; the wire rule reads `number > gate`).
///
/// Mirrors `protocol::mainnet::consts::HACD_CUSTOM_MESSAGE_AFTER`, which carries the
/// same mainnet value.
pub const MAINNET_HACD_CUSTOM_MESSAGE_AFTER: u32 =
    protocol::mainnet::consts::HACD_CUSTOM_MESSAGE_AFTER;
/// Number gate above which a HACD mint settles at the live 90% burn tier
/// (old `MAINNET_PARAMS.mint_rules.diamond.burn_90_percent_after` = 30_000;
/// the `extra9` gate reads `number > gate`).
///
/// Mirrors `protocol::mainnet::consts::HACD_BURN_AFTER`, which carries the same
/// mainnet value.
pub const MAINNET_HACD_BURN_90_PERCENT_AFTER: u32 = protocol::mainnet::consts::HACD_BURN_AFTER;

// --- block reward schedule (old hacash-params) ------------------------------

/// Blocks per block-reward schedule step (old `BLOCK_REWARD_STEP_BLOCK`).
pub const BLOCK_REWARD_STEP_BLOCKS: u64 = 100_000;

/// Old `BLOCK_REWARD_SCHEDULE`: 66 reward steps (HAC per block, the value
/// `Amount::mei` consumes). Step `i` covers `[i * 100_000, (i+1) * 100_000)`;
/// beyond the last step the old lookup falls back to 1, which equals the last
/// entry, so the last step extends to `u64::MAX` in the reward table.
pub const BLOCK_REWARD_SCHEDULE: [u8; 66] = [
    1, 1, 2, 3, 5, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 8, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 3, 3, 3, 3, 3, 3,
    3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1,
];

/// Mainnet protocol parameters.
pub fn protocol_params() -> ProtocolParams {
    ProtocolParams {
        max_tx_size: MAX_TX_SIZE,
        max_fee: MAX_FEE,
        tx_actions_max: TX_ACTIONS_MAX,
        ast_tree_depth_max: AST_TREE_DEPTH_MAX,
        max_type3_signers: MAX_TYPE3_SIGNERS,
        tex_repeat_times_max: TEX_REPEAT_TIMES_MAX,
        tex_repeat_cells_max: TEX_REPEAT_CELLS_MAX,
        tex_repeat_cells_max_per_tx: TEX_REPEAT_CELLS_MAX_PER_TX,
        ast_snapshot_try_gas: AST_SNAPSHOT_TRY_GAS,
        type1_deprecated_after_height: TYPE1_DEPRECATED_AFTER_HEIGHT,
        fee_size_limit_after_height: FEE_SIZE_LIMIT_AFTER_HEIGHT,
        max_fee_size_after_limit_height: MAX_FEE_SIZE_AFTER_LIMIT_HEIGHT,
        tex_repeat_disabled_from_height: TEX_REPEAT_DISABLED_WINDOW[0],
        tex_repeat_disabled_until_height: TEX_REPEAT_DISABLED_WINDOW[1],
        gas_budget_lookup: GAS_BUDGET_LOOKUP_1P07_FROM_138,
        tx_gas_budget_cap_byte: TX_GAS_BUDGET_CAP_BYTE,
        initial_fee_purity_floor: INITIAL_FEE_PURITY_FLOOR,
        fee_purity_reductions: Vec::new(),
        diamond_form_flag: DIAMOND_FORM_FLAG,
        tex_diamond_pay_max: TEX_DIAMOND_PAY_MAX,
        tex_diamond_get_max: TEX_DIAMOND_GET_MAX,
        tex_diamond_get_max_per_tx: TEX_DIAMOND_GET_MAX_PER_TX,
    }
}

/// Mainnet block-reward schedule as a `RewardTable` section (66 steps, desc
/// by `from_height`, amounts are the mei integers `Amount::mei` consumes).
pub fn reward_table() -> RewardTable {
    let mut steps = Vec::with_capacity(BLOCK_REWARD_SCHEDULE.len());
    for (idx, reward) in BLOCK_REWARD_SCHEDULE.iter().enumerate().rev() {
        steps.push((idx as u64 * BLOCK_REWARD_STEP_BLOCKS, u64::from(*reward)));
    }
    RewardTable { steps }
}

/// Assemble the full table A profile: both sections under their contract
/// section names (`protocol.params`, `mint.reward`).
///
/// The returned table is caller-passed data (D12): consumers read sections
/// with `ParamTable::get::<T>` and a missing section stays a hard error.
pub fn table_a() -> ParamTable {
    let mut table = ParamTable::new();
    put_all(&mut table, protocol_params());
    table
}

/// Table A with the `max_fee` cap replaced by `fee_cap`; every other value
/// is identical to [`table_a`]. Used to prove in one process that tx
/// construction reads parameters at runtime (D12): the same builder accepts
/// a fee under one cap and rejects it under the other.
pub fn table_a_fee_variant(fee_cap: u64) -> ParamTable {
    let mut params = protocol_params();
    params.max_fee = fee_cap;
    let mut table = ParamTable::new();
    put_all(&mut table, params);
    table
}

/// Put the two sections into a freshly created table. A fresh `ParamTable`
/// cannot hold duplicate section names, so registration cannot fail here.
fn put_all(table: &mut ParamTable, params: ProtocolParams) {
    table
        .put(params)
        .expect("fresh table: no duplicate protocol.params");
    table
        .put(reward_table())
        .expect("fresh table: no duplicate mint.reward");
}

#[cfg(test)]
mod tests;
