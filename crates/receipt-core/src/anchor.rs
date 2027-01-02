//! Anchoring: a batch of receipts is hashed into a Merkle tree, the root is signed as a
//! checkpoint, and the checkpoint is countersigned by a witness. Nothing leaves the
//! tenant beyond the log name the tenant chose.
//!
//! Hashing follows RFC 6962, so an implementer has a published reference rather than
//! our description: leaves are prefixed with a zero byte and internal nodes with a one.

use crate::digest;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest as _, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofStep {
    /// Which side the sibling sits on, `left` or `right`.
    pub side: String,
    pub hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InclusionProof {
    pub leaf_index: u64,
    pub tree_size: u64,
    pub root: String,
    pub path: Vec<ProofStep>,
}

/// A checkpoint, and the document it arrived as.
///
/// `value` is kept because the signature covers the bytes the witness wrote, not our
/// reading of them. Rebuilding the document from these fields loses a member this version
/// does not model, and a lost member changes the canonical form, so a checkpoint that is
/// correctly signed would be reported as one whose signature does not check out. The fields
/// are for reading; `value` is what gets canonicalised.
#[derive(Debug, Clone)]
pub struct Checkpoint {
    pub schema: String,
    pub checkpoint_id: String,
    pub log: String,
    pub root: String,
    pub tree_size: u64,
    pub sequence_from: i64,
    pub sequence_to: i64,
    pub timestamp: String,
    pub signature: CheckpointSignature,
    pub value: Value,
}

#[derive(Deserialize)]
struct CheckpointFields {
    schema: String,
    checkpoint_id: String,
    log: String,
    root: String,
    tree_size: u64,
    sequence_from: i64,
    sequence_to: i64,
    timestamp: String,
    signature: CheckpointSignature,
}

impl<'de> Deserialize<'de> for Checkpoint {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(d)?;
        let fields: CheckpointFields =
            serde_json::from_value(value.clone()).map_err(serde::de::Error::custom)?;
        Ok(Self {
            schema: fields.schema,
            checkpoint_id: fields.checkpoint_id,
            log: fields.log,
            root: fields.root,
            tree_size: fields.tree_size,
            sequence_from: fields.sequence_from,
            sequence_to: fields.sequence_to,
            timestamp: fields.timestamp,
            signature: fields.signature,
            value,
        })
    }
}

impl Serialize for Checkpoint {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.value.serialize(s)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointSignature {
    pub alg: String,
    pub key_id: String,
    pub value: String,
}

pub fn leaf_hash(receipt_digest: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update([0x00]);
    h.update(receipt_digest);
    h.finalize().into()
}

pub fn node_hash(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update([0x01]);
    h.update(left);
    h.update(right);
    h.finalize().into()
}

/// Walks a receipt digest up the path and returns the root it reaches.
/// The sides a proof must carry for this leaf in a tree of this size.
///
/// It mirrors `proof_for`'s walk: pairs are hashed, a lone node at the end of a level is
/// promoted unchanged and contributes no step, and a node's own position decides whether
/// its sibling sits on the left or the right. The sequence is therefore different for
/// every leaf, which is what lets it pin a position rather than only a depth: two leaves
/// at the same depth differ somewhere in this list.
pub fn sides_expected(leaf_index: u64, tree_size: u64) -> Option<Vec<&'static str>> {
    if tree_size == 0 || leaf_index >= tree_size {
        return None;
    }
    let (mut i, mut n) = (leaf_index, tree_size);
    let mut sides = Vec::new();
    while n > 1 {
        if i ^ 1 < n {
            sides.push(if i % 2 == 0 { "right" } else { "left" });
        }
        n = n.div_ceil(2);
        i /= 2;
    }
    Some(sides)
}

/// Whether the proof's own numbers can describe the path it carries.
///
/// The root check never reads `leaf_index` or `tree_size`, so without this a receipt can
/// fold to the right root while stating a position it does not hold, and the reader
/// prints that position back as part of a verdict saying proved. Comparing the whole
/// sequence of sides, rather than only its length, is what makes one position pass and
/// every other fail, including a neighbour at the same depth.
pub fn position_is_consistent(proof: &InclusionProof) -> Result<(), String> {
    let place = format!(
        "{} of {}",
        crate::verify::group(proof.leaf_index as i64),
        crate::verify::group(proof.tree_size as i64)
    );
    let Some(expected) = sides_expected(proof.leaf_index, proof.tree_size) else {
        return Err(format!(
            "the proof places the record at {place}, which is not a position in that tree"
        ));
    };
    if expected.len() != proof.path.len() {
        return Err(format!(
            "the proof carries {} steps, and a path to {place} has {}",
            proof.path.len(),
            expected.len()
        ));
    }
    for (step, side) in proof.path.iter().zip(expected) {
        if step.side != side {
            return Err(format!(
                "the proof folds in an order no path to {place} takes"
            ));
        }
    }
    Ok(())
}

pub fn root_from_proof(
    receipt_digest: &[u8; 32],
    proof: &InclusionProof,
) -> Result<String, String> {
    let mut node = leaf_hash(receipt_digest);
    for step in &proof.path {
        let sibling = digest::parse(&step.hash)?;
        node = match step.side.as_str() {
            "left" => node_hash(&sibling, &node),
            "right" => node_hash(&node, &sibling),
            other => {
                return Err(format!(
                    "proof step side is neither left nor right: {other}"
                ))
            }
        };
    }
    Ok(digest::prefixed(&node))
}

/// The root over a whole batch, in the order the receipts were sequenced.
pub fn root(digests: &[[u8; 32]]) -> Option<[u8; 32]> {
    if digests.is_empty() {
        return None;
    }
    let mut level: Vec<[u8; 32]> = digests.iter().map(leaf_hash).collect();
    while level.len() > 1 {
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            next.push(if pair.len() == 2 {
                node_hash(&pair[0], &pair[1])
            } else {
                pair[0]
            });
        }
        level = next;
    }
    Some(level[0])
}

/// The proof for one position in a batch.
pub fn proof_for(digests: &[[u8; 32]], index: usize) -> Option<InclusionProof> {
    if index >= digests.len() {
        return None;
    }
    let mut level: Vec<[u8; 32]> = digests.iter().map(leaf_hash).collect();
    let mut i = index;
    let mut path = Vec::new();
    while level.len() > 1 {
        if i ^ 1 < level.len() {
            let sibling = level[i ^ 1];
            path.push(ProofStep {
                side: if i % 2 == 0 {
                    "right".into()
                } else {
                    "left".into()
                },
                hash: digest::prefixed(&sibling),
            });
        }
        let mut next = Vec::with_capacity(level.len().div_ceil(2));
        for pair in level.chunks(2) {
            next.push(if pair.len() == 2 {
                node_hash(&pair[0], &pair[1])
            } else {
                pair[0]
            });
        }
        level = next;
        i /= 2;
    }
    Some(InclusionProof {
        leaf_index: index as u64,
        tree_size: digests.len() as u64,
        root: digest::prefixed(&level[0]),
        path,
    })
}

/// Two checkpoints that cannot both describe one history.
///
/// A checkpoint is the one statement about a tenant's records that the tenant did not
/// make, so two of them that disagree is the strongest evidence this format can carry:
/// either the records were rewritten after they were anchored, or two different
/// histories were anchored under one log name. Neither has an innocent reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub reason: String,
    /// Positions in the set that was compared, not identifiers. Two checkpoints carrying
    /// one identifier is the case this exists to report, so an identifier cannot be what
    /// names them.
    pub a: usize,
    pub b: usize,
}

/// Every pair of checkpoints that disagree, in the order found.
///
/// This is a comparison, not a check of either one. A conflict between two checkpoints
/// neither of which is signed by the log says only that somebody wrote two files, so a
/// caller reports the signatures alongside it.
pub fn conflicts(checkpoints: &[Checkpoint]) -> Vec<Conflict> {
    let mut found = Vec::new();
    for i in 0..checkpoints.len() {
        for j in (i + 1)..checkpoints.len() {
            let (a, b) = (&checkpoints[i], &checkpoints[j]);
            if a.log != b.log {
                continue;
            }
            let overlap_from = a.sequence_from.max(b.sequence_from);
            let overlap_to = a.sequence_to.min(b.sequence_to);
            if overlap_from <= overlap_to {
                if a.root != b.root {
                    found.push(Conflict {
                        reason: format!(
                            "two different roots cover sequence {} to {}",
                            crate::verify::group(overlap_from),
                            crate::verify::group(overlap_to)
                        ),
                        a: i,
                        b: j,
                    });
                    continue;
                }
                if a.sequence_from != b.sequence_from || a.sequence_to != b.sequence_to {
                    found.push(Conflict {
                        reason: "one root is claimed for two different ranges".to_string(),
                        a: i,
                        b: j,
                    });
                    continue;
                }
                if a.signature.value != b.signature.value || a.timestamp != b.timestamp {
                    found.push(Conflict {
                        reason: "the same batch was witnessed twice, at two different times"
                            .to_string(),
                        a: i,
                        b: j,
                    });
                }
                continue;
            }
            if a.checkpoint_id == b.checkpoint_id {
                found.push(Conflict {
                    reason: "two checkpoints share one identifier and cover different ranges"
                        .to_string(),
                    a: i,
                    b: j,
                });
            }
        }
    }
    found
}

/// A stretch of sequence numbers that no checkpoint in the set covers.
///
/// Not a fault on its own. A history is anchored from some point onward, and a tenant who
/// started anchoring last week has every right to a gap before that. It is reported
/// because a gap is where a rewrite would not show, and a reader should know where that is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    pub from: i64,
    pub to: i64,
}

pub fn gaps(checkpoints: &[Checkpoint]) -> Vec<Gap> {
    let mut ranges: Vec<(i64, i64)> = checkpoints
        .iter()
        .map(|c| (c.sequence_from, c.sequence_to))
        .collect();
    ranges.sort();
    let mut out = Vec::new();
    let mut covered_to: Option<i64> = None;
    for (from, to) in ranges {
        if let Some(previous) = covered_to {
            if from > previous + 1 {
                out.push(Gap {
                    from: previous + 1,
                    to: from - 1,
                });
            }
        }
        covered_to = Some(covered_to.map_or(to, |c| c.max(to)));
    }
    out
}

/// Checks a checkpoint's own signature against the log's published key.
///
/// The same two halves as inclusion: the signature covers the canonical form of the
/// checkpoint with its own `signature` member removed, and nothing else.
pub fn signed_body(c: &Checkpoint) -> Vec<u8> {
    let mut body = c.value.clone();
    if let Some(members) = body.as_object_mut() {
        members.remove("signature");
    }
    crate::jcs::canonicalize(&body)
}
