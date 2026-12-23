//! Key generation and signing, here only so that the repository can produce its own
//! test vectors. Production keys are made and held per tenant, never by this binary.

use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use receipt_core::Receipt;
use std::fs;

pub fn keygen(key_id: &str, out: &str) -> Result<(), String> {
    let signing = SigningKey::random(&mut rand_core::OsRng);
    let verifying = signing.verifying_key();
    let point = verifying.as_affine().to_encoded_point(false);
    let jwk = serde_json::json!({
        "kty": "EC",
        "crv": "P-256",
        "x": B64URL.encode(point.x().ok_or("key has no x coordinate")?),
        "y": B64URL.encode(point.y().ok_or("key has no y coordinate")?),
    });
    let private = format!("{}\n", B64.encode(signing.to_bytes()));
    fs::write(format!("{out}.private"), private).map_err(|e| e.to_string())?;
    fs::write(
        format!("{out}.public.json"),
        serde_json::to_string_pretty(&serde_json::json!({ "key_id": key_id, "public_key": jwk }))
            .map_err(|e| e.to_string())?
            + "\n",
    )
    .map_err(|e| e.to_string())?;
    println!("wrote {out}.private and {out}.public.json for key {key_id}");
    Ok(())
}

fn load(path: &str) -> Result<SigningKey, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let bytes = B64
        .decode(text.trim())
        .map_err(|e| format!("{path}: {e}"))?;
    SigningKey::from_slice(&bytes).map_err(|e| format!("{path}: {e}"))
}

/// Signs the canonical form and returns the receipt with its signature member set.
pub fn sign_file(receipt: &str, private_key: &str, key_id: &str) -> Result<String, String> {
    let text = fs::read_to_string(receipt).map_err(|e| format!("{receipt}: {e}"))?;
    let r = Receipt::from_json(&text)?;
    let key = load(private_key)?;
    let sig: Signature = key.sign(&r.canonical());
    let mut value = r.body();
    value["signature"] = serde_json::json!({
        "alg": receipt_core::keys::ALG,
        "key_id": key_id,
        "value": B64.encode(sig.to_bytes()),
        "canonicalization": receipt_core::keys::CANONICALIZATION,
    });
    if let Some(a) = r.anchor() {
        value["anchor"] = a.clone();
    }
    serde_json::to_string_pretty(&value).map_err(|e| e.to_string())
}
