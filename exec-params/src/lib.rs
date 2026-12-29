#![forbid(unsafe_code)]

//! Mainnet execution parameter tables shared by the node and offline simulators.

use base::params::ParamTable;
use hacash_params::{
    protocol_params, reward_table, DIAMOND_FORM_FLAG, FITSH_OPCODES_DISABLED_WINDOW,
    HAC_SELF_TRANSFER_BALANCE_CHECK_FROM, MAINNET_ASSET_RULES, MAINNET_DIAMOND_MINT_RULES,
    MAINNET_INSCRIPTION_RULES, MAX_TX_SIZE,
};
use hvm::contract_vm::{ContractStorageFeeParams, VmFeePurityParams};

pub use hacash_params::{mint_params, MAINNET_CHAIN_ID};

/// Gas budget bytes in compute, resource and storage order.
pub const LIMITS: [u8; 3] = [
    hacash_params::COMPUTE_LIMIT_BYTE,
    hacash_params::RESOURCE_LIMIT_BYTE,
    hacash_params::STORAGE_LIMIT_BYTE,
];

/// Common inputs only. Consumers supply their own address policy, host functions
/// and runtime. Use the individual accessors when a full table is unnecessary.
pub struct ExecutionProfile {
    pub chain_id: u32,
    pub mint: base::consensus::MintParams,
    pub params: ParamTable,
    pub limits: [u8; 3],
    pub flags_at: fn(u64) -> base::upgrade::UpgradeFlags,
    pub protocol_rules_at: fn(u64) -> base::tx_view::ProtocolRules,
}

pub fn execution_profile() -> ExecutionProfile {
    ExecutionProfile {
        chain_id: MAINNET_CHAIN_ID,
        mint: mint_params(),
        params: execution_params(),
        limits: LIMITS,
        flags_at,
        protocol_rules_at,
    }
}

pub fn contract_storage_fee_params() -> ContractStorageFeeParams {
    ContractStorageFeeParams {
        rule_version: 1,
        target_capacity_blocks: 1_000,
        curve_steps: 1_000,
        period_floor: 10,
        max_block_discount_bytes: MAX_TX_SIZE,
        store_perm_periods_max: 10_000,
        supplement_schedule: vec![(0, 1_000)],
    }
}

pub fn vm_fee_purity_params() -> VmFeePurityParams {
    vm_fee_purity_from(&protocol_params())
}

fn vm_fee_purity_from(params: &protocol::ProtocolParams) -> VmFeePurityParams {
    VmFeePurityParams {
        initial_floor: params.initial_fee_purity_floor,
        reductions: params.fee_purity_reductions.clone(),
    }
}

/// Standard execution sections. Consumers must explicitly select this profile.
pub fn execution_params() -> ParamTable {
    let mut table = ParamTable::new();
    let protocol = protocol_params();
    let vm_fee = vm_fee_purity_from(&protocol);
    table.put(protocol).expect("unique protocol parameters");
    table.put(reward_table()).expect("unique reward table");
    table
        .put(MAINNET_INSCRIPTION_RULES)
        .expect("unique inscription rules");
    table
        .put(MAINNET_DIAMOND_MINT_RULES)
        .expect("unique diamond mint rules");
    table.put(MAINNET_ASSET_RULES).expect("unique asset rules");
    table
        .put(contract_storage_fee_params())
        .expect("unique contract storage fee parameters");
    table.put(vm_fee).expect("unique VM fee purity parameters");
    table
}

fn diamond_flags() -> base::upgrade::UpgradeFlags {
    use protocol::mainnet::params::UPGRADE_DIAMOND_FORM;
    base::upgrade::UpgradeFlags(DIAMOND_FORM_FLAG).with(UPGRADE_DIAMOND_FORM)
}

/// Current execution features for new networks without historical pauses.
pub fn current_flags() -> base::upgrade::UpgradeFlags {
    diamond_flags().with(hvm::UPGRADE_FITSH_OPCODES)
}

/// One mainnet activation schedule shared by the node and offline execution tools.
pub fn flags_at(height: u64) -> base::upgrade::UpgradeFlags {
    let [from, until] = FITSH_OPCODES_DISABLED_WINDOW;
    if (from..until).contains(&height) {
        diamond_flags()
    } else {
        current_flags()
    }
}

pub fn protocol_rules_at(height: u64) -> base::tx_view::ProtocolRules {
    base::tx_view::ProtocolRules {
        skip_hac_self_transfer_balance_check: height < HAC_SELF_TRANSFER_BALANCE_CHECK_FROM,
        ..base::tx_view::ProtocolRules::default()
    }
}

#[test]
fn execution_profile_preserves_mainnet_sections_and_boundaries() {
    let table = execution_params();
    assert_eq!(
        table.get::<protocol::ProtocolParams>().unwrap(),
        protocol_params()
    );
    assert_eq!(
        table.get::<VmFeePurityParams>().unwrap().initial_floor,
        hacash_params::INITIAL_FEE_PURITY_FLOOR
    );
    assert_eq!(
        table
            .get::<ContractStorageFeeParams>()
            .unwrap()
            .max_block_discount_bytes,
        MAX_TX_SIZE
    );
    let enabled = |height| flags_at(height).has(hvm::UPGRADE_FITSH_OPCODES);
    assert!(enabled(799_999));
    assert!(!enabled(800_000));
    assert!(!enabled(802_499));
    assert!(enabled(802_500));
    assert!(protocol_rules_at(199_999).skip_hac_self_transfer_balance_check);
    assert!(!protocol_rules_at(200_000).skip_hac_self_transfer_balance_check);
}

#[test]
fn vm_and_protocol_apply_the_same_fee_schedule() {
    let mut params = protocol_params();
    let table = execution_params();
    assert_eq!(
        table.get::<VmFeePurityParams>().unwrap(),
        vm_fee_purity_from(&params)
    );
    params.fee_purity_reductions = vec![(100, 50), (200, 10)];
    let vm = vm_fee_purity_from(&params);
    for (height, expected) in [
        (99, params.initial_fee_purity_floor),
        (100, 50),
        (199, 50),
        (200, 10),
        (201, 10),
    ] {
        assert_eq!(params.floor_fee_purity_at(height), expected);
        assert_eq!(vm.floor_at(height), expected);
    }
}

#[test]
fn profile_matches_independent_reads_and_wire_limits() {
    let profile = execution_profile();
    assert_eq!(profile.chain_id, hacash_params::MAINNET_CHAIN_ID);
    assert_eq!(profile.mint, hacash_params::mint_params());
    assert_eq!(profile.params.encode_all(), execution_params().encode_all());
    let protocol = profile.params.get::<protocol::ProtocolParams>().unwrap();
    assert_eq!(profile.mint.max_tx_size as u64, protocol.max_tx_size);
    assert_eq!(profile.limits, [72, 56, 99]);
    assert_eq!(
        profile.limits.map(|n| protocol.decode_gas_budget(n)),
        [72, 56, 99].map(|n| protocol_params().decode_gas_budget(n))
    );
    for height in [199_999, 200_000, 799_999, 800_000, 802_499, 802_500] {
        assert_eq!((profile.flags_at)(height).0, flags_at(height).0);
        assert_eq!(
            (profile.protocol_rules_at)(height).skip_hac_self_transfer_balance_check,
            protocol_rules_at(height).skip_hac_self_transfer_balance_check
        );
    }
}
