// The canonical form is the one piece of this code that a stranger's bytes reach
// first, and everything downstream is a hash of what it produced. A panic here is a
// reader that dies on a file instead of reporting on it, so the property is simply
// that it always finishes.
//
// It checks a second property while it is here: canonicalising is idempotent. The
// canonical bytes must parse, and canonicalising them again must give the same bytes.
// If that ever fails, two honest readers can disagree about a digest, which is worse
// than a crash because nothing announces it.
#![no_main]

use libfuzzer_sys::fuzz_target;
use receipt_core::jcs::canonicalize;
use serde_json::Value;

fuzz_target!(|data: &[u8]| {
    let Ok(value) = serde_json::from_slice::<Value>(data) else {
        return;
    };

    let once = canonicalize(&value);

    let reparsed: Value = serde_json::from_slice(&once)
        .expect("canonical bytes must be valid JSON");
    let twice = canonicalize(&reparsed);

    assert_eq!(
        once, twice,
        "canonicalising a canonical form must not change it"
    );
});
