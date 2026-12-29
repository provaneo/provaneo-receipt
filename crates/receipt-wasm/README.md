# The verifier, in a browser

This crate compiles `receipt-core` to WebAssembly so that a page can check a receipt
without sending it anywhere. It is a build target of the published verifier and nothing
more: it adds no check, relaxes none, and words no verdict of its own. Every answer comes
from `receipt_core::verify` and is serialised by `receipt_core::verify::report_json`, the
same function the command-line reader prints from.

That is deliberate. Two verifiers that disagree about one receipt are worse than no
verifier at all, so there is one, and `tests/parity.test.mjs` holds it to that: every
case in it runs through both the command line and this build, and the two reports have to
be the same object, field for field.

## Building it

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version <the version Cargo.lock resolves>
crates/receipt-wasm/build.sh
```

The output lands in `crates/receipt-wasm/pkg`: a plain ES module and the WebAssembly file
beside it. No bundler plugin, no Node build step. `build.sh` refuses if the installed
`wasm-bindgen` is not the version the lock file resolves the crate to, because that
mismatch is a fault in a page rather than an error at build time.

## Size

About 250 KB of WebAssembly and 14 KB of JavaScript, which is about 110 KB over the wire
compressed. Built with `wasm-opt -Oz`; without `wasm-opt` on the path the module is roughly
a tenth larger again, and the build says so.

Deliberately approximate, and `build.sh` prints the exact bytes for the version you build.
A precise figure in a file like this is the kind that goes stale quietly: it keeps reading as
authoritative after the version it belongs to has gone. The figures move with every release
because the verifier this compiles is part of the same workspace, so the number worth
printing here is the order of magnitude a reader needs to decide whether to ship it to a
browser, and the number worth trusting is the one the build just printed.

Whatever the figure, it is a size on disk. It is not read off an HTTP response and says
nothing about what a server sent, what encoding it chose, or what a visitor received.

## Using it

```js
import init, { Verifier } from "./receipt_wasm.js";

await init();
const verifier = new Verifier(trustRootJson);
const report = verifier.verify(receiptJson);
```

`verify` takes two further arguments, both optional: the chain segment this receipt belongs
to, as a JSON array or one receipt a line, and the signed checkpoint its anchor names.

The report is the object `provaneo verify --json` prints:

```json
{
  "receipt_id": "01JQ8F3K2M4P6R8T0V2X4Z6B8D",
  "digest": "sha256:b67e85...",
  "checks": [{ "check": "canonical", "state": "ok", "verdict": "ok", "notes": ["..."] }],
  "passed": true,
  "statement": "This output states what was checked. ..."
}
```

Read `state` on each check. `passed` is true when nothing failed, which includes a report
where nothing could be checked, so a reader that tests `passed` alone will call a receipt
good on the strength of four checks that never ran.

`canonicalize` and `digest` are also exported. Neither needs a trust root, because neither
checks anything: they are what a reader compares against another tool.

## What it checks

Four things, each with its own state, and a check that could not run says so rather than
passing quietly.

- **The canonical form.** That the receipt declares the `receipt/v1` schema and that its
  RFC 8785 canonical form, the byte sequence a signature covers, reproduces itself.
- **The signature.** That the receipt carries one at all, and that it is a valid
  `ecdsa-p256-sha256` signature over those bytes, made by a key in the trust root you
  supplied, during an epoch that covers the receipt's own `issued_at`, and belonging to the
  tenant the receipt names. A receipt with no signature member fails: nothing attributes it
  to anybody, and no later step can repair that, since signing it afterwards would change
  the bytes that were recorded.
- **The chain.** That `sequence` and `prev_hash` are either both present or both absent,
  since one without the other claims a place in a chain nobody can walk. Then, given a
  segment, that each receipt's `prev_hash` is the digest of the one before it, that sequence
  numbers are unbroken, and that this receipt sits where it claims.
- **Inclusion in a log.** Given an anchor, that the inclusion path reaches the root the
  proof names. With a checkpoint as well, that the checkpoint's own signature is a log
  key's, which is the only part of this a key holder cannot forge by signing again.

## What it does not check

- **Whether what happened was right.** A receipt is a record of an action. That it verifies
  says the record is intact and says who issued it. It says nothing about whether the
  action was correct, permitted or compliant, which is why every report closes with a
  sentence saying so.
- **Whether the facts in the receipt are true.** The person and the agent on a receipt are
  declared by whoever set the recorder up. Verification does not check that declaration
  against anything.
- **Who the trust root belongs to.** The keys are whatever you handed it. Where that file
  came from, and whether it is the one the tenant published, is outside this build.
- **Anything that needs the network.** Nothing here opens a socket. A trust root, a chain
  segment and a checkpoint are arguments, never fetched.
- **Revocation.** There is no key revocation in `receipt/v1`. An epoch's window is the only
  thing that limits a key.
- **Whether a receipt is missing.** A chain shows a gap where a sequence number is absent.
  Nothing can show a receipt that was never written.
