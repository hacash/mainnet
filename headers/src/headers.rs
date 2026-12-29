//! Mainnet header checks without block bodies, storage or execution.
pub use super::difficulty::{claimed_target, ASERT_START_TARGET_NUM, ASERT_UPGRADE_HEIGHT};
use super::difficulty::{hash_bigger_than, DifficultyGnr, DifficultyTarget};
use crate::block_hash;
use base::types::{header::BLOCK_VERSION, BlockHeader};
use field::{Hash, Uint5};
use mainnet_mint_params as params;
use sys::{codes, errc, Rerr, Ret};

/// Verify a child of a trusted parent and return its computed hash. After
/// activation, supply the authenticated ASERT anchor on the parent's branch.
/// This does not check the body, transaction root, coinbase or resulting state.
pub fn verify_header(
    header: &BlockHeader,
    parent: &BlockHeader,
    validation_time: u64,
    anchor: Option<&BlockHeader>,
) -> Ret<Hash> {
    if header.version != BLOCK_VERSION
        || header.height > Uint5::MAX
        || parent.height.checked_add(1) != Some(header.height)
        || header.tx_count == 0
        || header.tx_count as usize > params::MAX_BLOCK_TXS
    {
        return Err(errc(
            codes::LEDGER_RULE,
            "invalid mainnet header layout or height",
        ));
    }
    if header.prev_hash != block_hash(parent.height, &parent.encode_intro()) {
        return Err(errc(codes::LEDGER_RULE, "header parent hash mismatch"));
    }
    check_time(header, parent, validation_time)?;
    let pow = block_hash(header.height, &header.encode_intro());
    check_claim(header, pow)?;
    let difficulty = DifficultyGnr::from_mint_params(&params::mint_params());
    if !difficulty.is_pre_asert_mainnet(header.height) {
        let target = difficulty.asert_with_anchor(
            parent.difficulty,
            header.height,
            header.timestamp.value(),
            || {
                Ok(anchor
                    .filter(|h| {
                        h.height == ASERT_UPGRADE_HEIGHT
                            && h.difficulty == ASERT_START_TARGET_NUM
                            && (parent.height != ASERT_UPGRADE_HEIGHT || *h == parent)
                    })
                    .map(|h| h.timestamp.value()))
            },
        )?;
        check_target(header, &target, || pow)?;
    }
    Ok(pow)
}

pub fn check_claim(header: &BlockHeader, pow: Hash) -> Rerr {
    let target = claimed_target(header.height, header.difficulty);
    if hash_bigger_than(pow.as_ref(), &target) {
        return Err(errc(
            codes::LEDGER_RULE,
            format!(
                "block data PoW check failed at height {}: hash exceeds claimed difficulty target",
                header.height
            ),
        ));
    }
    Ok(())
}

pub fn check_time(header: &BlockHeader, parent: &BlockHeader, validation_time: u64) -> Rerr {
    if header.timestamp.value() > validation_time {
        return Err(sys::errf!(
            "block timestamp {} is in the future (now {})",
            header.timestamp.value(),
            validation_time
        ));
    }
    if header.timestamp.value() <= parent.timestamp.value() {
        return Err(sys::errf!(
            "block timestamp {} must be later than parent timestamp {}",
            header.timestamp.value(),
            parent.timestamp.value()
        ));
    }
    Ok(())
}

pub fn check_target(
    header: &BlockHeader,
    target: &DifficultyTarget,
    pow: impl FnOnce() -> Hash,
) -> Rerr {
    let curhei = header.height;
    if target.num != header.difficulty {
        return Err(errc(
            codes::LEDGER_RULE,
            format!(
                "height {} PoW difficulty check failed: expected {} but got {}",
                curhei, target.num, header.difficulty
            ),
        ));
    }
    let pow = pow();
    if hash_bigger_than(pow.as_ref(), &target.hash) {
        return Err(errc(
            codes::LEDGER_RULE,
            format!(
                "height {} PoW hashrates check failed: must not exceed {:?} but got {:?}",
                curhei, target.hash, pow
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
