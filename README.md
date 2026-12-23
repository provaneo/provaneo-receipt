# receipt/v1

Companies are handing software agents real access to real systems: refunds, tickets,
cloud permissions, code. The logs exist afterwards, but tying an action back to the
person the agent was acting for, and to what it was allowed to do at that moment, takes
work that has to be done in advance. This format is that work, done once.

A receipt is the record of one action taken by one software agent: the human who
delegated the authority, the agent that acted, the tool it called, what the customer's
own policy decided, and what happened. It is signed, it is linked to the records either
side of it, and anybody can check it without asking anyone for permission.

`receipt/v1` is an open format from [Provaneo](https://provaneo.com), and this repository
is the format itself: the specification, a set of sample records anyone can test an
implementation against, and a reader that checks a receipt on your own machine with no
network call at any point. Apache-2.0, and the specification is written so that an
implementation never has to read our code.

- [What a receipt holds, field by field](https://provaneo.com/receipt/)
- [How checking one works, in your browser](https://provaneo.com/verify/)
- [Why any of this exists](https://provaneo.com)

New to this? [Checking a receipt, step by step](docs/checking-a-receipt.md) goes from the
download to a checked record, on Windows, macOS or Linux, and explains every line of the
result.

## Try it in two minutes

Download the reader from the [releases page](https://github.com/provaneo/provaneo-receipt/releases),
unpack it, and check the receipt that comes with it:

```
provaneo verify vectors/receipt/example-signed.json \
    --trust-root vectors/trust-root.json \
    --chain vectors/chain/segment.json \
    --checkpoint vectors/anchor/checkpoint.json
```

```
receipt_id   01JQ8F3K2M4P6R8T0V2X4Z6B8D
digest       sha256:b67e8578931eb656bdb6480539b9e5259d994fd72e00895a97fac7b811ac39bb
canonical    ok              (jcs/rfc8785, 1,904 bytes)
signature    valid           (ecdsa-p256-sha256, key ten_8f2c1a/2026-12,
                              epoch valid 2026-12-01 to 2027-03-01)
chain        contiguous      (5 receipts, sequence 418,820 to 418,824,
                              the segment starts at the genesis digest)
inclusion    proved          (checkpoint ckpt_00091422, log index 8,841,203, logged
                              2026-12-20T16:42:51.004Z,
                              checkpoint signed by provaneo-test-log/2026, covering
                              sequence 418,820 to 418,824)

This output states what was checked. It is not a statement that the
recorded action was correct, permitted or compliant.
```

Four checks, each reported on its own line. The record is unchanged since it was issued,
it was signed by a key that was valid at the time, the records around it line up, and it
was in the ledger by the time the checkpoint says it was.

That closing statement is part of the output rather than a disclaimer about it. A valid
signature says the record is the one the recorder issued and that nothing in it has
changed. It says nothing about whether the action was a good idea.

To break it, change one character in the file and run it again. The signature turns
invalid, the record stops matching the one of that name in the chain, and the inclusion
proof no longer reaches the root it names. Three checks notice independently, and the
one that still passes is the first line, because the edited file is still a well formed
receipt. `vectors/receipt/example-edited.json` is that file, if you would rather not
make one.

## What is here

| | |
| --- | --- |
| `SPEC.md` | The specification. Normative, and written to be implemented without reading the code. |
| `schema/` | JSON Schema and a machine-readable field registry. |
| `vectors/` | The conformance vectors, signed with a published test key. |
| `vectors/inputs/` | The files the sample's digests are taken over, so every hash in the examples can be recomputed. |
| `crates/receipt-core` | The format in Rust: canonical form, digest, chain, signature, inclusion. |
| `crates/receipt-cli` | The `provaneo` command. |
| `js/` | The same format in JavaScript, no dependencies, for browsers and Node. |

Two implementations is the point rather than an accident. A canonical form with one
implementation is a convention; with two that agree byte for byte on the published
vectors, it is a format.

## Getting it

Built binaries for Linux and Windows are on the
[releases page](https://github.com/provaneo/provaneo-receipt/releases). Each archive
carries the binary, the specification, the licence and the conformance vectors, so the
first thing you can do after unpacking is check a receipt. macOS builds follow in a later
version; until then, and on any other platform, `cargo build --release -p receipt-cli`
produces the same reader from the same source, and the JavaScript implementation under
`js/` needs nothing but Node.

The binaries are not code-signed yet, so Windows will say the publisher is unknown and
ask you to confirm; [the guide](docs/checking-a-receipt.md) has the steps.
`SHA256SUMS` in the release carries the digest of every archive, and the workflow that
built them is in `.github/workflows/release.yml`: it builds from the tag, proves the
binary both passes a good receipt and catches an edited one before packaging it, and does
nothing else.

## From source, and the ways it fails

```
cargo run --bin provaneo -- verify vectors/receipt/example-signed.json \
    --trust-root vectors/trust-root.json \
    --chain vectors/chain/segment.json \
    --checkpoint vectors/anchor/checkpoint.json
```

The vectors carry a test key on purpose, so nobody has to be given anything to verify
them. The same files, failing in the three ways a set of receipts can fail:

```
provaneo verify vectors/receipt/example-bad-signature.json --trust-root vectors/trust-root.json
provaneo verify vectors/receipt/example-signed.json --chain vectors/chain/segment-tampered.json
provaneo verify vectors/receipt/example-signed.json --chain vectors/chain/segment-gap.json
```

Other commands: `canonicalize` prints the bytes a signature is taken over, `digest`
prints their SHA-256, and `keygen` and `sign` exist for producing test data.

The exit status is 0 when no check failed and 1 when one did. A check that could not run,
such as the chain check on a single receipt, is reported as not checked and does not fail
the run. `--json` prints the same report for a machine.

## Offline, as a property rather than a promise

There is no HTTP client anywhere in the dependency tree, which `cargo tree` will confirm
and a test in `crates/receipt-core/tests/conformance.rs` asserts. The trust root is a
file the reader is given. Nothing in this repository can transmit parameter content,
because no field carries any: `action.params_hash` is computed where the action happened.

## Running the tests

```
cargo test                 # the Rust suite, including the conformance vectors
node --test js/*.test.mjs   # the JavaScript port against the same vectors
cargo run --bin make-vectors # regenerates vectors/ byte for byte
```

The vectors regenerate identically on every machine: the keys are fixed constants and
signing follows RFC 6979, so a regeneration that changes a byte is a change in the
format, and the diff says so.

## Contributing

Code contributions are not being accepted yet. When they are, a signed contributor
agreement will be required, so that there is a clear record of who granted what, and the
text will be the Apache Individual Contributor License Agreement with only the names
changed. Issues are welcome in the meantime, and the most useful one is a reader of your
own that disagrees with the vectors: that is either a bug in the vectors or a gap in the
specification, and both matter.

The two private keys under `vectors/keys` are test keys, published deliberately, so that
nobody needs to be given anything to verify what is here. They sign the samples in this
repository and nothing else.

## Version

`receipt/v1`. A minor version may add fields; the meaning of a field never changes; a
removal needs `receipt/v2` and a published migration. Section 10 of `SPEC.md` is the
whole policy.

Apache-2.0.
