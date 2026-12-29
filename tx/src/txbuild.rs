//! Transaction construction on the real base builder (D8).
//!
//! Every transaction is built through `base::types::TxBuilder<UserAction,
//! PreludeStub>` and signed with real `field::Sign` objects (`Sign::create_by`
//! over the canonical digest rule `sign_hash_for`) derived from
//! `sys::Account` keys. Type-1 envelopes are rejected by the SDK policy here
//! (wire decode still accepts them, spec §11).

use base::types::{sign_hash_for, Transaction, TxBuilder, TX_TYPE_1};
use field::Decode;
use field::{Address, Amount, Encode, Sign};
use sys::{codes, errc, Account, Ret};

use crate::policy::{check_action_protocol_costs, check_user_transaction, check_user_tx_type};
use crate::{PreludeStub, UserAction, UserTransaction};

/// Flat description of a transaction to build (the SDK build entry's input).
#[derive(Clone, Debug)]
pub struct TxSpec {
    /// Wire transaction type (2 or 3; type 1 is rejected by policy).
    pub tx_type: u8,
    /// Main address (tx signer / default endpoints).
    pub main: Address,
    /// Offered fee.
    pub fee: Amount,
    /// Transaction timestamp.
    pub timestamp: u64,
    /// Raw `gas_max` byte (type-3 budget).
    pub gas_max: u8,
    /// Typed action list in order.
    pub actions: Vec<UserAction>,
}

impl TxSpec {
    /// Plain field-order constructor.
    pub fn new(
        tx_type: u8,
        main: Address,
        fee: Amount,
        timestamp: u64,
        gas_max: u8,
        actions: Vec<UserAction>,
    ) -> Self {
        TxSpec {
            tx_type,
            main,
            fee,
            timestamp,
            gas_max,
            actions,
        }
    }
}

/// Build an unsigned SDK transaction from `spec` through
/// `base::types::TxBuilder`. The wallet profile admits types 2 and 3.
pub fn build_transaction(spec: &TxSpec, ctx: chain_policy::DecodeContext) -> Ret<UserTransaction> {
    // Reject invalid envelopes and costs before cloning a nested action tree.
    spec.validate_for_build()?;
    spec.clone().build_validated(ctx)
}

impl TxSpec {
    /// Build from owned actions, avoiding deep clones of nested ASTs.
    pub fn into_transaction(self, ctx: chain_policy::DecodeContext) -> Ret<UserTransaction> {
        self.validate_for_build()?;
        self.build_validated(ctx)
    }

    fn validate_for_build(&self) -> Ret<()> {
        check_user_tx_type(self.tx_type)?;
        if self.timestamp >= 1 << 40 {
            return Err(errc(codes::INVALID_FORMAT, "timestamp out of range"));
        }
        check_action_protocol_costs(&self.actions)
    }

    fn build_validated(self, ctx: chain_policy::DecodeContext) -> Ret<UserTransaction> {
        let mut builder = TxBuilder::<UserAction, PreludeStub>::standard_by(
            self.tx_type,
            self.main,
            self.fee,
            self.timestamp,
        )?;
        builder.set_gas_max(self.gas_max)?;
        for action in self.actions {
            builder.push_action(action)?;
        }
        let tx = builder.build();
        tx.validate(ctx)?;
        Ok(tx)
    }
}

/// Attach real `field::Sign` signatures from `signers` to `tx`, using the
/// canonical digest rule `sign_hash_for` (main signer of type 2/3 signs
/// `hash()`, every other signer signs `id`). Returns the rebuilt
/// transaction; each signature is verified as it is inserted.
pub fn sign_transaction(
    tx: &UserTransaction,
    signers: &[&Account],
    ctx: chain_policy::DecodeContext,
) -> Ret<UserTransaction> {
    let Transaction::Standard(std) = tx else {
        return Err(errc(
            codes::UNSUPPORTED,
            "only standard SDK transactions can be signed",
        ));
    };
    check_user_transaction(tx, ctx)?;
    use base::types::{TxProtocol, TxSign, TX_TYPE_3};
    if std.ty() == TX_TYPE_3 {
        let required = std.req_sign(ctx.address_policy)?;
        if signers
            .iter()
            .any(|a| !required.contains(&ctx.address_policy.account_address(*a.address())))
        {
            return Err(errc(codes::INVALID_FORMAT, "undeclared type-3 signer"));
        }
    }
    let mut builder = TxBuilder::<UserAction, PreludeStub>::from_transaction(tx.clone());
    for account in signers {
        let address = ctx.address_policy.account_address(*account.address());
        let digest = sign_hash_for(tx, &address);
        let sign = Sign::create_by(account, &digest);
        builder.push_sign_checked(sign, ctx.address_policy)?;
    }
    Ok(builder.build())
}

/// Build and sign in one step: [`build_transaction`] followed by
/// [`sign_transaction`].
pub fn build_and_sign(
    spec: &TxSpec,
    signers: &[&Account],
    ctx: chain_policy::DecodeContext,
) -> Ret<UserTransaction> {
    let unsigned = build_transaction(spec, ctx)?;
    sign_transaction(&unsigned, signers, ctx)
}

/// Decode a complete wire transaction, including historical type-1 envelopes
/// and older inscription fee encodings.
pub fn decode_transaction(buf: &[u8], ctx: chain_policy::DecodeContext) -> Ret<UserTransaction> {
    crate::decode_user_transaction(buf, ctx)
}

/// Build a standard type-2 HAC transfer action `main -> to` and sign it
/// with the sender's real account.
pub fn build_hac_transfer(
    from: &Account,
    to: Address,
    amount: Amount,
    fee: Amount,
    timestamp: u64,
    ctx: chain_policy::DecodeContext,
) -> Ret<UserTransaction> {
    let action = UserAction::TransferHacTo(protocol::transfer::TransferHacTo {
        to: field::AddrOrPtr::Addr(to),
        hacash: amount,
    });
    let spec = TxSpec::new(
        2,
        ctx.address_policy.account_address(*from.address()),
        fee,
        timestamp,
        0,
        vec![action],
    );
    build_and_sign(&spec, &[from], ctx)
}

/// The deprecated type-1 envelope constant re-exported for policy callers.
pub const DEPRECATED_TX_TYPE: u8 = TX_TYPE_1;

/// Encode a built transaction (convenience for callers holding only bytes).
pub fn encode_transaction(tx: &UserTransaction) -> Vec<u8> {
    tx.encode()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::is_user_tx_type;
    use base::types::{TxProtocol as _, TxSign as _};

    fn main_account(seed: u64) -> Account {
        Account::create_by(&seed.to_string()).unwrap()
    }

    fn sample_spec(from: &Account) -> TxSpec {
        let action = UserAction::TransferHacTo(protocol::transfer::TransferHacTo {
            to: field::AddrOrPtr::Addr(Address::from(*from.address())),
            hacash: Amount::mei(5),
        });
        TxSpec::new(
            2,
            Address::from(*from.address()),
            Amount::mei(1),
            1_755_223_764,
            0,
            vec![action],
        )
    }

    #[test]
    fn manual_actions_are_checked_before_sealing() {
        let account = main_account(12);
        let make = |to| {
            let mut spec = sample_spec(&account);
            spec.actions = vec![UserAction::TransferHacTo(
                protocol::transfer::TransferHacTo {
                    to,
                    hacash: Amount::mei(1),
                },
            )];
            spec
        };
        let policy_snapshot =
            chain_policy::ChainPolicy::from_bits(9, chain_policy::Signer::Version(0)).unwrap();
        let custom = policy_snapshot.context();
        for version in [0, 1, 3, 5, 19, 20, 255] {
            let mut raw = [8; 21];
            raw[0] = version;
            let spec = make(field::AddrOrPtr::Addr(Address::from(raw)));
            assert_eq!(
                build_transaction(&spec, hacash_params::address_policy().context()).is_ok(),
                matches!(version, 0 | 1 | 5)
            );
            assert_eq!(
                spec.into_transaction(custom).is_ok(),
                matches!(version, 0 | 3)
            );
        }
        assert!(build_transaction(
            &make(field::AddrOrPtr::Ptr(255)),
            hacash_params::address_policy().context()
        )
        .is_err());
    }

    /// Real signatures: the built transaction verifies with the real
    /// account, and `req_sign` resolves to the main account.
    #[test]
    fn build_and_sign_with_real_signatures() {
        let from = main_account(11);
        let spec = sample_spec(&from);
        let signed = build_and_sign(&spec, &[&from], hacash_params::address_policy().context())
            .expect("builds and signs");
        assert_eq!(signed.ty(), 2);
        assert_eq!(signed.signs().len(), 1);
        assert_eq!(signed.signs()[0].size(), field::Sign::SIZE);
        signed
            .verify_signature(&hacash_params::address_policy())
            .expect("real signature verifies");
        let req = signed
            .req_sign(&hacash_params::address_policy())
            .expect("req_sign resolves");
        assert_eq!(req, vec![Address::from(*from.address())]);

        let bytes = encode_transaction(&signed);
        let back = decode_transaction(&bytes, hacash_params::address_policy().context())
            .expect("wire decodes");
        assert_eq!(back.encode(), bytes, "encode == decode round-trip");
        back.verify_signature(&hacash_params::address_policy())
            .expect("decoded signature verifies");
    }

    #[test]
    fn type_three_wallet_checks_timestamp_and_signer_set() {
        let main = main_account(11);
        let mut spec = sample_spec(&main);
        spec.tx_type = 3;
        spec.timestamp = 1 << 40;
        assert!(build_transaction(&spec, hacash_params::address_policy().context()).is_err());
        spec.timestamp -= 1;
        let tx = build_transaction(&spec, hacash_params::address_policy().context()).unwrap();
        assert!(sign_transaction(
            &tx,
            &[&main_account(12)],
            hacash_params::address_policy().context()
        )
        .is_err());
        sign_transaction(&tx, &[&main], hacash_params::address_policy().context())
            .unwrap()
            .verify_signature(&hacash_params::address_policy())
            .unwrap();
    }

    /// Type 1 is rejected by build/policy while its wire still decodes.
    #[test]
    fn type_one_is_rejected_by_build_policy() {
        let from = main_account(12);
        let mut spec = sample_spec(&from);
        spec.tx_type = 1;
        let e = build_transaction(&spec, hacash_params::address_policy().context()).unwrap_err();
        assert!(e.is(codes::UNSUPPORTED), "got {e:?}");
        assert!(!is_user_tx_type(1));

        // Build a type-1 wire tx with the raw base builder (bypassing the
        // SDK policy) and confirm the SDK decoder accepts the wire.
        let mut builder = TxBuilder::<UserAction, PreludeStub>::standard_by(
            1,
            spec.main,
            Amount::mei(1),
            spec.timestamp,
        )
        .unwrap();
        builder.push_action(spec.actions[0].clone()).unwrap();
        let raw = builder.build();
        let decoded = decode_transaction(&raw.encode(), hacash_params::address_policy().context())
            .expect("type 1 wire decodes");
        assert_eq!(decoded.ty(), 1);
        assert!(
            crate::check_user_transaction(&decoded, hacash_params::address_policy().context())
                .is_err()
        );
    }

    /// Missing `protocol.params` is no longer part of the builder; a zero
    /// action list still builds cleanly and signs.
    #[test]
    fn empty_action_list_builds_and_signs() {
        let from = main_account(13);
        let spec = TxSpec::new(
            2,
            Address::from(*from.address()),
            Amount::mei(1),
            1,
            0,
            Vec::new(),
        );
        let tx =
            build_and_sign(&spec, &[&from], hacash_params::address_policy().context()).unwrap();
        tx.verify_signature(&hacash_params::address_policy())
            .unwrap();
        assert!(tx.actions().is_empty());
    }

    /// HAC transfer builder: one TransferHacTo action, real signature.
    /// `to` is the main address so the action's `req_sign` set is exactly the
    /// single signer the helper holds.
    #[test]
    fn hac_transfer_shape_and_signature() {
        let from = main_account(19);
        let to = Address::from(*from.address());
        let tx = build_hac_transfer(
            &from,
            to,
            Amount::mei(7),
            Amount::mei(1),
            42,
            hacash_params::address_policy().context(),
        )
        .unwrap();
        assert_eq!(tx.ty(), 2);
        assert_eq!(tx.main(), to);
        assert_eq!(tx.timestamp().value(), 42);
        assert_eq!(tx.actions().len(), 1);
        assert_eq!(tx.signs().len(), 1);
        tx.verify_signature(&hacash_params::address_policy())
            .unwrap();
        let req = tx.req_sign(&hacash_params::address_policy()).unwrap();
        assert_eq!(req, vec![to]);
    }
}
