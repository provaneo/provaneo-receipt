//! What a verifier checks, and nothing beyond it.
//!
//! Four checks, each with its own state. A check that could not run says so rather
//! than passing quietly, because "not checked" and "passed" are different facts and a
//! reader of the output is entitled to tell them apart.

use crate::{anchor, digest, keys, receipt::Receipt};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ok,
    NotChecked,
    Failed,
}

#[derive(Debug, Clone)]
pub struct Check {
    pub name: &'static str,
    pub state: State,
    /// The word printed next to the check: valid, broken, proved, not anchored.
    pub verdict: String,
    pub notes: Vec<String>,
}

impl Check {
    fn new(name: &'static str, state: State, verdict: impl Into<String>) -> Self {
        Self {
            name,
            state,
            verdict: verdict.into(),
            notes: Vec::new(),
        }
    }
    fn note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    pub receipt_id: String,
    /// The digest of the canonical form: what the signature covers, what the next
    /// receipt carries as prev_hash, and what a reader compares against another tool.
    pub digest: String,
    pub checks: Vec<Check>,
}

impl Report {
    pub fn passed(&self) -> bool {
        self.checks.iter().all(|c| c.state != State::Failed)
    }
}

pub struct Inputs<'a> {
    pub receipt: &'a Receipt,
    pub trust_root: Option<&'a keys::TrustRoot>,
    /// The chain segment this receipt belongs to, in sequence order.
    pub segment: Option<&'a [Receipt]>,
    pub checkpoint: Option<&'a anchor::Checkpoint>,
}

pub fn verify(input: &Inputs) -> Report {
    let r = input.receipt;
    Report {
        receipt_id: r.id().to_string(),
        digest: r.digest_prefixed(),
        checks: vec![
            canonical(r),
            signature(r, input.trust_root),
            chain(r, input.segment),
            inclusion(r, input.checkpoint, input.trust_root),
        ],
    }
}

fn canonical(r: &Receipt) -> Check {
    let bytes = r.canonical();
    let size = bytes.len();
    if r.schema() != Some(crate::receipt::SCHEMA) {
        return Check::new("canonical", State::Failed, "wrong schema").note(format!(
            "schema is {}, not {}",
            r.schema().unwrap_or("absent"),
            crate::receipt::SCHEMA
        ));
    }
    let round_trip: Result<Value, _> = serde_json::from_slice(&bytes);
    match round_trip {
        Ok(v) if crate::jcs::canonicalize(&v) == bytes => Check::new("canonical", State::Ok, "ok")
            .note(format!(
                "{}, {} bytes",
                keys::CANONICALIZATION,
                group(size as i64)
            )),
        _ => Check::new("canonical", State::Failed, "unstable")
            .note("canonical bytes do not reproduce themselves"),
    }
}

fn signature(r: &Receipt, trust: Option<&keys::TrustRoot>) -> Check {
    let Some(sig) = r.signature() else {
        return Check::new("signature", State::Failed, "absent").note(
            "the receipt carries no signature member, so nothing attributes it to anyone \
             and no reader can ever establish who wrote it",
        );
    };
    let field = |k: &str| sig.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let (alg, key_id, value, canon) = (
        field("alg"),
        field("key_id"),
        field("value"),
        field("canonicalization"),
    );

    if alg != keys::ALG {
        return Check::new("signature", State::Failed, "unsupported").note(format!(
            "alg is {alg}, and version 1 defines only {}",
            keys::ALG
        ));
    }
    if canon != keys::CANONICALIZATION {
        return Check::new("signature", State::Failed, "unsupported").note(format!(
            "canonicalization is {canon}, not {}",
            keys::CANONICALIZATION
        ));
    }
    let Some(trust) = trust else {
        return Check::new("signature", State::NotChecked, "not checked")
            .note(format!("{alg}, key {key_id}"))
            .note("no trust root; pass --trust-root to check the signature");
    };
    let Some(epoch) = trust.key(&key_id) else {
        return Check::new("signature", State::Failed, "unknown key")
            .note(format!("the trust root carries no key {key_id}"));
    };
    // A key_id is <tenant_id>/<epoch>, and until now nothing compared the tenant it
    // names with the tenant the receipt claims. So a receipt naming one tenant, signed
    // by another tenant's key that happened to sit in the same trust root, verified as
    // valid: the cryptography held and the claim did not, which is the worse of the two
    // to get wrong. The chain check compares tenants across receipts for this reason,
    // and this follows it.
    let claimed = r
        .value
        .get("tenant_id")
        .and_then(Value::as_str)
        .unwrap_or("");
    let holder = epoch
        .tenant_id
        .as_deref()
        .unwrap_or_else(|| key_id.split('/').next().unwrap_or(""));
    if claimed != holder {
        return Check::new("signature", State::Failed, "wrong tenant").note(format!(
            "the receipt names tenant {}, and key {key_id} belongs to {holder}",
            if claimed.is_empty() {
                "nobody"
            } else {
                claimed
            }
        ));
    }
    let issued = r
        .value
        .get("issued_at")
        .and_then(Value::as_str)
        .unwrap_or("");
    let in_window = keys::within(issued, &epoch.not_before, &epoch.not_after);
    match keys::verify(&r.canonical(), &value, &epoch.public_key) {
        Err(e) => Check::new("signature", State::Failed, "invalid").note(e),
        Ok(()) => {
            let mut check = Check::new("signature", State::Ok, "valid")
                .note(format!("{alg}, key {key_id}"))
                .note(format!(
                    "epoch valid {} to {}",
                    day(&epoch.not_before),
                    day(&epoch.not_after)
                ));
            match in_window {
                Ok(true) => check,
                Ok(false) => {
                    check.state = State::Failed;
                    check.verdict = "outside epoch".into();
                    check.note(format!("issued_at {issued} falls outside the key's window"))
                }
                Err(e) => {
                    check.state = State::Failed;
                    check.verdict = "unreadable time".into();
                    check.note(e)
                }
            }
        }
    }
}

/// `sequence` and `prev_hash` are one claim in two halves: a place in a chain, and the link
/// that holds it there. Section 6 of the specification gives every receipt both, the first
/// one included, whose `prev_hash` is the genesis digest. A receipt carrying one without the
/// other is therefore not a receipt with a field missing, it is a receipt that says it sits
/// in a chain nobody can walk, and saying so is the whole point of reporting it.
fn half_a_chain(r: &Receipt) -> Option<String> {
    match (r.sequence(), r.prev_hash()) {
        (Some(n), None) => Some(format!(
            "the receipt claims sequence {n} and carries no prev_hash, so nothing links it to \
             the receipt before it"
        )),
        (None, Some(_)) => Some(
            "the receipt carries a prev_hash and no sequence, so there is no position for that \
             link to hold"
                .to_string(),
        ),
        // A link that cannot be a digest holds nothing. Section 4 rejects the abbreviated
        // form outright, and a receipt that withholds the link by writing one is not in a
        // better position than one that omits the member, so it does not report better.
        // Parsed here rather than only when a segment is supplied, because otherwise a
        // single receipt carrying gibberish reads as "not checked" and exits 0.
        (Some(n), Some(h)) => digest::parse(h).err().map(|e| {
            format!(
                "the receipt claims sequence {n} and its prev_hash is not a digest, so nothing \
                 links it to the receipt before it: {e}"
            )
        }),
        _ => None,
    }
}

fn chain(r: &Receipt, segment: Option<&[Receipt]>) -> Check {
    if let Some(half) = half_a_chain(r) {
        return Check::new("chain", State::Failed, "incomplete").note(half);
    }
    let Some(segment) = segment else {
        return Check::new("chain", State::NotChecked, "not checked")
            .note("single receipt; pass --chain to verify a segment");
    };
    if segment.len() < 2 {
        return Check::new("chain", State::NotChecked, "not checked")
            .note("a segment of one receipt has nothing to link");
    }
    let tenant = |x: &Receipt| {
        x.value
            .get("tenant_id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    for pair in segment.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if tenant(a) != tenant(b) {
            return Check::new("chain", State::Failed, "mixed tenants").note(format!(
                "sequence {} and {} belong to different tenants",
                a.sequence().unwrap_or(-1),
                b.sequence().unwrap_or(-1)
            ));
        }
        match (a.sequence(), b.sequence()) {
            (Some(x), Some(y)) if y == x + 1 => {}
            (Some(x), Some(y)) => {
                return Check::new("chain", State::Failed, "broken").note(format!(
                    "sequence jumps from {} to {}, so {} missing",
                    group(x),
                    group(y),
                    plural(y - x - 1, "receipt is", "receipts are")
                ))
            }
            _ => {
                return Check::new("chain", State::Failed, "broken")
                    .note("a receipt in the segment has no sequence")
            }
        }
        if b.prev_hash() != Some(a.digest_prefixed().as_str()) {
            return Check::new("chain", State::Failed, "broken").note(format!(
                "prev_hash at sequence {} does not match the receipt before it",
                group(b.sequence().unwrap_or(-1))
            ));
        }
    }
    let first = segment.first().and_then(Receipt::sequence).unwrap_or(-1);
    let last = segment.last().and_then(Receipt::sequence).unwrap_or(-1);
    // Matching by identifier alone would let an edited copy pass as present, since the
    // identifier is inside the record and an editor keeps it. The digest is what decides.
    let digest_here = segment.iter().any(|x| x.digest() == r.digest());
    let id_here = segment.iter().any(|x| x.id() == r.id());
    let mut check = Check::new("chain", State::Ok, "contiguous").note(format!(
        "{} receipts, sequence {} to {}",
        segment.len(),
        group(first),
        group(last)
    ));
    if !digest_here {
        check.state = State::Failed;
        if id_here {
            check.verdict = "differs".into();
            check = check.note(
                "the segment holds a receipt with this identifier, and it is not this one: \
                 the copy being verified was changed after it was issued",
            );
        } else {
            check.verdict = "not in segment".into();
            check = check.note("the receipt being verified is not part of this segment");
        }
    }
    // Only worth saying when the segment held up. After a failure it reads as though the
    // reader is still reassuring you about something.
    if check.state == State::Ok
        && segment.first().and_then(Receipt::prev_hash) == Some(digest::GENESIS)
    {
        check = check.note("the segment starts at the genesis digest");
    }
    check
}

fn inclusion(
    r: &Receipt,
    checkpoint: Option<&anchor::Checkpoint>,
    trust: Option<&keys::TrustRoot>,
) -> Check {
    let Some(a) = r.anchor() else {
        // A checkpoint that covers this receipt's position, beside a copy of the receipt
        // that carries no anchor, is not a receipt waiting to be anchored. The witness
        // has already covered that position, so an unanchored copy of it is a copy with
        // its anchor taken off, which is the cheapest way to try to hide a rewrite.
        //
        // This verdict accuses somebody, so it is only reached from a checkpoint that has
        // been authenticated. Sequence numbers run per tenant, so a checkpoint from
        // another log can cover the same numbers with nobody having done anything wrong,
        // and anyone can write a file claiming any range. Where the signature cannot be
        // checked, the weaker true thing is said instead.
        if let (Some(c), Some(sequence)) = (checkpoint, r.sequence()) {
            if c.sequence_from <= sequence && sequence <= c.sequence_to {
                let authentic = trust.and_then(|t| t.log(&c.log)).is_some_and(|entry| {
                    keys::verify(
                        &anchor::signed_body(c),
                        &c.signature.value,
                        &entry.public_key,
                    )
                    .is_ok()
                });
                if authentic {
                    return Check::new("inclusion", State::Failed, "anchor removed")
                        .note(format!(
                            "checkpoint {} covers sequence {}, and this copy of that receipt \
                             carries no anchor member",
                            c.checkpoint_id,
                            group(sequence)
                        ))
                        .note("a receipt the log has covered cannot stop being covered");
                }
                return Check::new("inclusion", State::NotChecked, "not yet anchored")
                    .note("the receipt carries no anchor member")
                    .note(format!(
                        "a checkpoint was supplied claiming to cover sequence {}, and its own \
                         signature could not be checked against a log in the trust root, so it \
                         says nothing about this receipt",
                        group(sequence)
                    ))
                    .note(
                        "until a receipt is anchored, nothing here would show a change made by \
                         whoever holds the signing key",
                    );
            }
        }
        return Check::new("inclusion", State::NotChecked, "not yet anchored")
            .note("the receipt carries no anchor member")
            // Said plainly, because it is the limit of everything above it. The three
            // checks before this one are questions about the signing key, so whoever
            // holds that key can rewrite this record, sign it again, and have it pass
            // all three. Only an anchor brings in a party that cannot be asked twice.
            .note(
                "until a receipt is anchored, nothing here would show a change made by \
                 whoever holds the signing key",
            );
    };
    let log = a
        .get("log")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let ckpt_id = a
        .get("checkpoint_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let index = a.get("index").and_then(Value::as_i64);
    let logged = a
        .get("logged_at")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let Some(proof) = a.get("inclusion_proof") else {
        return Check::new("inclusion", State::NotChecked, "no proof")
            .note(format!(
                "anchored to {log} as {ckpt_id}, with no inclusion proof attached"
            ))
            .note("ask the ledger for the proof, or pass --checkpoint");
    };
    let proof: anchor::InclusionProof = match serde_json::from_value(proof.clone()) {
        Ok(p) => p,
        Err(e) => {
            return Check::new("inclusion", State::Failed, "unreadable proof").note(e.to_string())
        }
    };
    // The position the proof states is printed to a reader, so it is checked rather than
    // repeated. The root check below never reads leaf_index or tree_size, so without this
    // a receipt can fold to the right root while naming a place it does not hold.
    if let Err(why) = anchor::position_is_consistent(&proof) {
        return Check::new("inclusion", State::Failed, "not proved").note(why);
    }
    let computed = match anchor::root_from_proof(&r.digest(), &proof) {
        Ok(root) => root,
        Err(e) => return Check::new("inclusion", State::Failed, "unreadable proof").note(e),
    };
    if computed != proof.root {
        return Check::new("inclusion", State::Failed, "not proved")
            .note("the path does not reach the root the proof names");
    }

    // The path reaching the root the proof itself names establishes nothing on its own.
    // Inclusion is proved only once the checkpoint carrying that root is shown to be
    // signed by the log, so that is the only case that says "proved".
    let mut check = Check::new("inclusion", State::NotChecked, "root recomputed").note(format!(
        "checkpoint {ckpt_id}, log index {}, logged {logged}",
        index.map(group).unwrap_or_else(|| "absent".into())
    ));

    match checkpoint {
        None => check.note(
            "the path reaches the root the proof names; the checkpoint itself is unchecked, \
             pass --checkpoint",
        ),
        Some(c) => {
            if c.root != proof.root {
                check.state = State::Failed;
                check.verdict = "not proved".into();
                return check.note("the checkpoint names a different root");
            }
            let bytes = anchor::signed_body(c);
            let log_key = trust.and_then(|t| t.log(&c.log));
            match log_key {
                None => check.note(
                    "the trust root carries no key for this log, so the checkpoint signature \
                     is unchecked",
                ),
                Some(entry) => match keys::verify(&bytes, &c.signature.value, &entry.public_key) {
                    Ok(()) => {
                        check.state = State::Ok;
                        check.verdict = "proved".into();
                        check.note(format!(
                            "checkpoint signed by {}, covering sequence {} to {}",
                            c.signature.key_id,
                            group(c.sequence_from),
                            group(c.sequence_to)
                        ))
                    }
                    Err(e) => {
                        check.state = State::Failed;
                        check.verdict = "not proved".into();
                        check.note(format!("checkpoint signature: {e}"))
                    }
                },
            }
        }
    }
}

fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{} {}", group(n), if n == 1 { one } else { many })
}

/// Thousands separators, because a sequence number is read by a person.
pub fn group(n: i64) -> String {
    let negative = n < 0;
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

fn day(t: &str) -> String {
    t.split('T').next().unwrap_or(t).to_string()
}

/// The sentence that closes every report. A verifier says what it checked; it does not
/// say that the action the receipt records was correct, permitted or compliant, and no
/// reader of this output should be able to mistake the one for the other.
pub const STATEMENT: &str = "This output states what was checked. It is not a statement that the recorded action was correct, permitted or compliant.";

/// The machine-readable form of a report.
///
/// Every front end serialises a report through this function, so that a report read in a
/// browser and a report read from a command line are the same object with the same words
/// in it. A second rendering of a verdict is a second vocabulary for it, and two
/// vocabularies for one verdict is how a reader ends up arguing with a receipt.
pub fn report_json(report: &Report) -> Value {
    let checks: Vec<Value> = report
        .checks
        .iter()
        .map(|c| {
            serde_json::json!({
                "check": c.name,
                "state": match c.state {
                    State::Ok => "ok",
                    State::NotChecked => "not_checked",
                    State::Failed => "failed",
                },
                "verdict": c.verdict,
                "notes": c.notes,
            })
        })
        .collect();
    serde_json::json!({
        "receipt_id": report.receipt_id,
        "digest": report.digest,
        "checks": checks,
        "passed": report.passed(),
        "statement": STATEMENT,
    })
}
