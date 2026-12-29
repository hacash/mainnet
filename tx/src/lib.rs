#![forbid(unsafe_code)]

//! Offline mainnet user action set and transaction
//! construction (CORE-TYPES spec §10/§11, L5/L6).
//!
//! The SDK action set is derived from the mainnet action groups through
//! `hacash_params::mainnet_actions!` with the SDK profile:
//! `scope = CALL_ONLY` items are filtered out, and the
//! generated enum is codec-only (`Encode`/`Decode`/`ActionWire`/
//! `ActionConf`/`ActionDescribe`/`from_json` plus the AST containers).
//! HACD minting is represented by its wire type.
//!
//! `PreludeStub` is the SDK's placeholder type-0 body (spec §11): decoding
//! wire type 0 fails with "type 0 is not supported by the SDK profile".
//! Type-1 envelopes decode with the same wire layout as type 2/3 but are
//! rejected by the construction/policy layer (only types 2 and 3 are supported by
//! the wallet).
//!
//! `fixtures` is a dev-dependency. No execution feature exists in its
//! manifest.

use base::action::{ActionConf, ActionDescribe};
use base::types::{Transaction, TxProtocol, TxSign};
use field::{Address, Amount, Decode, Encode, Fixed16, Hash};
use sys::{codes, errc, Rerr, Ret};

pub mod bindings;
pub mod codec;
pub mod policy;
pub mod txbuild;

pub use bindings::{action_binding, action_bindings, binding_of, ACTION_BINDINGS};
pub use hacash_params::address_policy as mainnet_address_policy;
pub use policy::{check_user_transaction, check_user_tx_type, is_user_tx_type, USER_TX_TYPES};
pub use txbuild::{build_transaction, decode_transaction, sign_transaction, TxSpec};

hacash_params::mainnet_actions! {
    enum: UserAction,
    profile: sdk,
    bindings: UserBinding,
}

/// SDK placeholder type-0 prelude body (spec §11): wire type 0 is NOT
/// registered in the SDK profile, so decode always fails. It cannot use
/// `DefaultPreludeTx`, whose wire differs from mainnet's `CoinbaseTx`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PreludeStub;

impl PreludeStub {
    /// Wire type byte this placeholder represents (always 0).
    pub const TYPE: u8 = 0;
}

impl Encode for PreludeStub {
    fn size(&self) -> usize {
        0
    }

    fn encode_to(&self, _out: &mut Vec<u8>) {}
}

impl<C: Copy> Decode<C> for PreludeStub {
    fn validate(&self, _ctx: C) -> sys::Ret<()> {
        Ok(())
    }
    fn decode(_buf: &[u8], _ctx: C) -> Ret<(Self, usize)> {
        Err(errc(
            codes::INVALID_FORMAT,
            "type 0 is not supported by the SDK profile",
        ))
    }
}

impl TxProtocol for PreludeStub {
    type Action = UserAction;

    fn ty(&self) -> u8 {
        Self::TYPE
    }

    fn main(&self) -> Address {
        Address::default()
    }

    fn addrs(&self) -> Vec<Address> {
        vec![Address::default()]
    }

    fn fee(&self) -> &Amount {
        Amount::zero_ref()
    }

    fn fee_pay(&self) -> Amount {
        Amount::zero()
    }

    fn fee_got(&self) -> Amount {
        Amount::zero()
    }

    fn timestamp(&self) -> &field::Timestamp {
        field::Timestamp::zero_ref()
    }

    fn author(&self) -> Option<Address> {
        None
    }

    fn fee_receiver(&self) -> Option<Address> {
        None
    }

    fn block_message(&self) -> Option<&Fixed16> {
        None
    }

    fn is_block_prelude(&self) -> bool {
        true
    }
}

impl TxSign for PreludeStub {
    fn id(&self) -> Hash {
        Hash::from(sys::calculate_hash(self.encode()))
    }

    fn hash(&self) -> Hash {
        self.id()
    }

    fn req_sign(&self, _policy: &chain_policy::ChainPolicy) -> Ret<Vec<Address>> {
        Ok(Vec::new())
    }

    fn verify_signature(&self, _policy: &chain_policy::ChainPolicy) -> Rerr {
        Err(sys::errf!("type 0 is not supported by the SDK profile"))
    }
}

/// The SDK transaction type (spec §11): the SDK `Action` enum with the
/// placeholder type-0 body. Distinct from the node leaf's transaction type;
/// the two exchange bytes only.
pub type UserTransaction = Transaction<UserAction, PreludeStub>;

/// Decode a full `UserTransaction` from a slice; trailing bytes are rejected.
pub fn decode_user_transaction(
    buf: &[u8],
    ctx: chain_policy::DecodeContext,
) -> Ret<UserTransaction> {
    field::decode_exact(buf, ctx, |_, _| {
        errc(codes::INVALID_FORMAT, "trailing bytes after transaction")
    })
}

/// Convenience re-export of the SDK action codec entry at depth 0
/// (`UserAction::from_json` inherent wrapper already enforces depth 0).
pub fn action_from_json(json: &str, ctx: chain_policy::DecodeContext) -> Ret<UserAction> {
    <UserAction as ActionDescribe>::from_json(json, 0, ctx)
}

/// Convenience re-export of an action's per-instance wire kind through the
/// `ActionConf` trait (the enum's const is a fail-closed placeholder).
pub fn action_kind(action: &UserAction) -> u16 {
    <UserAction as ActionConf>::kind(action)
}

/// Convenience re-export of an action's per-instance wire NAME.
pub fn action_name(action: &UserAction) -> &'static str {
    <UserAction as base::action::ActionWire>::name(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wire type 0 is rejected by the placeholder body with the spec §11
    /// message.
    #[test]
    fn type_zero_decode_is_rejected() {
        let e =
            UserTransaction::decode(&[0u8], hacash_params::address_policy().context()).unwrap_err();
        assert_eq!(e.msg, "type 0 is not supported by the SDK profile");
        // The placeholder itself reports the same error.
        let e = PreludeStub::decode(&[0u8], ()).unwrap_err();
        assert_eq!(e.msg, "type 0 is not supported by the SDK profile");
    }

    /// Type-1 wire decodes (same layout as type 2) but the policy layer
    /// rejects it; type 2/3 pass the policy.
    #[test]
    fn type_one_wire_decodes_but_policy_rejects() {
        // Build a minimal type-1 wire transaction through the base builder
        // (bypassing the SDK construction policy on purpose).
        let main = Address::from([0u8; 21]);
        let mut builder = base::types::TxBuilder::<UserAction, PreludeStub>::standard_by(
            1,
            main,
            Amount::mei(1),
            123,
        )
        .unwrap();
        let action = action_from_json(
            r#"{"kind":1,"to":"0x000000000000000000000000000000000000000001","hacash":"1"}"#,
            hacash_params::address_policy().context(),
        )
        .unwrap();
        builder.push_action(action).unwrap();
        let tx = builder.build();
        let bytes = tx.encode();
        let decoded = decode_user_transaction(&bytes, hacash_params::address_policy().context())
            .expect("wire decodes type 1");
        assert_eq!(decoded.ty(), 1);
        assert!(!is_user_tx_type(1));
        assert!(check_user_tx_type(1).is_err());
        assert!(
            check_user_transaction(&decoded, hacash_params::address_policy().context()).is_err()
        );
        assert!(is_user_tx_type(2));
        assert!(is_user_tx_type(3));
    }

    /// The mainnet SDK enum keeps 36 kinds. HacdMint (kind 4) stays decodable.
    #[test]
    fn grouped_enum_keeps_non_call_only_actions() {
        assert_eq!(bindings::action_bindings().len(), 36);
        for binding in bindings::action_bindings() {
            assert_ne!(binding.scope, base::action::ActScope::CALL_ONLY);
        }
        assert!(fixtures::sdk_seed::SDK_GOLDEN_SEED_JSON.contains("hacd_mint"));
        // Number 100 uses the wire form without a custom message.
        let mint = action_from_json(
            r#"{"kind":4,"mint":{"diamond":"WTYUIA","number":100,"prev_hash":"0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","nonce":"0xbbbbbbbbbbbbbbbb","address":"1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9"}}"#,
         hacash_params::address_policy().context())
        .unwrap();
        let bytes = mint.encode();
        let (hacd, used) =
            UserAction::decode(&bytes, hacash_params::address_policy().context()).unwrap();
        assert_eq!(used, bytes.len());
        assert!(matches!(hacd, UserAction::HacdMint(_)));
        assert_eq!(action_kind(&hacd), 4);
    }

    /// A12: the mainnet SDK closed list refuses a second-chain kind.
    #[test]
    fn second_chain_kind_is_rejected() {
        let e = UserAction::decode(
            &[0x0A, 0x01, 0x00],
            hacash_params::address_policy().context(),
        )
        .unwrap_err();
        assert!(!e.msg.is_empty(), "{}", e.msg);
    }
}
