//! Regenerates everything under `vectors/`.
//!
//! Deterministic by design: the keys are fixed constants and ECDSA signing here follows
//! RFC 6979, so a third party who runs this gets the same bytes and can diff them
//! against the published files. The keys below are test keys, published on purpose.

use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use base64::Engine as _;
use hmac::{Hmac, Mac};
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use receipt_core::digest::hex;
use receipt_core::{anchor, digest, jcs, keys, Receipt};
use serde_json::{json, Value};
use sha2::Sha256;
use std::fs;
use std::path::Path;

// Fixed scalars. A test key is only useful if everyone has the same one.
const TENANT_KEY: [u8; 32] = [
    0x1f, 0x2e, 0x3d, 0x4c, 0x5b, 0x6a, 0x79, 0x88, 0x97, 0xa6, 0xb5, 0xc4, 0xd3, 0xe2, 0xf1, 0x10,
    0x0f, 0x1e, 0x2d, 0x3c, 0x4b, 0x5a, 0x69, 0x78, 0x87, 0x96, 0xa5, 0xb4, 0xc3, 0xd2, 0xe1, 0xf0,
];
const LOG_KEY: [u8; 32] = [
    0x21, 0x43, 0x65, 0x87, 0xa9, 0xcb, 0xed, 0x0f, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0,
    0x0f, 0xed, 0xcb, 0xa9, 0x87, 0x65, 0x43, 0x21, 0xf0, 0xde, 0xbc, 0x9a, 0x78, 0x56, 0x34, 0x11,
];

/// Published on purpose, and said so where somebody will see it.
const KEYS_README: &str = "\
# Test keys, published on purpose

These two private keys are constants in `crates/vectors-gen/src/main.rs` and exist so
that anybody can verify the vectors in this repository without being given anything.

They are test keys. They sign the sample receipts and the sample checkpoint here, they
sign nothing else, and they have never been used for a tenant, a release, a service or
any other purpose. A real tenant key is generated per tenant and never leaves the
tenant's own key store.

If you are scanning this repository for leaked secrets: these are the two files you
found, and they are meant to be here.
";

const TENANT: &str = "ten_8f2c1a";
const KEY_ID: &str = "ten_8f2c1a/2026-12";
const LOG_KEY_ID: &str = "provaneo-test-log/2026";
const FIRST_SEQUENCE: i64 = 418_820;

fn main() {
    let out = Path::new("vectors");
    for dir in [
        "keys",
        "receipt",
        // Receipts the published schema REJECTS, kept apart so that the schema check can
        // validate everything under `receipt/` and assert that everything under this
        // directory fails. A vector that both readers must refuse does not belong in the
        // set a reader is shown as well formed.
        "receipt/invalid",
        "chain",
        "anchor",
        "canonical",
    ] {
        fs::create_dir_all(out.join(dir)).expect("create vectors directory");
    }

    let tenant_key = SigningKey::from_slice(&TENANT_KEY).expect("tenant key");
    let log_key = SigningKey::from_slice(&LOG_KEY).expect("log key");

    write(out.join("keys/README.md"), KEYS_README);
    write(
        out.join("keys/tenant-test-key.private"),
        &format!("{}\n", B64.encode(TENANT_KEY)),
    );
    write(
        out.join("keys/log-test-key.private"),
        &format!("{}\n", B64.encode(LOG_KEY)),
    );

    let trust_root = json!({
        "schema": "trust-root/v1",
        "issued_at": "2026-12-23T00:00:00Z",
        "keys": [{
            "key_id": KEY_ID,
            "tenant_id": TENANT,
            "alg": keys::ALG,
            "not_before": "2026-12-01T00:00:00Z",
            "not_after": "2027-03-01T00:00:00Z",
            "public_key": jwk(&tenant_key),
        }],
        "logs": [{
            "log": "provaneo-test-log",
            "origin": "vectors/anchor/checkpoint.json",
            "alg": keys::ALG,
            "public_key": jwk(&log_key),
        }],
    });
    write_json(out.join("trust-root.json"), &trust_root);

    // Five receipts of one tenant chain. The third is the worked example, which is the
    // one the specification and the site both quote.
    let mut bodies = [
        body(
            0,
            "support-triage",
            "zendesk.tickets.read",
            "allow",
            "succeeded",
            "support",
        ),
        body(
            1,
            "support-triage",
            "crm.contacts.read",
            "allow",
            "succeeded",
            "support",
        ),
        worked_example(),
        body(
            3,
            "refund-bot",
            "payments.refunds.create",
            "allow_with_obligations",
            "succeeded",
            "payments",
        ),
        body(
            4,
            "ops-agent",
            "identity.sessions.list",
            "allow",
            "succeeded",
            "identity",
        ),
    ];

    // Chain them. prev_hash is the digest of the previous canonical form, and the first
    // receipt in a chain points at the genesis digest.
    let mut prev = digest::GENESIS.to_string();
    let mut digests: Vec<[u8; 32]> = Vec::new();
    for b in bodies.iter_mut() {
        b["prev_hash"] = json!(prev);
        let d = digest::sha256(&jcs::canonicalize(b));
        prev = digest::prefixed(&d);
        digests.push(d);
    }

    // One checkpoint over the batch.
    let root = anchor::root(&digests).expect("non-empty batch");
    let checkpoint_body = json!({
        "schema": "checkpoint/v1",
        "checkpoint_id": "ckpt_00091422",
        "log": "provaneo-test-log",
        "root": digest::prefixed(&root),
        "tree_size": digests.len(),
        "sequence_from": FIRST_SEQUENCE,
        "sequence_to": FIRST_SEQUENCE + digests.len() as i64 - 1,
        "timestamp": "2026-12-20T16:42:51.004Z",
    });
    let ckpt_sig: Signature = log_key.sign(&jcs::canonicalize(&checkpoint_body));
    let mut checkpoint = checkpoint_body.clone();
    checkpoint["signature"] = json!({
        "alg": keys::ALG,
        "key_id": LOG_KEY_ID,
        "value": B64.encode(ckpt_sig.to_bytes()),
    });
    write_json(out.join("anchor/checkpoint.json"), &checkpoint);

    // The same checkpoint carrying a member no published reader models. A reader must
    // canonicalise the document it was handed rather than its own rebuilding of the fields
    // it knows, or the anchoring format can never gain a member: every existing checker
    // would report a correctly signed checkpoint as one whose signature does not check out.
    // Signed over the document including the extra member, which is what a witness would do.
    let mut wider_body = checkpoint_body.clone();
    wider_body["witness_region"] = json!("ap-south-1");
    let wider_sig: Signature = log_key.sign(&jcs::canonicalize(&wider_body));
    let mut wider = wider_body;
    wider["signature"] = json!({
        "alg": keys::ALG,
        "key_id": LOG_KEY_ID,
        "value": B64.encode(wider_sig.to_bytes()),
    });
    write_json(
        out.join("anchor/checkpoint-with-an-extra-member.json"),
        &wider,
    );

    // Sign each receipt and attach its anchor. Signing and anchoring both happen after
    // the digest, which is why neither is inside the canonical form.
    let mut signed: Vec<Value> = Vec::new();
    for (i, b) in bodies.iter().enumerate() {
        let sig: Signature = tenant_key.sign(&jcs::canonicalize(b));
        let proof = anchor::proof_for(&digests, i).expect("proof for a leaf in the batch");
        let mut r = b.clone();
        r["signature"] = json!({
            "alg": keys::ALG,
            "key_id": KEY_ID,
            "value": B64.encode(sig.to_bytes()),
            "canonicalization": keys::CANONICALIZATION,
        });
        // No `entry_type`. Section 7 gives it only where the checkpoint has been
        // mirrored to a public transparency log, and this one is countersigned by a
        // witness and mirrored nowhere, so a value here would name a publication that
        // has not taken place.
        r["anchor"] = json!({
            "checkpoint_id": "ckpt_00091422",
            "log": "provaneo-test-log",
            "index": 8_841_203,
            "inclusion_proof": serde_json::to_value(&proof).expect("proof serialises"),
            "logged_at": "2026-12-20T16:42:51.004Z",
        });
        signed.push(r);
    }

    write_json(out.join("receipt/example-signed.json"), &signed[2]);
    write_json(out.join("chain/segment.json"), &json!(signed));

    // A signature that does not check out: one byte of the value changed.
    let mut bad = signed[2].clone();
    let v = bad["signature"]["value"]
        .as_str()
        .expect("value")
        .to_string();
    let mut raw = B64.decode(&v).expect("base64");
    raw[10] ^= 0x01;
    bad["signature"]["value"] = json!(B64.encode(raw));
    write_json(out.join("receipt/example-bad-signature.json"), &bad);

    // A receipt that names one tenant and carries a sound signature made by another
    // tenant's key. Nothing here is forged: the bytes are signed, the key is in the
    // published trust root, and the cryptography checks out. The fault is that the key
    // belongs to somebody else, which nothing compared until the verifier learned to.
    // It carries no anchor, because the point of the vector is the signature alone.
    let mut other_tenant = bodies[2].clone();
    other_tenant["tenant_id"] = json!("ten_4b91e7");
    let sig: Signature = tenant_key.sign(&jcs::canonicalize(&other_tenant));
    other_tenant["signature"] = json!({
        "alg": keys::ALG,
        "key_id": KEY_ID,
        "value": B64.encode(sig.to_bytes()),
        "canonicalization": keys::CANONICALIZATION,
    });
    write_json(out.join("receipt/example-wrong-tenant.json"), &other_tenant);

    // A receipt that claims a place in a chain and carries, in place of the link that
    // would hold it there, the abbreviated digest section 4 tells a verifier to reject.
    // Signed soundly, so the signature is not the finding: the finding is that
    // `prev_hash` is not a digest at all. Withholding the link by writing something that
    // cannot be one is not weaker than omitting the member, so it does not report better
    // than omitting it would. It carries no anchor, because the chain check is the point.
    let mut malformed = bodies[2].clone();
    malformed["prev_hash"] = json!("sha256:9c1f...a37b");
    let sig: Signature = tenant_key.sign(&jcs::canonicalize(&malformed));
    malformed["signature"] = json!({
        "alg": keys::ALG,
        "key_id": KEY_ID,
        "value": B64.encode(sig.to_bytes()),
        "canonicalization": keys::CANONICALIZATION,
    });
    write_json(
        out.join("receipt/invalid/example-malformed-prev-hash.json"),
        &malformed,
    );

    // A chain with a receipt removed: the sequence jumps and the link breaks.
    let gapped: Vec<Value> = signed
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != 1)
        .map(|(_, v)| v.clone())
        .collect();
    write_json(out.join("chain/segment-gap.json"), &json!(gapped));

    // A chain whose second receipt was edited after it was issued.
    let mut tampered = signed.clone();
    tampered[1]["outcome"]["latency_ms"] = json!(9999);
    write_json(out.join("chain/segment-tampered.json"), &json!(tampered));

    canonical_vectors(out);

    println!(
        "wrote {} receipts and the canonicalisation vectors",
        signed.len()
    );
    for (i, r) in signed.iter().enumerate() {
        let rec = Receipt { value: r.clone() };
        println!(
            "  sequence {} {}",
            FIRST_SEQUENCE + i as i64,
            rec.digest_prefixed()
        );
    }
}

fn jwk(key: &SigningKey) -> Value {
    let point = key.verifying_key().as_affine().to_encoded_point(false);
    json!({
        "kty": "EC",
        "crv": "P-256",
        "x": B64URL.encode(point.x().expect("x")),
        "y": B64URL.encode(point.y().expect("y")),
    })
}

/// The digest of one of the sample inputs under `vectors/inputs/`, read from the file
/// rather than written out here, so a value in a receipt cannot drift away from the file
/// it claims to be the digest of.
fn input_digest(name: &str) -> String {
    let path = format!("vectors/inputs/{name}");
    let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    digest::prefixed(&digest::sha256(&bytes))
}

/// The demo key for the sample email hash. Published, like the signing keys, because the
/// samples are meant to be reproducible. A tenant's own key is never published, which is
/// what stops a short address from being guessed back out of the hash.
const EMAIL_KEY: &[u8] = b"provaneo-demo-email-key/ten_8f2c1a";
const EMAIL_ADDRESS: &[u8] = b"dana.okonkwo@acme.example";

/// Keyed, not a plain digest. An address is short enough to guess, so a plain digest of
/// one can be reversed by trying candidates; an HMAC under a key the tenant holds cannot.
fn email_hash() -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(EMAIL_KEY).expect("any key length is valid");
    mac.update(EMAIL_ADDRESS);
    format!("sha256:{}", hex(&mac.finalize().into_bytes()))
}

/// The worked example, field for field as the specification and the public site carry it,
/// with every placeholder replaced by a value that actually verifies.
fn worked_example() -> Value {
    json!({
        "schema": "receipt/v1",
        "receipt_id": "01JQ8F3K2M4P6R8T0V2X4Z6B8D",
        "issued_at": "2026-12-20T16:42:09.118Z",
        "tenant_id": TENANT,
        "sequence": FIRST_SEQUENCE + 2,
        "prev_hash": digest::GENESIS,
        "principal": {
            "type": "human",
            "subject": "00u1a9ztv2QkLmN0h7",
            "idp": "https://acme.okta.com",
            "email_hash": email_hash(),
            "delegation_id": "del_77a3f1",
            "delegated_at": "2026-11-04T09:12:44.000Z"
        },
        "agent": {
            "id": "spiffe://acme.example/ns/prod/agent/refund-bot",
            "name": "refund-bot",
            "version": "2.4.1",
            "build_digest": input_digest("build-manifest.txt"),
            "runtime": "python/3.12 langgraph/0.6.2"
        },
        "invocation": {
            "chain": [
                { "hop": 0, "actor": "spiffe://acme.example/ns/prod/agent/support-triage", "receipt_id": "01JQ8F3J9X1A2B3C4D5E6F7G8H" },
                { "hop": 1, "actor": "spiffe://acme.example/ns/prod/agent/refund-bot" }
            ],
            "trigger": "ticket:zendesk/884213",
            "session_id": "sess_6d1b9e",
            "trace_id": "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"
        },
        "action": {
            "protocol": "mcp/2026-07-28",
            "transport": "streamable-http",
            "tool": "payments.refunds.create",
            "tool_digest": input_digest("tool.json"),
            "params_hash": input_digest("params.json"),
            "params_schema_hash": input_digest("params-schema.json"),
            "selectors": { "amount_bucket": "100-500", "currency": "USD" },
            "resource": { "estate": "payments", "region": "us-east" }
        },
        "policy": {
            "bundle_id": "pb_2026_12_18_a",
            "bundle_digest": input_digest("policy-bundle.cedar"),
            "decision": "deny",
            "matched": ["refund-limit-per-principal"],
            "engine": "cedar/4.11.0",
            "evaluated_in_us": 412,
            "mode": "observed",
            "fail_mode": "open"
        },
        "outcome": { "status": "succeeded", "code": "201", "latency_ms": 812, "error_class": null },
        "estate": "payments"
    })
}

fn body(i: i64, agent: &str, tool: &str, decision: &str, status: &str, estate: &str) -> Value {
    let second = 4 + i * 2;
    json!({
        "schema": "receipt/v1",
        "receipt_id": format!("01JQ8F3K2M4P6R8T0V2X4Z6B{:02X}", 0x60 + i),
        "issued_at": format!("2026-12-20T16:42:{second:02}.000Z"),
        "tenant_id": TENANT,
        "sequence": FIRST_SEQUENCE + i,
        "prev_hash": digest::GENESIS,
        "principal": {
            "type": "human",
            "subject": "00u1a9ztv2QkLmN0h7",
            "idp": "https://acme.okta.com",
            "email_hash": email_hash(),
            "delegation_id": "del_77a3f1",
            "delegated_at": "2026-11-04T09:12:44.000Z"
        },
        "agent": {
            "id": format!("spiffe://acme.example/ns/prod/agent/{agent}"),
            "name": agent,
            "version": "2.4.1",
            "build_digest": input_digest("build-manifest.txt"),
            "runtime": "python/3.12 langgraph/0.6.2"
        },
        "invocation": {
            "chain": [{ "hop": 0, "actor": format!("spiffe://acme.example/ns/prod/agent/{agent}") }],
            "trigger": "ticket:zendesk/884213",
            "session_id": "sess_6d1b9e",
            "trace_id": "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01"
        },
        "action": {
            "protocol": "mcp/2026-07-28",
            "transport": "streamable-http",
            "tool": tool,
            "tool_digest": input_digest("tool.json"),
            "params_hash": input_digest("params.json"),
            "params_schema_hash": input_digest("params-schema.json"),
            "selectors": { "currency": "USD" },
            "resource": { "estate": estate, "region": "us-east" }
        },
        "policy": {
            "bundle_id": "pb_2026_12_18_a",
            "bundle_digest": input_digest("policy-bundle.cedar"),
            "decision": decision,
            "matched": [],
            "engine": "cedar/4.11.0",
            "evaluated_in_us": 180 + i,
            "mode": "observed",
            "fail_mode": "open"
        },
        "outcome": { "status": status, "code": "200", "latency_ms": 100 + i, "error_class": null },
        "estate": estate
    })
}

/// Canonicalisation cases that an implementer gets wrong if they sort UTF-8 bytes,
/// trust a language's own JSON writer, or format numbers with a printf.
fn canonical_vectors(out: &Path) {
    let cases: Vec<(&str, &str, Value)> = vec![
        ("empty-object", "An object with no members.", json!({})),
        ("null-kept", "A null member is kept, not dropped.", json!({"a": null, "b": 1})),
        (
            "key-order-ascii",
            "Members are sorted, so input order does not matter.",
            json!({"b": 1, "a": 2, "A": 3, "_": 4}),
        ),
        (
            "key-order-utf16",
            "Sorted by UTF-16 code unit. A character above the basic plane sorts BELOW U+FFFD, \
             which is the case that fails when an implementation sorts UTF-8 bytes instead.",
            serde_json::from_str(r#"{"\uFFFD":"replacement","\uD83D\uDE00":"emoji","a":"plain"}"#)
                .expect("literal"),
        ),
        (
            "string-escapes",
            "Shortest legal escape: the five shortcuts, \\u00xx in lower case for the rest, \
             and no escaping of characters that need none.",
            serde_json::from_str(
                r#"{"s":"quote \" backslash \\ tab \t newline \n bell \u0007 tilde ~ e\u0301 \u00e9"}"#,
            )
            .expect("literal"),
        ),
        (
            "numbers-integer",
            "Integers print as integers. A receipt carries nothing else.",
            json!({"zero": 0, "one": 1, "neg": -1, "big": 9007199254740991i64, "seq": 418822}),
        ),
        (
            "numbers-fraction",
            "ECMAScript number formatting, which is what RFC 8785 points at. Note 1e21 and \
             1e-7, where the form changes to exponential.",
            serde_json::from_str(
                r#"{"a":1.5,"b":0.1,"c":1e21,"d":1e-7,"e":-0,"f":1e20,"g":1.0}"#,
            )
            .expect("literal"),
        ),
        (
            "unicode-composed",
            "The same text as NFC: e-acute as one code point, U+00E9.",
            serde_json::from_str(r#"{"note":"caf\u00e9"}"#).expect("literal"),
        ),
        (
            "unicode-decomposed",
            "The same text as NFD: e followed by U+0301. No normalisation is performed, so \
             this is a DIFFERENT record from the composed one: different canonical bytes and \
             a different digest, and a signature over one does not cover the other. Two \
             strings that a person cannot tell apart on screen are two records here, which is \
             the point of normalisation being nobody's business but the recorder's.",
            serde_json::from_str(r#"{"note":"cafe\u0301"}"#).expect("literal"),
        ),
        (
            "nesting",
            "Arrays keep their order. Only object members are sorted.",
            json!({"xs": [3, 1, 2, {"b": 1, "a": 2}], "empty": []}),
        ),
    ];

    let vectors: Vec<Value> = cases
        .into_iter()
        .map(|(name, note, input)| {
            let bytes = jcs::canonicalize(&input);
            json!({
                "name": name,
                "note": note,
                "input": input,
                "canonical": String::from_utf8(bytes.clone()).expect("canonical form is UTF-8"),
                "digest": digest::prefixed(&digest::sha256(&bytes)),
            })
        })
        .collect();
    write_json(out.join("canonical/vectors.json"), &json!(vectors));
}

fn write(path: std::path::PathBuf, text: &str) {
    fs::write(&path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

fn write_json(path: std::path::PathBuf, value: &Value) {
    let text = serde_json::to_string_pretty(value).expect("serialises") + "\n";
    write(path, &text);
}
