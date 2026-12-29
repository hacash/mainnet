//! Trust the parent and optional anchor only after authenticating their branch.
use mainnet_headers::{verify_header, BlockHeader};
use sys::{fixed_from_hex, ToHex};

fn intro(hex: &str) -> sys::Ret<BlockHeader> {
    BlockHeader::decode_intro(&fixed_from_hex::<89>(hex.as_bytes())?)
}

fn main() -> sys::Ret<()> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !(3..=4).contains(&args.len()) {
        return Err(sys::err(
            "usage: check-header PARENT_HEX HEADER_HEX TIME_SECONDS [ANCHOR_HEX]",
        ));
    }
    let parent = intro(&args[0])?;
    let candidate = intro(&args[1])?;
    let time = args[2]
        .parse()
        .map_err(|_| sys::err("invalid validation time"))?;
    let anchor = args.get(3).map(|hex| intro(hex)).transpose()?;
    let hash = verify_header(&candidate, &parent, time, anchor.as_ref())?;
    println!("{}", hash.to_hex());
    Ok(())
}
