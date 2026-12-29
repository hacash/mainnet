#![forbid(unsafe_code)]

//! The mainnet block production limits and schedule, independent of any action set.
use base::consensus::MintParams;

pub const MAX_TX_SIZE: u64 = 16 * 1024;
pub const MAX_BLOCK_TXS: usize = 1000;
pub const MAX_BLOCK_SIZE: usize = 1024 * 1024;
pub const EACH_BLOCK_TARGET_TIME: u64 = 300;
pub const DIFFICULTY_ADJUST_BLOCKS: u64 = 288;
pub const DIFFICULTY_GROUP_BLOCKS: u64 = 4;

pub const fn mint_params() -> MintParams {
    MintParams {
        max_block_txs: MAX_BLOCK_TXS,
        max_block_size: MAX_BLOCK_SIZE,
        max_tx_size: MAX_TX_SIZE as usize,
        each_block_target_time: EACH_BLOCK_TARGET_TIME,
        difficulty_adjust_blocks: DIFFICULTY_ADJUST_BLOCKS,
        difficulty_group_blocks: DIFFICULTY_GROUP_BLOCKS,
    }
}

#[test]
fn const_mainnet_limits_and_schedule() {
    const MAINNET: MintParams = mint_params();
    assert_eq!(
        MAINNET,
        MintParams {
            max_block_txs: 1_000,
            max_block_size: 1_048_576,
            max_tx_size: 16_384,
            each_block_target_time: 300,
            difficulty_adjust_blocks: 288,
            difficulty_group_blocks: 4,
        }
    );
}
