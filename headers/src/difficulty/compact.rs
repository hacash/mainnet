//! Convert between compact targets, big integers and 32-byte PoW bounds.
//! Keep the historical switch in `claimed_target` for early blocks.

use num_bigint::BigUint;

/// Compact difficulty expanded to its 32-byte PoW bound (old
/// `DifficultyTarget` minus the unused raw `big` handle; the compact `num`
/// and the bound `hash` are what every check consumes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DifficultyTarget {
    pub num: u32,
    pub hash: [u8; 32],
}

impl DifficultyTarget {
    pub fn from_num(num: u32) -> Self {
        Self::from_big(u32_to_biguint(num))
    }

    pub(super) fn from_big(big: BigUint) -> Self {
        let num = biguint_to_u32(&big);
        Self {
            num,
            hash: difficulty_target(num),
        }
    }
}

/// Compact PoW bound for `scale ×` a header difficulty (old
/// `scaled_compact_hash`; used by the low-bid fence in the admission book).
pub fn scaled_compact_hash(diff: u32, scale: u32) -> [u8; 32] {
    DifficultyTarget::from_big(u32_to_biguint(diff) * BigUint::from(scale)).hash
}

pub(super) fn u32_to_biguint(diff: u32) -> BigUint {
    BigUint::from_bytes_be(&difficulty_target(diff))
}

fn biguint_to_hash(bn: &BigUint) -> [u8; 32] {
    let res = bn.to_bytes_be();
    if res.len() > 32 {
        // Targets above the 256-bit hash space are equivalent to the maximum
        // representable target.
        return [255u8; 32];
    }
    let mut hash = [0u8; 32];
    hash[32 - res.len()..].copy_from_slice(&res);
    hash
}

/// Big-endian byte compare: `a > b` (old `hash_bigger_than`).
pub fn hash_bigger_than(a: &[u8], b: &[u8]) -> bool {
    let sz = a.len().min(b.len());
    for i in 0..sz {
        if a[i] > b[i] {
            return true;
        } else if a[i] < b[i] {
            return false;
        }
    }
    false
}

fn biguint_to_u32(big: &BigUint) -> u32 {
    hash_to_u32(&biguint_to_hash(big))
}

/// Compact difficulty `u32` -> 32-byte target hash (mainnet-compatible bit
/// packing).
pub fn difficulty_target(num: u32) -> [u8; 32] {
    if num == 0 {
        return [0u8; 32];
    }
    let numbts = num.to_be_bytes();
    let lzero = 255usize.saturating_sub(numbts[0] as usize);
    let bits2 = [
        byte_to_bits(numbts[1]),
        byte_to_bits(numbts[2]),
        byte_to_bits(numbts[3]),
    ]
    .concat();
    let keep = BITS.saturating_sub(lzero).min(bits2.len());
    let mut bits = Vec::with_capacity(BITS);
    bits.extend(std::iter::repeat_n(0u8, lzero));
    bits.extend_from_slice(&bits2[..keep]);
    bits.resize(BITS, 0);
    bits_to_bytes(bits.as_slice().try_into().expect("256 bits"))
}

pub fn claimed_target(height: u64, compact: u32) -> [u8; 32] {
    // Go mint/difficulty/algo_v2.go switches from algo.go's V1 at 288 * 160.
    if height >= 46_080 {
        return difficulty_target(compact);
    }

    let numbts = compact.to_be_bytes();
    let lzero = 255 - numbts[0] as usize;
    // V1 discards the final partial byte before padding the target with zeros.
    let end = ((lzero + 25) / 8 * 8).min(BITS);
    let mut bits = [0u8; BITS];
    bits[lzero] = 1;
    let mantissa = numbts[1..].iter().flat_map(|&byte| byte_to_bits(byte));
    for (slot, bit) in bits[lzero + 1..end].iter_mut().zip(mantissa) {
        *slot = bit;
    }
    bits_to_bytes(&bits)
}

/// 32-byte target hash -> nearest compact difficulty (verbatim port of the
/// old `hash_to_u32`).
fn hash_to_u32(hx: &[u8; 32]) -> u32 {
    let bits = bytes_to_bits(hx).to_vec();
    let lzero = left_zero(&bits);
    if lzero >= BITS {
        return 0;
    }
    let mut body = bits[lzero..].to_vec();
    body.truncate(24);
    body.resize(24, 1);
    let mut padded = body;
    padded.resize(BITS, 0);
    let reshx = bits_to_bytes(padded.as_slice().try_into().expect("256 bits"));
    let mut u32bts = [0u8; 4];
    u32bts[0] = 255 - lzero as u8;
    u32bts[1] = reshx[0];
    u32bts[2] = reshx[1];
    u32bts[3] = reshx[2];
    u32::from_be_bytes(u32bts)
}

const HXS: usize = 32;
const BITS: usize = HXS * 8;

fn left_zero(buf: &[u8]) -> usize {
    for (i, a) in buf.iter().enumerate() {
        if *a > 0 {
            return i;
        }
    }
    buf.len()
}

fn bits_to_bytes(bits: &[u8; BITS]) -> [u8; HXS] {
    let mut res = [0u8; HXS];
    for (i, slot) in res.iter_mut().enumerate() {
        let x = i * 8;
        *slot = bits_to_byte(bits[x..x + 8].try_into().expect("8 bits"));
    }
    res
}

fn bytes_to_bits(bytes: &[u8; HXS]) -> [u8; BITS] {
    let mut res = [0u8; BITS];
    for (i, b) in bytes.iter().enumerate() {
        let bits = byte_to_bits(*b);
        res[i * 8..(i + 1) * 8].copy_from_slice(&bits);
    }
    res
}

fn bits_to_byte(bits: [u8; 8]) -> u8 {
    bits[7]
        + 2 * bits[6]
        + 4 * bits[5]
        + 8 * bits[4]
        + 16 * bits[3]
        + 32 * bits[2]
        + 64 * bits[1]
        + 128 * bits[0]
}

fn byte_to_bits(b: u8) -> [u8; 8] {
    [
        (b >> 7) & 0x1,
        (b >> 6) & 0x1,
        (b >> 5) & 0x1,
        (b >> 4) & 0x1,
        (b >> 3) & 0x1,
        (b >> 2) & 0x1,
        (b >> 1) & 0x1,
        b & 0x1,
    ]
}
