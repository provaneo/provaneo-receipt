//! The trust root, and the one signature check the format needs.
//!
//! Version 1 has a single algorithm, `ecdsa-p256-sha256`, and a single encoding for a
//! signature value: base64 of the raw sixty-four byte r||s pair. DER is not accepted,
//! because two encodings of one signature means two digests of one receipt.

use crate::digest;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
use p256::EncodedPoint;
use serde::{Deserialize, Serialize};

pub const ALG: &str = "ecdsa-p256-sha256";
pub const CANONICALIZATION: &str = "jcs/rfc8785";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Jwk {
    pub kty: String,
    pub crv: String,
    pub x: String,
    pub y: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyEpoch {
    pub key_id: String,
    #[serde(default)]
    pub tenant_id: Option<String>,
    pub alg: String,
    pub not_before: String,
    pub not_after: String,
    pub public_key: Jwk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub log: String,
    #[serde(default)]
    pub origin: Option<String>,
    pub alg: String,
    pub public_key: Jwk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustRoot {
    pub schema: String,
    pub issued_at: String,
    #[serde(default)]
    pub keys: Vec<KeyEpoch>,
    #[serde(default)]
    pub logs: Vec<LogEntry>,
}

impl TrustRoot {
    pub fn from_json(text: &str) -> Result<Self, String> {
        let root: TrustRoot =
            serde_json::from_str(text).map_err(|e| format!("not a trust root: {e}"))?;
        if root.schema != "trust-root/v1" {
            return Err(format!("unknown trust root schema: {}", root.schema));
        }
        Ok(root)
    }

    pub fn key(&self, key_id: &str) -> Option<&KeyEpoch> {
        self.keys.iter().find(|k| k.key_id == key_id)
    }

    pub fn log(&self, name: &str) -> Option<&LogEntry> {
        self.logs.iter().find(|l| l.log == name)
    }
}

/// Instants in a receipt and in a trust root are RFC 3339 in UTC, which makes them
/// comparable as text. A timestamp that is not in UTC is rejected rather than guessed at.
pub fn within(instant: &str, not_before: &str, not_after: &str) -> Result<bool, String> {
    for t in [instant, not_before, not_after] {
        if !t.ends_with('Z') {
            return Err(format!("timestamp is not in UTC: {t}"));
        }
    }
    Ok(instant >= not_before && instant < not_after)
}

pub fn verifying_key(jwk: &Jwk) -> Result<VerifyingKey, String> {
    if jwk.kty != "EC" || jwk.crv != "P-256" {
        return Err(format!("unsupported key: {} {}", jwk.kty, jwk.crv));
    }
    let url = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let x = url.decode(&jwk.x).map_err(|e| format!("key x: {e}"))?;
    let y = url.decode(&jwk.y).map_err(|e| format!("key y: {e}"))?;
    if x.len() != 32 || y.len() != 32 {
        return Err("key coordinates are not 32 bytes".into());
    }
    let point =
        EncodedPoint::from_affine_coordinates(x.as_slice().into(), y.as_slice().into(), false);
    VerifyingKey::from_encoded_point(&point).map_err(|e| format!("key is not on the curve: {e}"))
}

/// Checks a detached signature over the canonical bytes.
pub fn verify(canonical: &[u8], value_b64: &str, jwk: &Jwk) -> Result<(), String> {
    let raw = B64
        .decode(value_b64)
        .map_err(|e| format!("signature value is not base64: {e}"))?;
    if raw.len() != 64 {
        return Err(format!(
            "signature is {} bytes, not the 64 of a raw r||s pair",
            raw.len()
        ));
    }
    let sig = Signature::from_slice(&raw).map_err(|e| format!("signature: {e}"))?;
    verifying_key(jwk)?
        .verify(canonical, &sig)
        .map_err(|_| "signature does not check out against this key".to_string())
}

/// The digest a signature is taken over, as text. Printed so that a reader can compare
/// it with a digest computed by any other tool.
pub fn signed_digest(canonical: &[u8]) -> String {
    digest::prefixed(&digest::sha256(canonical))
}
