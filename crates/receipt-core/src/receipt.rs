//! A receipt, and the two things every reader does to one: take its canonical form,
//! and take its digest.

use crate::{digest, jcs};
use serde_json::Value;

/// Members that are written after the bytes they would otherwise cover, and are
/// therefore outside the canonical form. Order matters to nothing but readability.
pub const DETACHED: [&str; 2] = ["signature", "anchor"];

pub const SCHEMA: &str = "receipt/v1";

#[derive(Debug, Clone)]
pub struct Receipt {
    pub value: Value,
}

impl Receipt {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: Value =
            serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
        if !value.is_object() {
            return Err("a receipt is a JSON object".into());
        }
        Ok(Self { value })
    }

    pub fn schema(&self) -> Option<&str> {
        self.value.get("schema").and_then(Value::as_str)
    }

    pub fn id(&self) -> &str {
        self.value
            .get("receipt_id")
            .and_then(Value::as_str)
            .unwrap_or("(absent)")
    }

    pub fn sequence(&self) -> Option<i64> {
        self.value.get("sequence").and_then(Value::as_i64)
    }

    pub fn prev_hash(&self) -> Option<&str> {
        self.value.get("prev_hash").and_then(Value::as_str)
    }

    pub fn signature(&self) -> Option<&Value> {
        self.value.get("signature")
    }

    pub fn anchor(&self) -> Option<&Value> {
        self.value.get("anchor")
    }

    /// The receipt with the detached members removed. Unknown members stay: an
    /// extension a reader does not understand is still covered by the signature.
    pub fn body(&self) -> Value {
        let mut body = self.value.clone();
        if let Some(map) = body.as_object_mut() {
            for key in DETACHED {
                map.remove(key);
            }
        }
        body
    }

    /// The bytes that are signed, and the bytes the next receipt digests.
    pub fn canonical(&self) -> Vec<u8> {
        jcs::canonicalize(&self.body())
    }

    pub fn digest(&self) -> [u8; 32] {
        digest::sha256(&self.canonical())
    }

    /// `sha256:...`, the form that appears in the next receipt's `prev_hash`.
    pub fn digest_prefixed(&self) -> String {
        digest::prefixed(&self.digest())
    }
}

/// A chain segment, from text: a JSON array of receipts, or one receipt a line. Both
/// appear in the wild, an export hands you the array and a log tail hands you the lines,
/// and a reader should not have to know which one they were sent.
pub fn parse_segment(text: &str) -> Result<Vec<Receipt>, String> {
    if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(text) {
        return items
            .into_iter()
            .map(|v| Receipt::from_json(&v.to_string()))
            .collect();
    }
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(Receipt::from_json)
        .collect()
}
