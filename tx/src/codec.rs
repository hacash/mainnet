//! Typed encoding, signature attachment and verification for user transactions.
use crate::{TxSpec, UserAction, UserTransaction};
use base::action::ActionDescribe;
use base::types::{sign_address, sign_hash_for, verify_one_sign, TxBuilder, TxProtocol, TxSign};
use field::Decode;
use field::{AddrOrList, Address, Amount, Encode, Json, Sign};
use sys::{errf, Ret};

pub fn action_json(action: &impl ActionDescribe) -> String {
    let mut json = Json::new();
    action.to_json(&mut json);
    json.into_string()
}

pub fn decode_action_exact(bytes: &[u8], ctx: chain_policy::DecodeContext) -> Ret<UserAction> {
    field::decode_exact(bytes, ctx, |_, _| errf!("trailing bytes after action"))
}

pub fn build(
    spec: TxSpec,
    addresses: Option<AddrOrList>,
    signs: Vec<Sign>,
    ctx: chain_policy::DecodeContext,
) -> Ret<Vec<u8>> {
    let main = spec.main;
    let mut builder = TxBuilder::from_transaction(spec.into_transaction(ctx)?);
    if let Some(list) = addresses {
        if list.to_list().first() != Some(&main) {
            return Err(errf!("main must equal addrlist primary address"));
        }
        list.validate(ctx)?;
        builder.set_addrlist(list)?;
    }
    // push_sign replaces an existing key. Reject duplicate inputs instead of
    // silently turning malformed decoded bytes into a different signed body.
    let mut keys = signs
        .iter()
        .map(|s| s.publickey.as_array())
        .collect::<Vec<_>>();
    keys.sort_unstable();
    if keys.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(errf!("duplicate public key in signatures"));
    }
    for sign in signs {
        builder.push_sign(sign, ctx.address_policy)?;
    }
    Ok(builder.build().encode())
}

pub fn encode_without_signs(tx: &UserTransaction) -> Ret<Vec<u8>> {
    match tx {
        UserTransaction::Standard(tx) => Ok(tx.encode_without_signs()),
        UserTransaction::Prelude(_) => Err(errf!("type 0 is not supported by the SDK profile")),
    }
}

#[derive(Default)]
pub struct TxSignatureReport {
    pub required: Vec<Address>,
    pub present: Vec<Address>,
    pub valid: Vec<Address>,
    pub missing: Vec<Address>,
    pub invalid: Vec<Address>,
}
pub fn signature_report(
    tx: &UserTransaction,
    policy: &chain_policy::ChainPolicy,
) -> Ret<TxSignatureReport> {
    let mut report = TxSignatureReport {
        required: tx.req_sign(policy)?,
        present: tx
            .signs()
            .iter()
            .map(|sig| sign_address(sig, policy))
            .collect::<Ret<_>>()?,
        ..Default::default()
    };
    if tx.ty() == base::types::TX_TYPE_3 {
        let mut sorted = report.present.clone();
        sorted.sort_unstable();
        for (i, addr) in sorted.iter().enumerate() {
            if !report.required.contains(addr) || (i > 0 && sorted[i - 1] == *addr) {
                report.invalid.push(*addr);
            }
        }
        report.invalid.dedup();
    }
    for list in [&mut report.required, &mut report.present] {
        list.sort();
        list.dedup();
    }
    for a in &report.required {
        if !report.present.contains(a) {
            report.missing.push(*a);
        } else if report.invalid.contains(a) {
            continue;
        } else if verify_one_sign(&sign_hash_for(tx, a), a, tx.signs(), policy).unwrap_or(false) {
            report.valid.push(*a);
        } else {
            report.invalid.push(*a);
        }
    }
    Ok(report)
}

pub fn settlement_amount(pricing: u128) -> Amount {
    Amount::coin_u128(
        pricing.div_ceil(protocol::SETTLEMENT_SCALE),
        protocol::GAS_SETTLEMENT_UNIT,
    )
}
