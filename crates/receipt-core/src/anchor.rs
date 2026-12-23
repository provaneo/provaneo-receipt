//! Anchoring: a batch of receipts is hashed into a Merkle tree, the root is signed as a
//! checkpoint, and the checkpoint goes to a transparency log. Nothing identifying
//! leaves the tenant.
//!
//! Hashing follows RFC 6962, so an implementer has a published reference rather than
//! our description: leaves are prefixed with a zero byte and internal nodes with a one.

use crate::digest;
use serde::{Deserialize, Serialize};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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
