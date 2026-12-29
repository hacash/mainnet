#![forbid(unsafe_code)]

//! Mainnet proof of work and header verification. No block history I/O.

#[cfg(feature = "verify")]
pub mod difficulty;
#[cfg(feature = "verify")]
pub mod headers;
#[cfg(feature = "verify")]
pub use base::types::BlockHeader;
#[cfg(feature = "verify")]
pub use difficulty::difficulty_target;
#[cfg(feature = "verify")]
pub use headers::verify_header;

use field::Hash;

pub fn block_hash_repeat(height: u64) -> i32 {
    (height / 50_000 + 1).min(16) as i32
}

pub fn block_hash(height: u64, intro: &[u8]) -> Hash {
    let repeat = block_hash_repeat(height);
    let reshash = sys::calculate_hash(intro);
    Hash::from(x16rs::x16rs_hash(repeat, &reshash))
}
