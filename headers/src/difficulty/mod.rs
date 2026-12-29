//! Mainnet difficulty retargeting. Before [`ASERT_UPGRADE_HEIGHT`] the
//! target follows the parent. ASERT uses history and the activation anchor.
//! The compact target format is shared with block admission.

mod compact;
use compact::u32_to_biguint;
pub use compact::{
    claimed_target, difficulty_target, hash_bigger_than, scaled_compact_hash, DifficultyTarget,
};

use num_bigint::BigUint;

use base::consensus::MintParams;
use sys::{codes, errc, Ret};

/// Compact difficulty ceiling (old `LOWEST_DIFFICULTY`).
pub const LOWEST_DIFFICULTY: u32 = 0xffff_ffff;

/// Mainnet ASERT activation height (inclusive).
pub const ASERT_UPGRADE_HEIGHT: u64 = 738_654;
/// Compact target seeded at the activation height.
pub const ASERT_START_TARGET_NUM: u32 = 0xe9cf_ffff;

const ASERT_HALF_LIFE: i64 = 10_800;
const ASERT_RADIX_BITS: u32 = 16;
const ASERT_RADIX: i64 = 1i64 << ASERT_RADIX_BITS;
const ASERT_POLY_1: u128 = 195_766_423_245_049;
const ASERT_POLY_2: u128 = 971_821_376;
const ASERT_POLY_3: u128 = 5127;
const ASERT_POLY_TERM_SHIFT: usize = 48;
const ASERT_EASING_MAX_SCALE: u8 = 2;

/// Difficulty-relevant parameter slice (old `DifficultyConfig`, mainnet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DifficultyConfig {
    pub difficulty_adjust_blocks: u64,
    pub difficulty_group_blocks: u64,
    pub each_block_target_time: u64,
}

impl DifficultyConfig {
    /// Slice the consensus mint parameters (old `from_mint_params` with the
    /// mainnet chain id fixed).
    pub const fn from_mint_params(params: &MintParams) -> Self {
        Self {
            difficulty_adjust_blocks: params.difficulty_adjust_blocks,
            difficulty_group_blocks: params.difficulty_group_blocks,
            each_block_target_time: params.each_block_target_time,
        }
    }
}

/// Mainnet difficulty generator (old `DifficultyGnr`, mainnet branch).
#[derive(Clone, Copy, Debug)]
pub struct DifficultyGnr {
    cnf: DifficultyConfig,
}

impl DifficultyGnr {
    /// Build from the mainnet mint parameters; keeps the old constructor
    /// invariants (positive, group divides window).
    fn new(cnf: DifficultyConfig) -> Self {
        assert!(cnf.difficulty_adjust_blocks > 0);
        assert!(cnf.difficulty_group_blocks > 0);
        assert_eq!(
            cnf.difficulty_adjust_blocks % cnf.difficulty_group_blocks,
            0
        );
        Self { cnf }
    }

    /// The kit's difficulty configuration (kit mint params).
    pub fn from_mint_params(params: &MintParams) -> Self {
        Self::new(DifficultyConfig::from_mint_params(params))
    }

    pub fn is_asert_height(&self, hei: u64) -> bool {
        hei >= ASERT_UPGRADE_HEIGHT
    }

    /// Mainnet heights before the ASERT activation: the old arrival and
    /// before-execute checks skip difficulty entirely there.
    pub fn is_pre_asert_mainnet(&self, hei: u64) -> bool {
        !self.is_asert_height(hei)
    }

    pub fn adjust_blocks(&self) -> u64 {
        self.cnf.difficulty_adjust_blocks
    }

    /// ASERT target (old `target_asert`): anchored at
    /// `(ASERT_UPGRADE_HEIGHT, ASERT_START_TARGET_NUM)`; the anchor
    /// timestamp is read from the history. `hei == ASERT_UPGRADE_HEIGHT`
    /// returns the seed target itself.
    pub fn asert_with_anchor(
        &self,
        prevdiff: u32,
        hei: u64,
        blkt: u64,
        anchor: impl FnOnce() -> Ret<Option<u64>>,
    ) -> Ret<DifficultyTarget> {
        let upgrade_hei = ASERT_UPGRADE_HEIGHT;
        if hei == upgrade_hei {
            return Ok(DifficultyTarget::from_num(ASERT_START_TARGET_NUM));
        }
        let anchor_time = anchor()?.ok_or_else(|| {
            errc(
                codes::LEDGER_RULE,
                format!("difficulty block missing: block_height={}", upgrade_hei),
            )
        })?;
        let anchor_target = u32_to_biguint(ASERT_START_TARGET_NUM);
        let time_delta = blkt as i128 - anchor_time as i128;
        let height_delta = hei as i128 - upgrade_hei as i128;
        let exponent = ((time_delta - self.cnf.each_block_target_time as i128 * height_delta)
            * ASERT_RADIX as i128)
            / ASERT_HALF_LIFE as i128;
        let num_shifts = exponent >> ASERT_RADIX_BITS;
        let frac = (exponent - (num_shifts << ASERT_RADIX_BITS)) as u128;
        let frac2 = frac * frac;
        let frac3 = frac2 * frac;
        let factor = (((ASERT_POLY_1 * frac
            + ASERT_POLY_2 * frac2
            + ASERT_POLY_3 * frac3
            + (1u128 << (ASERT_POLY_TERM_SHIFT - 1)))
            >> ASERT_POLY_TERM_SHIFT)
            + ASERT_RADIX as u128) as u64;
        let prev_target = u32_to_biguint(prevdiff);
        let ease_target = prev_target * BigUint::from(ASERT_EASING_MAX_SCALE);
        let max_target = u32_to_biguint(LOWEST_DIFFICULTY);
        let mut next_target = anchor_target * BigUint::from(factor);
        if num_shifts < 0 {
            next_target >>= (-num_shifts) as usize;
        } else if num_shifts > 0 {
            next_target <<= num_shifts as usize;
        }
        next_target >>= ASERT_RADIX_BITS as usize;
        if next_target == BigUint::default() {
            return Ok(DifficultyTarget::from_big(BigUint::from(1u8)));
        }
        if next_target > ease_target {
            next_target = ease_target;
        }
        if next_target > max_target {
            return Ok(DifficultyTarget::from_num(LOWEST_DIFFICULTY));
        }
        Ok(DifficultyTarget::from_big(next_target))
    }
}
