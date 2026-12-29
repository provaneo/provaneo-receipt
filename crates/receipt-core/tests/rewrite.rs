//! The one failure these tests exist for: a history rewritten by whoever holds the
//! signing key.
//!
//! Each test builds a short chain, signs it with a key it holds, then does what an
//! operator with that key would do, and asserts on what a reader sees. The point of
//! testing it from this side is that the attack is not a bug in the code. Every step of
//! it uses the library exactly as intended, and it is only the anchor that refuses.

use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use receipt_core::{anchor, digest, jcs, keys, verify, Receipt};
use serde_json::{json, Value};

const TENANT_KEY: [u8; 32] = [
    0x4d, 0x2b, 0x1c, 0x9a, 0x7f, 0x30, 0x55, 0xe1, 0x08, 0xba, 0xc3, 0x61, 0x92, 0x4e, 0xd7, 0x15,
    0x86, 0x2a, 0xf0, 0x39, 0x5b, 0xcc, 0x14, 0x77, 0xa8, 0x61, 0x0d, 0xe3, 0x29, 0x94, 0x6b, 0x52,
];
const LOG_KEY: [u8; 32] = [
    0x11, 0x9e, 0x44, 0x02, 0xd3, 0x7a, 0x68, 0xbf, 0x5c, 0x21, 0x90, 0xe7, 0x46, 0x3b, 0xaa, 0x18,
    0x72, 0x05, 0xcd, 0x81, 0x6f, 0x34, 0x59, 0xe2, 0x0b, 0x97, 0x42, 0xd6, 0x1a, 0x88, 0x73, 0x2f,
];

fn key(bytes: &[u8; 32]) -> SigningKey {
    SigningKey::from_slice(bytes).expect("a fixed test key")
}

fn jwk(k: &SigningKey) -> keys::Jwk {
    let point = k.verifying_key().as_affine().to_encoded_point(false);
    let url = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine as _;
    keys::Jwk {
        kty: "EC".into(),
        crv: "P-256".into(),
        x: url.encode(point.x().expect("an x coordinate")),
        y: url.encode(point.y().expect("a y coordinate")),
    }
}

fn sign(k: &SigningKey, canonical: &[u8], key_id: &str) -> Value {
    use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
    let signature: Signature = k.sign(canonical);
    json!({
        "alg": keys::ALG,
        "canonicalization": keys::CANONICALIZATION,
        "key_id": key_id,
        "value": B64.encode(signature.to_bytes()),
    })
}

/// A receipt with the members the checks read, and no more. The shape is the real one;
/// the content is not, and does not need to be.
fn body(sequence: i64, prev_hash: &str, params_hash: &str) -> Value {
    json!({
        "schema": "receipt/v1",
        "receipt_id": format!("01TEST{sequence:020}"),
        "tenant_id": "ten_test",
        "sequence": sequence,
        "prev_hash": prev_hash,
        "issued_at": "2026-12-24T09:00:00.000Z",
        "action": {
            "protocol": "mcp/2026-07-28",
            "tool": "write_file",
            "params_hash": params_hash,
        },
        "principal": { "type": "human", "subject": "amy@example.com" },
    })
}

/// Builds a signed chain, each receipt linked to the one before it.
fn chain(params: &[&str]) -> Vec<Receipt> {
    let k = key(&TENANT_KEY);
    let mut prev = digest::GENESIS.to_string();
    let mut out = Vec::new();
    for (i, hash) in params.iter().enumerate() {
        let b = body(i as i64, &prev, hash);
        let canonical = jcs::canonicalize(&b);
        prev = digest::prefixed(&digest::sha256(&canonical));
        let mut receipt = b;
        receipt["signature"] = sign(&k, &canonical, "ten_test/2026-12");
        out.push(Receipt::from_json(&receipt.to_string()).expect("a receipt"));
    }
    out
}

fn trust_root() -> keys::TrustRoot {
    keys::TrustRoot {
        schema: "trust-root/v1".into(),
        issued_at: "2026-12-24T00:00:00Z".into(),
        keys: vec![keys::KeyEpoch {
            key_id: "ten_test/2026-12".into(),
            tenant_id: Some("ten_test".into()),
            alg: keys::ALG.into(),
            not_before: "2026-12-01T00:00:00Z".into(),
            not_after: "2027-12-01T00:00:00Z".into(),
            public_key: jwk(&key(&TENANT_KEY)),
        }],
        logs: vec![keys::LogEntry {
            log: "test-log".into(),
            origin: None,
            alg: keys::ALG.into(),
            public_key: jwk(&key(&LOG_KEY)),
        }],
    }
}

/// What a witness does: a root over the batch, stamped and signed with a key the tenant
/// does not hold.
fn witness(receipts: &[Receipt], checkpoint_id: &str, timestamp: &str) -> anchor::Checkpoint {
    let digests: Vec<[u8; 32]> = receipts.iter().map(Receipt::digest).collect();
    let root = digest::prefixed(&anchor::root(&digests).expect("a root"));
    // Built as a document and parsed back, the way a witness really works, so the bytes
    // that get signed are the bytes a reader will be handed.
    let mut document = serde_json::json!({
        "schema": "checkpoint/v1",
        "checkpoint_id": checkpoint_id,
        "log": "test-log",
        "root": root,
        "tree_size": receipts.len() as u64,
        "sequence_from": 0,
        "sequence_to": receipts.len() as i64 - 1,
        "timestamp": timestamp,
    });
    let signature = sign(
        &key(&LOG_KEY),
        &receipt_core::jcs::canonicalize(&document),
        "test-log/2026",
    );
    document["signature"] = signature;
    serde_json::from_value(document).expect("a checkpoint")
}

/// One member of a checkpoint changed, in the document, the way somebody tampering with one
/// would have to do it. The struct's fields are a reading of the document; editing one would
/// leave the signed bytes untouched and test nothing.
fn edited(c: &anchor::Checkpoint, member: &str, to: serde_json::Value) -> anchor::Checkpoint {
    let mut document = c.value.clone();
    document[member] = to;
    serde_json::from_value(document).expect("a checkpoint")
}

/// Attaches each receipt's anchor member, as the recorder does after a batch is witnessed.
fn anchored(receipts: &[Receipt], c: &anchor::Checkpoint) -> Vec<Receipt> {
    let digests: Vec<[u8; 32]> = receipts.iter().map(Receipt::digest).collect();
    receipts
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let proof = anchor::proof_for(&digests, i).expect("a proof");
            let mut value = r.body();
            value["signature"] = r.signature().cloned().expect("a signature");
            value["anchor"] = json!({
                "log": c.log,
                "checkpoint_id": c.checkpoint_id,
                "index": i,
                "logged_at": c.timestamp,
                "inclusion_proof": serde_json::to_value(&proof).expect("a proof serialises"),
            });
            Receipt::from_json(&value.to_string()).expect("a receipt")
        })
        .collect()
}

/// Re-signs a chain from `from` onward, recomputing every link, which is what an operator
/// holding the key has to do for a rewrite to hold together.
fn rewrite(receipts: &[Receipt], from: usize, params_hash: &str) -> Vec<Receipt> {
    let k = key(&TENANT_KEY);
    let mut out: Vec<Receipt> = receipts[..from].to_vec();
    let mut prev = receipts[from].prev_hash().expect("a prev_hash").to_string();
    for (offset, r) in receipts[from..].iter().enumerate() {
        let mut value = r.body();
        value["prev_hash"] = json!(prev);
        if offset == 0 {
            value["action"]["params_hash"] = json!(params_hash);
        }
        let mut without = value.clone();
        without.as_object_mut().expect("an object").remove("anchor");
        let canonical = jcs::canonicalize(&without);
        prev = digest::prefixed(&digest::sha256(&canonical));
        value["signature"] = sign(&k, &canonical, "ten_test/2026-12");
        // The anchor is left exactly where it was. Taking it off is a different attempt,
        // and it has a test of its own below.
        if let Some(a) = r.anchor() {
            value["anchor"] = a.clone();
        }
        out.push(Receipt::from_json(&value.to_string()).expect("a receipt"));
    }
    out
}

fn report(r: &Receipt, segment: &[Receipt], c: Option<&anchor::Checkpoint>) -> verify::Report {
    verify::verify(&verify::Inputs {
        receipt: r,
        trust_root: Some(&trust_root()),
        segment: Some(segment),
        checkpoint: c,
    })
}

fn verdict(report: &verify::Report, name: &str) -> String {
    report
        .checks
        .iter()
        .find(|c| c.name == name)
        .map(|c| c.verdict.clone())
        .unwrap_or_default()
}

const BEFORE: &str = "sha256:1111111111111111111111111111111111111111111111111111111111111111";
const AFTER: &str = "sha256:2222222222222222222222222222222222222222222222222222222222222222";

fn five() -> Vec<Receipt> {
    chain(&[BEFORE, BEFORE, BEFORE, BEFORE, BEFORE])
}

#[test]
fn an_anchored_history_passes_every_check() {
    let receipts = five();
    let c = witness(&receipts, "ckpt_00000000", "2026-12-24T09:05:00.000Z");
    let held = anchored(&receipts, &c);
    for r in &held {
        let report = report(r, &held, Some(&c));
        assert!(report.passed(), "{:?}", report.checks);
        assert_eq!(verdict(&report, "inclusion"), "proved");
    }
}

/// The whole reason anchoring exists. Every check that asks about the signing key is
/// satisfied, because the key holder answered all of them.
#[test]
fn a_rewritten_history_satisfies_every_check_except_inclusion() {
    let receipts = five();
    let c = witness(&receipts, "ckpt_00000000", "2026-12-24T09:05:00.000Z");
    let held = anchored(&receipts, &c);
    let forged = rewrite(&held, 2, AFTER);

    let report = report(&forged[2], &forged, Some(&c));
    assert_eq!(verdict(&report, "canonical"), "ok");
    assert_eq!(verdict(&report, "signature"), "valid");
    assert_eq!(verdict(&report, "chain"), "contiguous");
    assert_eq!(verdict(&report, "inclusion"), "not proved");
    assert!(!report.passed());
}

/// Without a checkpoint there is nothing to fail against, and the reader says so rather
/// than passing quietly. This is the statement the product rests on: an offline check of
/// an unanchored record is a question about the signing key and nothing more.
#[test]
fn without_an_anchor_a_rewrite_leaves_nothing_to_find() {
    let receipts = five();
    let forged = rewrite(&receipts, 2, AFTER);
    let report = report(&forged[2], &forged, None);
    assert!(report.passed());
    assert_eq!(verdict(&report, "inclusion"), "not yet anchored");
    assert!(report.checks.iter().any(|c| c
        .notes
        .iter()
        .any(|n| n.contains("whoever holds the signing key"))));
}

#[test]
fn taking_the_anchor_off_is_itself_the_finding() {
    let receipts = five();
    let c = witness(&receipts, "ckpt_00000000", "2026-12-24T09:05:00.000Z");
    let held = anchored(&receipts, &c);
    let mut forged = rewrite(&held, 2, AFTER);
    for r in &mut forged {
        let mut value = r.body();
        value["signature"] = r.signature().cloned().expect("a signature");
        *r = Receipt::from_json(&value.to_string()).expect("a receipt");
    }

    let report = report(&forged[2], &forged, Some(&c));
    assert_eq!(verdict(&report, "inclusion"), "anchor removed");
    assert!(!report.passed());
}

/// The companion to the test above, and the reason it exists. "anchor removed" accuses
/// somebody, so it must not be reachable from a file anyone could have written. Sequence
/// numbers run per tenant, so a checkpoint from another log covers the same numbers
/// without anybody having done anything wrong.
#[test]
fn an_unauthenticated_checkpoint_cannot_accuse_an_unanchored_receipt() {
    let receipts = five();
    let honest = witness(&receipts, "ckpt_00000000", "2026-12-24T09:05:00.000Z");

    // A checkpoint naming a log the trust root does not carry. The range is the same.
    // Edited as a document and parsed back, because the signature covers the document: a
    // forger changes the bytes, and changing our reading of them would prove nothing.
    let elsewhere = edited(&honest, "log", serde_json::json!("somebody-elses-log"));
    let other_log = report(&receipts[2], &receipts, Some(&elsewhere));
    assert_eq!(verdict(&other_log, "inclusion"), "not yet anchored");
    assert!(other_log.passed());
    assert!(other_log.checks.iter().any(|c| c
        .notes
        .iter()
        .any(|n| n.contains("could not be checked against a log in the trust root"))));

    // A checkpoint naming the right log, signed by nobody who holds that log's key.
    let forged = edited(
        &honest,
        "root",
        serde_json::json!(digest::prefixed(&[0x33; 32])),
    );
    let unsigned = report(&receipts[2], &receipts, Some(&forged));
    assert_eq!(verdict(&unsigned, "inclusion"), "not yet anchored");
    assert!(unsigned.passed());
}

#[test]
fn two_roots_over_one_range_cannot_both_be_a_history() {
    let receipts = five();
    let honest = witness(&receipts, "ckpt_00000000", "2026-12-24T09:05:00.000Z");
    let forged = rewrite(&anchored(&receipts, &honest), 2, AFTER);
    // The same identifier, deliberately: an operator reissuing a checkpoint has every
    // reason to reuse it, and the comparison must not depend on the identifier differing.
    let second = witness(&forged, "ckpt_00000000", "2026-12-24T11:00:00.000Z");

    let conflicts = anchor::conflicts(&[honest, second]);
    assert_eq!(conflicts.len(), 1);
    assert_eq!((conflicts[0].a, conflicts[0].b), (0, 1));
    assert!(conflicts[0].reason.contains("two different roots"));
}

#[test]
fn one_history_witnessed_in_two_batches_is_not_a_conflict() {
    let first = chain(&[BEFORE, BEFORE]);
    let mut a = witness(&first, "ckpt_00000000", "2026-12-24T09:05:00.000Z");
    a.sequence_from = 0;
    a.sequence_to = 1;
    let mut b = witness(&first, "ckpt_00000001", "2026-12-24T09:06:00.000Z");
    b.sequence_from = 2;
    b.sequence_to = 3;

    assert!(anchor::conflicts(&[a.clone(), b.clone()]).is_empty());
    assert!(anchor::gaps(&[a, b]).is_empty());
}

#[test]
fn a_stretch_no_checkpoint_covers_is_reported_rather_than_failed() {
    let receipts = chain(&[BEFORE, BEFORE]);
    let mut a = witness(&receipts, "ckpt_00000000", "2026-12-24T09:05:00.000Z");
    a.sequence_from = 0;
    a.sequence_to = 4;
    let mut b = witness(&receipts, "ckpt_00000001", "2026-12-24T09:06:00.000Z");
    b.sequence_from = 9;
    b.sequence_to = 12;

    let gaps = anchor::gaps(&[a.clone(), b.clone()]);
    assert_eq!(gaps.len(), 1);
    assert_eq!((gaps[0].from, gaps[0].to), (5, 8));
    assert!(anchor::conflicts(&[a, b]).is_empty());
}

/// Two checkpoints that disagree, neither of them signed by the log, say only that
/// somebody wrote two files. The comparison still reports the disagreement, and the
/// signature column is what tells a reader whether it means anything.
#[test]
fn the_signed_body_is_the_eight_members_and_nothing_else() {
    let receipts = five();
    let c = witness(&receipts, "ckpt_00000000", "2026-12-24T09:05:00.000Z");
    let bytes = anchor::signed_body(&c);
    let text = String::from_utf8(bytes.clone()).expect("canonical bytes are text");
    assert!(!text.contains("signature"));
    for member in [
        "schema",
        "checkpoint_id",
        "log",
        "root",
        "tree_size",
        "sequence_from",
        "sequence_to",
        "timestamp",
    ] {
        assert!(
            text.contains(member),
            "{member} is missing from the signed body"
        );
    }
    let root = trust_root();
    let entry = root.log("test-log").expect("a log key");
    keys::verify(&bytes, &c.signature.value, &entry.public_key).expect("the witness signature");
}
