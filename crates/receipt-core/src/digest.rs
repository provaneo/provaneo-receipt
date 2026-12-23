//! Digests, written the way they appear in a receipt: `sha256:` and lower-case hex.

use sha2::{Digest, Sha256};

pub const PREFIX: &str = "sha256:";

/// The genesis digest. The first receipt in a tenant chain carries this as `prev_hash`:
/// thirty-two zero bytes, which cannot be the digest of any receipt.
pub const GENESIS: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().into()
}

pub fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// `sha256:<64 hex characters>`.
pub fn prefixed(bytes: &[u8; 32]) -> String {
    format!("{PREFIX}{}", hex(bytes))
}

/// Reads a `sha256:`-prefixed digest back into bytes. Rejects anything else, including
/// the abbreviated forms used in documentation.
pub fn parse(s: &str) -> Result<[u8; 32], String> {
    let hexpart = s
        .strip_prefix(PREFIX)
        .ok_or_else(|| format!("digest is not prefixed {PREFIX}: {s}"))?;
    if hexpart.len() != 64 || !hexpart.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("digest is not 64 hex characters: {s}"));
    }
    let mut out = [0u8; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hexpart[i * 2..i * 2 + 2], 16).expect("hex checked above");
    }
    Ok(out)
}
