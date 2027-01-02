//! The conformance suite. It runs against the published vectors, which is the same way
//! a third party runs it against an implementation of their own.

use receipt_core::{anchor, digest, jcs, keys, verify, Receipt};
use serde_json::Value;
use std::fs;

fn vectors(path: &str) -> String {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/");
    fs::read_to_string(format!("{root}{path}")).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn trust_root() -> keys::TrustRoot {
    keys::TrustRoot::from_json(&vectors("trust-root.json")).expect("trust root")
}

fn segment() -> Vec<Receipt> {
    let items: Vec<Value> = serde_json::from_str(&vectors("chain/segment.json")).expect("segment");
    items.into_iter().map(|v| Receipt { value: v }).collect()
}

#[test]
fn canonicalisation_matches_the_published_vectors() {
    let cases: Vec<Value> =
        serde_json::from_str(&vectors("canonical/vectors.json")).expect("cases");
    assert!(cases.len() >= 8, "the suite should not shrink by accident");
    for case in cases {
        let name = case["name"].as_str().expect("name");
        let produced = jcs::canonicalize(&case["input"]);
        assert_eq!(
            String::from_utf8(produced.clone()).expect("utf-8"),
            case["canonical"].as_str().expect("canonical"),
            "canonical form differs for {name}"
        );
        assert_eq!(
            digest::prefixed(&digest::sha256(&produced)),
            case["digest"].as_str().expect("digest"),
            "digest differs for {name}"
        );
    }
}

#[test]
fn canonical_form_is_idempotent() {
    for case in
        serde_json::from_str::<Vec<Value>>(&vectors("canonical/vectors.json")).expect("cases")
    {
        let once = jcs::canonicalize(&case["input"]);
        let parsed: Value = serde_json::from_slice(&once).expect("canonical form parses");
        assert_eq!(once, jcs::canonicalize(&parsed), "{}", case["name"]);
    }
}

#[test]
fn utf16_ordering_differs_from_utf8_ordering() {
    // U+1F600 is two UTF-16 code units beginning 0xD83D, so it sorts before U+FFFD.
    // Sorted as UTF-8 bytes it would sort after. This is the case the suite exists for.
    let v: Value = serde_json::from_str(r#"{"\uFFFD":1,"\uD83D\uDE00":2}"#).expect("literal");
    let canonical = String::from_utf8(jcs::canonicalize(&v)).expect("utf-8");
    assert!(
        canonical.find('\u{1F600}') < canonical.find('\u{FFFD}'),
        "members must sort by UTF-16 code unit: {canonical}"
    );
}

#[test]
fn the_worked_example_verifies_completely() {
    let r = Receipt::from_json(&vectors("receipt/example-signed.json")).expect("receipt");
    let checkpoint: anchor::Checkpoint =
        serde_json::from_str(&vectors("anchor/checkpoint.json")).expect("checkpoint");
    let trust = trust_root();
    let seg = segment();
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust),
        segment: Some(&seg),
        checkpoint: Some(&checkpoint),
    });
    assert!(report.passed(), "{report:#?}");
    let verdicts: Vec<&str> = report.checks.iter().map(|c| c.verdict.as_str()).collect();
    assert_eq!(verdicts, vec!["ok", "valid", "contiguous", "proved"]);
}

#[test]
fn a_changed_signature_is_invalid() {
    let r = Receipt::from_json(&vectors("receipt/example-bad-signature.json")).expect("receipt");
    let trust = trust_root();
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust),
        segment: None,
        checkpoint: None,
    });
    assert!(!report.passed());
    assert_eq!(report.checks[1].verdict, "invalid");
}

#[test]
fn an_edited_receipt_breaks_the_chain() {
    let items: Vec<Value> =
        serde_json::from_str(&vectors("chain/segment-tampered.json")).expect("segment");
    let seg: Vec<Receipt> = items.into_iter().map(|v| Receipt { value: v }).collect();
    let r = Receipt::from_json(&vectors("receipt/example-signed.json")).expect("receipt");
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: None,
        segment: Some(&seg),
        checkpoint: None,
    });
    assert_eq!(report.checks[2].verdict, "broken");
    assert!(
        report.checks[2].notes[0].contains("418,822"),
        "{:?}",
        report.checks[2].notes
    );
}

#[test]
fn an_edited_copy_does_not_pass_as_present_in_the_segment() {
    // The identifier survives an edit, so a reader that matches by identifier would call
    // this receipt present. Only the digest settles it.
    let r = Receipt::from_json(&vectors("receipt/example-edited.json")).expect("receipt");
    let trust = trust_root();
    let seg = segment();
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust),
        segment: Some(&seg),
        checkpoint: None,
    });
    assert!(!report.passed());
    assert_eq!(report.checks[1].verdict, "invalid");
    assert_eq!(report.checks[2].verdict, "differs");
    assert_eq!(report.checks[3].verdict, "not proved");
}

#[test]
fn a_missing_receipt_shows_as_a_gap() {
    let items: Vec<Value> =
        serde_json::from_str(&vectors("chain/segment-gap.json")).expect("segment");
    let seg: Vec<Receipt> = items.into_iter().map(|v| Receipt { value: v }).collect();
    let r = Receipt::from_json(&vectors("receipt/example-signed.json")).expect("receipt");
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: None,
        segment: Some(&seg),
        checkpoint: None,
    });
    assert_eq!(report.checks[2].verdict, "broken");
    assert!(
        report.checks[2].notes[0].contains("1 receipt is missing"),
        "{:?}",
        report.checks[2].notes
    );
}

#[test]
fn inclusion_is_not_proved_without_the_checkpoint() {
    let r = Receipt::from_json(&vectors("receipt/example-signed.json")).expect("receipt");
    let trust = trust_root();
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust),
        segment: None,
        checkpoint: None,
    });
    assert_eq!(report.checks[3].state, verify::State::NotChecked);
    assert_eq!(report.checks[3].verdict, "root recomputed");
}

#[test]
fn every_receipt_in_the_batch_proves_inclusion_in_the_same_root() {
    let seg = segment();
    let checkpoint: anchor::Checkpoint =
        serde_json::from_str(&vectors("anchor/checkpoint.json")).expect("checkpoint");
    for r in &seg {
        let proof: anchor::InclusionProof =
            serde_json::from_value(r.anchor().expect("anchor")["inclusion_proof"].clone())
                .expect("proof");
        assert_eq!(
            anchor::root_from_proof(&r.digest(), &proof).expect("root"),
            checkpoint.root,
            "receipt {} does not reach the checkpoint root",
            r.id()
        );
    }
}

#[test]
fn the_chain_starts_at_the_genesis_digest() {
    let seg = segment();
    assert_eq!(seg[0].prev_hash(), Some(digest::GENESIS));
    for pair in seg.windows(2) {
        assert_eq!(
            pair[1].prev_hash(),
            Some(pair[0].digest_prefixed().as_str())
        );
    }
}

#[test]
fn unknown_members_stay_inside_the_canonical_form() {
    // An extension a reader does not understand is still signed. Dropping it would let
    // anyone add a field after the fact without breaking verification.
    let mut r = Receipt::from_json(&vectors("receipt/example-signed.json")).expect("receipt");
    let before = r.digest_prefixed();
    r.value["x-something-new"] = Value::String("from a later version".into());
    assert_ne!(r.digest_prefixed(), before);
}

#[test]
fn the_detached_members_are_outside_the_canonical_form() {
    let r = Receipt::from_json(&vectors("receipt/example-signed.json")).expect("receipt");
    let canonical = String::from_utf8(r.canonical()).expect("utf-8");
    assert!(!canonical.contains("\"signature\""));
    assert!(!canonical.contains("\"anchor\""));
}

#[test]
fn abbreviated_digests_are_rejected() {
    // Documentation shortens a digest to sha256:9c1f...a37b. A verifier must not accept one.
    assert!(digest::parse("sha256:9c1f...a37b").is_err());
    assert!(digest::parse(digest::GENESIS).is_ok());
}

#[test]
fn no_parameter_content_and_no_network_path_exists() {
    // FR-R-08 and the offline claim, asserted rather than promised. Both crates are
    // searched for a transport dependency and for any member that would carry parameter
    // content rather than its hash.
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let manifests = [
        "crates/receipt-core/Cargo.toml",
        "crates/receipt-cli/Cargo.toml",
    ];
    for manifest in manifests {
        let text = fs::read_to_string(format!("{root}/{manifest}")).expect("manifest");
        for forbidden in ["reqwest", "hyper", "ureq", "curl", "tokio", "surf", "isahc"] {
            assert!(
                !text.contains(forbidden),
                "{manifest} depends on {forbidden}"
            );
        }
    }
    let example = vectors("receipt/example-signed.json");
    for forbidden in ["\"params\"", "\"parameters\"", "\"arguments\"", "\"body\""] {
        assert!(
            !example.contains(forbidden),
            "a receipt must carry {forbidden} as a hash only"
        );
    }
}

#[test]
fn a_key_outside_its_epoch_is_refused() {
    assert!(keys::within(
        "2026-12-20T16:42:09.118Z",
        "2026-12-01T00:00:00Z",
        "2027-03-01T00:00:00Z"
    )
    .expect("utc"));
    assert!(!keys::within(
        "2027-04-01T00:00:00Z",
        "2026-12-01T00:00:00Z",
        "2027-03-01T00:00:00Z"
    )
    .expect("utc"));
    assert!(keys::within(
        "2026-12-20T16:42:09+05:30",
        "2026-12-01T00:00:00Z",
        "2027-03-01T00:00:00Z"
    )
    .is_err());
}

#[test]
fn a_key_belonging_to_another_tenant_does_not_make_a_receipt_valid() {
    // The signature on this vector is sound: the bytes were signed by a key the trust
    // root publishes. What is wrong is whose key it is. A verifier that reports "valid"
    // here tells a reader that one tenant issued a record that another tenant signed,
    // which is the kind of wrong answer that damages the claim rather than the code.
    let r = Receipt::from_json(&vectors("receipt/example-wrong-tenant.json")).expect("receipt");
    let trust = trust_root();
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust),
        segment: None,
        checkpoint: None,
    });
    assert!(!report.passed());
    assert_eq!(report.checks[1].verdict, "wrong tenant");
    assert!(
        report.checks[1].notes[0].contains("ten_4b91e7")
            && report.checks[1].notes[0].contains("ten_8f2c1a"),
        "{:?}",
        report.checks[1].notes
    );
}

#[test]
fn composed_and_decomposed_text_are_different_records() {
    // The specification makes no-normalisation normative, and until now the vectors did
    // not carry the one case that proves an implementation honours it. These two strings
    // are the same word to a reader and to most text editors; they are different records
    // here, and an implementation that quietly normalises would make them one.
    let cases: Vec<Value> =
        serde_json::from_str(&vectors("canonical/vectors.json")).expect("cases");
    let case = |name: &str| {
        cases
            .iter()
            .find(|c| c["name"] == name)
            .unwrap_or_else(|| panic!("{name} is missing from the canonical vectors"))
            .clone()
    };
    let nfc = case("unicode-composed");
    let nfd = case("unicode-decomposed");

    assert_ne!(
        nfc["canonical"], nfd["canonical"],
        "composed and decomposed text must not share a canonical form"
    );
    assert_ne!(
        nfc["digest"], nfd["digest"],
        "composed and decomposed text must not share a digest"
    );

    // And both are stable: canonicalising each again gives exactly what was published.
    for c in [&nfc, &nfd] {
        let produced = jcs::canonicalize(&c["input"]);
        assert_eq!(
            String::from_utf8(produced.clone()).expect("UTF-8"),
            c["canonical"].as_str().expect("canonical"),
            "{}",
            c["name"]
        );
        assert_eq!(
            digest::prefixed(&digest::sha256(&produced)),
            c["digest"].as_str().expect("digest"),
            "{}",
            c["name"]
        );
    }
}

/// A proof that folds to the right root can still state a position it does not hold.
///
/// `root_from_proof` never reads `leaf_index` or `tree_size`: it folds the path it is
/// given. The reader prints both numbers, so a receipt could show a true root beside a
/// false place and still read as proved. The third case is the one that needs the whole
/// sequence of sides rather than its length: leaf 0 and leaf 2 of five sit at the same
/// depth, so only the order of the fold tells them apart.
#[test]
fn a_proof_that_names_a_place_it_cannot_hold_is_refused() {
    let trust = trust_root();
    let source: Value = serde_json::from_str(&vectors("receipt/example-signed.json")).unwrap();

    for claimed in [9, 4, 0] {
        let mut v = source.clone();
        v["anchor"]["inclusion_proof"]["leaf_index"] = serde_json::json!(claimed);
        let r = Receipt { value: v };
        let report = verify::verify(&verify::Inputs {
            receipt: &r,
            trust_root: Some(&trust),
            segment: None,
            checkpoint: None,
        });
        let inclusion = report
            .checks
            .iter()
            .find(|c| c.name == "inclusion")
            .expect("inclusion check");
        assert_eq!(
            inclusion.verdict, "not proved",
            "leaf_index {claimed}: {report:#?}"
        );
    }
}

/// The published vector for that fault, so both implementations answer the same file.
#[test]
fn the_wrong_position_vector_is_refused() {
    let r = Receipt::from_json(&vectors("receipt/example-wrong-position.json")).expect("receipt");
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust_root()),
        segment: None,
        checkpoint: None,
    });
    let inclusion = report
        .checks
        .iter()
        .find(|c| c.name == "inclusion")
        .expect("inclusion check");
    assert_eq!(inclusion.verdict, "not proved", "{report:#?}");
    assert!(!report.passed(), "{report:#?}");
}

/// A receipt with no signature satisfies the schema, and the schema cannot require one: the
/// signature is detached, so the document the schema validates is the document being signed.
/// What must not happen is the reader treating that document as though it had passed. Until
/// 0.1.14 the absent signature was reported as "not checked", which did not fail the run, so
/// a script calling the checker read exit 0 on a record nothing attributes to anyone.
#[test]
fn a_receipt_with_no_signature_does_not_pass() {
    let r = Receipt::from_json(&vectors("receipt/example-unsigned.json")).expect("receipt");
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust_root()),
        segment: None,
        checkpoint: None,
    });
    let signature = report
        .checks
        .iter()
        .find(|c| c.name == "signature")
        .expect("signature check");
    assert_eq!(signature.verdict, "absent", "{report:#?}");
    assert!(!report.passed(), "{report:#?}");
}

/// Half of a chain claim is worse than none: a position with no link to hold it there.
#[test]
fn a_position_with_no_link_to_hold_it_is_refused() {
    let signed = vectors("receipt/example-signed.json");
    for (drop, kept) in [("prev_hash", "sequence"), ("sequence", "prev_hash")] {
        let mut value: serde_json::Value = serde_json::from_str(&signed).expect("json");
        value.as_object_mut().expect("object").remove(drop);
        assert!(value.get(kept).is_some(), "{kept} should still be there");
        let r = Receipt::from_json(&value.to_string()).expect("receipt");
        let report = verify::verify(&verify::Inputs {
            receipt: &r,
            trust_root: Some(&trust_root()),
            segment: None,
            checkpoint: None,
        });
        let chain = report
            .checks
            .iter()
            .find(|c| c.name == "chain")
            .expect("chain check");
        assert_eq!(chain.verdict, "incomplete", "without {drop}: {report:#?}");
        assert!(!report.passed(), "without {drop}: {report:#?}");
    }
}

/// A link that cannot be a digest holds nothing, so it does not report better than no link
/// at all. Section 4 tells a verifier to reject the abbreviated form outright, and the
/// receipt here carries exactly that in `prev_hash`, soundly signed so the signature is not
/// the finding. Before this was checked, the reader reported `not checked` and exited 0:
/// withholding the link by writing gibberish passed where omitting the member failed.
#[test]
fn a_prev_hash_that_is_not_a_digest_is_refused() {
    let vector = vectors("receipt/invalid/example-malformed-prev-hash.json");
    let r = Receipt::from_json(&vector).expect("receipt");
    // No segment, which is the case that used to pass: nothing ever parsed the link.
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust_root()),
        segment: None,
        checkpoint: None,
    });
    let signature = report
        .checks
        .iter()
        .find(|c| c.name == "signature")
        .expect("signature check");
    assert_eq!(signature.verdict, "valid", "{report:#?}");
    let chain = report
        .checks
        .iter()
        .find(|c| c.name == "chain")
        .expect("chain check");
    assert_eq!(chain.verdict, "incomplete", "{report:#?}");
    assert!(!report.passed(), "{report:#?}");
}

/// A checkpoint carrying a member no published reader models, signed over the document it
/// really is. Until 0.1.15 the reader rebuilt the signed bytes from the eight fields it
/// knows and reported this correctly signed checkpoint as one whose signature does not
/// check out, which sends a reader to suspect the witness. A detached signature covers the
/// bytes somebody else wrote, so the only safe thing to canonicalise is the document as it
/// arrived, less what the rule says is detached. Without this, the anchoring format could
/// never gain a member.
#[test]
fn a_checkpoint_may_carry_a_member_this_version_does_not_model() {
    let r = Receipt::from_json(&vectors("receipt/example-signed.json")).expect("receipt");
    let wider: anchor::Checkpoint =
        serde_json::from_str(&vectors("anchor/checkpoint-with-an-extra-member.json"))
            .expect("checkpoint");
    assert!(
        wider.value.get("witness_region").is_some(),
        "the vector should carry the unmodelled member"
    );
    let report = verify::verify(&verify::Inputs {
        receipt: &r,
        trust_root: Some(&trust_root()),
        segment: None,
        checkpoint: Some(&wider),
    });
    let inclusion = report
        .checks
        .iter()
        .find(|c| c.name == "inclusion")
        .expect("inclusion check");
    assert_eq!(inclusion.verdict, "proved", "{report:#?}");
    assert!(report.passed(), "{report:#?}");
}
