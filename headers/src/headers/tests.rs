use super::*;

// Mainnet 89-byte intros and indexed hashes from the canonical replay snapshot.
// Keep both historical transitions testable without a local block database.
fn historical(height: u64) -> (BlockHeader, Hash) {
    let (intro, hash) = match height {
        46_078 => (
            "01000000b3fe005d062d6e000000008a71d1e04c5917e392904019eb71b765a1a289bb926672c21ffd33ded798dd1f91cb0ae7dc52497a3a992d5ed733c07e6471183843e53a90b5541d9d000000010b1e0b00e0bdcfe30000",
            "000000004fb15592ffdf53aaa35a1a26ace46d42b554a931744a75aade03eff1",
        ),
        46_079 => (
            "01000000b3ff005d062d81000000004fb15592ffdf53aaa35a1a26ace46d42b554a931744a75aade03eff1f329e557f89ac37bb130bc1fe247283ce50ad176e805a7583b84889ed1646c6c000000013d52e401e0bdcfe30000",
            "0000000012ce5ef1f28d32c9d59f3073b443707ae87b65c5d6aa4c3aaaa65a3f",
        ),
        46_080 => (
            "01000000b400005d062e500000000012ce5ef1f28d32c9d59f3073b443707ae87b65c5d6aa4c3aaaa65a3f9302026bee7986ebd2292f4b1b8db9630be688547279db628ba3d4f71409a99b000000010fd7c9dae0863d430000",
            "000000007654e3dfd77db82d29f300d10c835b4eb47fb67b281313d05c4c3c64",
        ),
        46_081 => (
            "01000000b401005d062ecb000000007654e3dfd77db82d29f300d10c835b4eb47fb67b281313d05c4c3c64c62e39004df54e5c5629e2343281cecb2e26265f95731f7118234479dbd0a8380000000150246e00e0863d430000",
            "000000006213ee2e744fe2ad78d00b118c7e93b2185c84755b08cfceb46e1d04",
        ),
        738_652 => (
            "0100000b455c0069e3b9f500000000000052dfd00bbb7f7bdbaf8226fc4e17306114af58ae0da3a1b9f6b1892a8d5434209e3965c9bc82525cae6d1367031336a2344dea1714a1ac9b1053000000028563b58ad19a296d0000",
            "00000000000108d54e2c35eb940a3b268c6d7ec1f99246ed18b9b936f7a27805",
        ),
        738_653 => (
            "0100000b455d0069e3be5500000000000108d54e2c35eb940a3b268c6d7ec1f99246ed18b9b936f7a27805d4953771475d6c23f60a98fbdcfecf270684c1d5f75afe01b11fe7ea202cd997000000016ceafbb0d1e7c2f70000",
            "000000000002f3d1a45e21b3fde52274eae3f2657e49c2f6bb93df4496ec58d5",
        ),
        738_654 => (
            "0100000b455e0069e42664000000000002f3d1a45e21b3fde52274eae3f2657e49c2f6bb93df4496ec58d59dd8872ac4082ce688d300636f41b7fa4640e31db48ca14210a15e02a463ea1f0000000100049f07e9cfffff0000",
            "000000459cc795775a4f4ca199003ee3ae39c05c0b9e33eb57503c37bb1f3ff3",
        ),
        738_655 => (
            "0100000b455f0069e42677000000459cc795775a4f4ca199003ee3ae39c05c0b9e33eb57503c37bb1f3ff34b93524e8b7822ce4a648ec4d673ad6060095501160de8078b7be234bdae07c100000001001ca66ae9cc4a970000",
            "000001d38c12c8bb7511f0cc1e7968a23189904d15e8d9005d1987d2f0648305",
        ),
        738_656 => (
            "0100000b45600069e427f7000001d38c12c8bb7511f0cc1e7968a23189904d15e8d9005d1987d2f0648305f998e8e07a23c6e7f714ca237e6a98718a300ed652358588673a08a03cfc6dfe0000000100211d78e9cd64ef0000",
            "000000d75ceb94305de4b7a4a6c923d1e4f773b34207a5e3fcfa4945e0fc3154",
        ),
        _ => panic!("missing test vector"),
    };
    let bytes = sys::fixed_from_hex::<89>(intro.as_bytes()).unwrap();
    let header = BlockHeader::decode_intro(&bytes).unwrap();
    assert_eq!(header.height, height);
    (
        header,
        Hash::from(sys::fixed_from_hex::<32>(hash.as_bytes()).unwrap()),
    )
}

#[test]
fn historical_headers_span_both_difficulty_transitions() {
    let anchor = historical(ASERT_UPGRADE_HEIGHT).0;
    for height in [46_079, 46_080, 46_081, 738_653, 738_654, 738_655, 738_656] {
        let (header, hash) = historical(height);
        let (parent, _) = historical(height - 1);
        let anchor = (height > ASERT_UPGRADE_HEIGHT).then_some(&anchor);
        assert_eq!(
            verify_header(&header, &parent, header.timestamp.value(), anchor).unwrap(),
            hash
        );
    }
    let compact = historical(46_079).0.difficulty;
    assert_ne!(
        claimed_target(46_079, compact),
        crate::difficulty_target(compact)
    );
    assert_eq!(
        claimed_target(46_080, compact),
        crate::difficulty_target(compact)
    );
}

#[test]
fn invalid_parent_time_and_anchor_are_rejected() {
    let parent = historical(738_654).0;
    let header = historical(738_655).0;
    let now = header.timestamp.value();
    assert!(verify_header(&header, &parent, now, None).is_err());
    assert!(verify_header(&header, &parent, now, Some(&header)).is_err());
    let mut wrong = parent;
    wrong.nonce ^= 1;
    assert!(verify_header(&header, &parent, now, Some(&wrong)).is_err());
    assert!(verify_header(&header, &wrong, now, Some(&parent)).is_err());
    assert!(verify_header(&header, &parent, now - 1, Some(&parent)).is_err());
    let mut invalid = header;
    invalid.timestamp = parent.timestamp;
    assert!(check_time(&invalid, &parent, now).is_err());
    invalid = header;
    invalid.nonce ^= 1;
    assert!(verify_header(&invalid, &parent, now, Some(&parent)).is_err());
    let later = historical(738_656).0;
    wrong.timestamp = (parent.timestamp.value() - 100).into();
    assert!(verify_header(&later, &header, later.timestamp.value(), Some(&wrong)).is_err());
}

#[test]
fn historical_failures_preserve_source_and_do_not_recompute_rejected_work() {
    let parent = historical(ASERT_UPGRADE_HEIGHT).0;
    let header = historical(ASERT_UPGRADE_HEIGHT + 1).0;
    let now = header.timestamp.value();
    let missing = verify_header(&header, &parent, now, None).unwrap_err();
    assert_eq!(missing.class(), Some(codes::LEDGER_RULE));
    assert_eq!((missing.origin, missing.code), (10, 0));
    assert!(!missing.is_fatal());
    let mut wrong = parent;
    wrong.nonce ^= 1;
    let link = verify_header(&header, &wrong, now, Some(&parent)).unwrap_err();
    assert!(link.is(codes::LEDGER_RULE));
    let future = verify_header(&header, &parent, now - 1, Some(&parent)).unwrap_err();
    assert!(future.is_fault());
    assert_eq!((future.origin, future.class()), (0, None));
    let target = DifficultyTarget::from_num(ASERT_START_TARGET_NUM);
    let err = check_target(&header, &target, || {
        panic!("difficulty mismatch must short-circuit")
    })
    .unwrap_err();
    assert!(err.is(codes::LEDGER_RULE));
}
