// Reading a receipt somebody else wrote. A receipt arrives from whoever is being
// checked, so malformed, hostile and merely odd input is the normal case, and the
// only acceptable answer is a value or an error, never a panic.
//
// Parsing alone would be a thin test, since it is serde_json underneath. So every
// accessor is called on what comes back, and then the body, the canonical form and
// the digest, which is the path a verification takes before any signature is looked
// at. Those are the places where a missing field or a surprising type would panic if
// anything in them assumed a shape.
#![no_main]

use libfuzzer_sys::fuzz_target;
use receipt_core::Receipt;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };

    let Ok(receipt) = Receipt::from_json(text) else {
        return;
    };

    let _ = receipt.schema();
    let _ = receipt.id();
    let _ = receipt.sequence();
    let _ = receipt.prev_hash();
    let _ = receipt.signature();
    let _ = receipt.anchor();

    let _ = receipt.body();
    let canonical = receipt.canonical();
    let digest = receipt.digest();
    let prefixed = receipt.digest_prefixed();

    // The printed digest is what a person compares by eye and a script greps for, so
    // its shape is part of the format rather than a detail of the printing.
    assert!(
        prefixed.starts_with("sha256:") && prefixed.len() == "sha256:".len() + 64,
        "a digest prints as sha256: and 64 hex characters"
    );
    assert_eq!(digest.len(), 32);
    let _ = canonical.len();
});
