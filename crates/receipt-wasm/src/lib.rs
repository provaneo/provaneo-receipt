//! The receipt/v1 verifier, compiled for a browser.
//!
//! There is one verifier. This crate adds no check, relaxes none, and words no verdict of
//! its own: every answer it returns comes from `receipt_core::verify` and is serialised by
//! `receipt_core::verify::report_json`, the same function the command-line reader prints
//! from. Two verifiers that disagree are worse than none, so the only thing here is the
//! border between Rust and JavaScript.
//!
//! Nothing in this module opens a socket. Verification is offline, in the browser as
//! everywhere else.

use receipt_core::{anchor, keys, receipt, verify, Receipt};
use wasm_bindgen::prelude::*;

/// What `verify` refuses with when it is handed no trust root. The command-line reader
/// refuses in the same case rather than reporting "not checked" on a signature and
/// exiting as though the receipt had passed, and a browser gets the same treatment.
const NO_TRUST_ROOT: &str = "verify needs a trust root, and will not report on a receipt without one. A trust root is the published list of signing keys and the periods they were valid for: it is what turns \"this signature checks out\" into \"this record came from them\".";

/// A verifier holding one trust root, which is the set of keys it will accept a signature
/// from. The console hands it the account's own trust root rather than having one
/// compiled in, so the same build serves every account.
#[wasm_bindgen]
pub struct Verifier {
    root: keys::TrustRoot,
}

#[wasm_bindgen]
impl Verifier {
    /// Build a verifier from the text of a trust root.
    ///
    /// Throws on an absent trust root and on one that cannot be read, with a different
    /// message for each: they send whoever is reading to different places.
    #[wasm_bindgen(constructor)]
    pub fn new(trust_root_json: &str) -> Result<Verifier, JsError> {
        if trust_root_json.trim().is_empty() {
            return Err(JsError::new(NO_TRUST_ROOT));
        }
        let root = keys::TrustRoot::from_json(trust_root_json)
            .map_err(|e| JsError::new(&format!("the trust root could not be read: {e}")))?;
        Ok(Verifier { root })
    }

    /// Check one receipt and return the report.
    ///
    /// The report is the object the command-line reader prints under `--json`: a receipt
    /// id, the digest of the canonical form, the four checks each with its own state,
    /// verdict and notes, whether anything failed, and the statement that closes it.
    ///
    /// `chain` is the segment this receipt belongs to, as a JSON array or one receipt a
    /// line, and `checkpoint` is the signed checkpoint its anchor names. Both are
    /// optional: without them those two checks report that they were not checked, which
    /// is an honest answer for a receipt that does not carry them.
    pub fn verify(
        &self,
        receipt_json: &str,
        chain: Option<String>,
        checkpoint: Option<String>,
    ) -> Result<JsValue, JsError> {
        let r = Receipt::from_json(receipt_json)
            .map_err(|e| JsError::new(&format!("the receipt could not be read: {e}")))?;
        let segment =
            match chain.as_deref() {
                Some(text) => Some(receipt::parse_segment(text).map_err(|e| {
                    JsError::new(&format!("the chain segment could not be read: {e}"))
                })?),
                None => None,
            };
        let ckpt: Option<anchor::Checkpoint> = match checkpoint.as_deref() {
            Some(text) => Some(
                serde_json::from_str(text)
                    .map_err(|e| JsError::new(&format!("the checkpoint could not be read: {e}")))?,
            ),
            None => None,
        };
        let report = verify::verify(&verify::Inputs {
            receipt: &r,
            trust_root: Some(&self.root),
            segment: segment.as_deref(),
            checkpoint: ckpt.as_ref(),
        });
        let text = serde_json::to_string(&verify::report_json(&report)).expect("report serialises");
        js_sys::JSON::parse(&text).map_err(|_| JsError::new("the report could not be returned"))
    }
}

/// The canonical bytes a signature is taken over, as text. Needs no trust root, because
/// it checks nothing: it is what a reader compares against another tool.
#[wasm_bindgen]
pub fn canonicalize(receipt_json: &str) -> Result<String, JsError> {
    let r = Receipt::from_json(receipt_json)
        .map_err(|e| JsError::new(&format!("the receipt could not be read: {e}")))?;
    String::from_utf8(r.canonical())
        .map_err(|_| JsError::new("the canonical form is not valid UTF-8"))
}

/// The digest of the canonical form, in the `sha256:` form that the next receipt in a
/// chain carries as its `prev_hash`. Needs no trust root.
#[wasm_bindgen]
pub fn digest(receipt_json: &str) -> Result<String, JsError> {
    let r = Receipt::from_json(receipt_json)
        .map_err(|e| JsError::new(&format!("the receipt could not be read: {e}")))?;
    Ok(r.digest_prefixed())
}

/// The version of the verifier inside this build, so that a report read in a browser can
/// be said to have come from a known one.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
