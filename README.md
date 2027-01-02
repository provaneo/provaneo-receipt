# receipt/v1

An audit trail format for AI agent actions. The record of one action taken by one
software agent, an AI agent calling tools on real systems, signed so that anybody can
check it: who delegated the authority, which agent acted, what it called, what the
customer's own policy decided, and what happened.

`receipt/v1` is an open format from [Provaneo](https://provaneo.com). This repository is
the format and the tool that checks it. It is Apache-2.0, and the specification is
written so that an implementation never has to read our code.

## Where this fits

Provaneo, in one line: connect it to your agent, it writes a signed receipt for each tool
call that goes through it, and anyone can check that receipt offline, with no account.

That is three repositories, and this one is the middle of them.

| Step | What it is | Where |
| --- | --- | --- |
| Connect | The recorder, which stands in the path of your agent's tool calls | [provaneo-recorder](https://github.com/provaneo/provaneo-recorder) |
| Record | The format a receipt is written in | Here: [`SPEC.md`](SPEC.md), the [schema](schema/receipt-v1.schema.json), the [field registry](schema/field-registry.json) and the [vectors](vectors/receipt/example-signed.json) |
| Check | The `provaneo` command, which checks a receipt | Here: the releases page |
| Countersign | The witness, which stamps a batch of records with a key the recorder's operator does not hold | [provaneo-witness](https://github.com/provaneo/provaneo-witness) |

**New here, and want a record of your own rather than a format to implement? Open
[provaneo-recorder](https://github.com/provaneo/provaneo-recorder) first.** It is the
program that writes these records, it has the five minute path, and it carries a small
tool server so you can get receipts without an agent of your own. Come back here when you
want to know what a receipt holds field by field, or when somebody hands you one to check.

## What a receipt is, in plain words

An agent is a program you gave a job to, that uses tools on its own to get it done.

A tool call is one thing the agent actually did with a tool: sent a message, moved a
file, made a refund.

A receipt is one record of one tool call. It is signed, which means stamped with a key
that only its writer holds, so a later change to the record shows up. Records are chained:
each one names the one before it, so a record that was taken out shows as a gap.

Checking a receipt means running a program that says whether the record was changed since
it was written. Anyone can run it, with nothing from us. That program is in this
repository, and a signed sample receipt comes with it.

**What you will be holding in two minutes.** The checker on your own machine, and its
output on a receipt you did not write: four checks, each reported on its own line.

**What it will not tell you.** Whether the action in the record was correct, permitted or
a good idea. Whether the person named on the record is who was at the keyboard; that name
is the one typed at setup and nothing anywhere confirmed it. What the agent actually sent,
because a receipt holds the names of the arguments and a fingerprint of them, not the values,
unless you declared a value you wanted kept.
And whether the trail is complete, because a call nobody wrote down leaves nothing
behind.

One action: **[Check a receipt in two minutes](#check-a-receipt-in-two-minutes)**.

The format binds to no transport. A receipt records the tool call as it was made, and
`action.protocol` is written down exactly as it appeared on the wire rather than mapped onto
a vocabulary of ours. The published vectors carry MCP over streamable HTTP, which is what the
examples were written against. An A2A call records the same way, and so does a call over
something nobody has written down yet.

You do not need the recorder to start. A signed sample receipt comes with the checker, so
you can see the whole thing work before you record anything of your own.

## Check a receipt in two minutes

Download the checker from the [releases page](https://github.com/provaneo/provaneo-receipt/releases),
unpack it, and check the receipt that comes with it. In plain words that receipt says: an
agent called `refund-bot`, acting for a named person, refunded an amount in the 100-500
bucket on a support ticket, against a policy rule that should have stopped it and was only
watching. The figure itself is not in the receipt, which carries the bucket and a
fingerprint of the arguments; `vectors/inputs/params.json`, the file that fingerprint is
taken over, is where 142.50 USD is written down.

```
./provaneo verify vectors/receipt/example-signed.json \
    --trust-root vectors/trust-root.json \
    --chain vectors/chain/segment.json \
    --checkpoint vectors/anchor/checkpoint.json
```

On Windows, one line: `.\provaneo.exe verify vectors\receipt\example-signed.json --trust-root vectors\trust-root.json --chain vectors\chain\segment.json --checkpoint vectors\anchor\checkpoint.json`

```
receipt_id   01JQ8F3K2M4P6R8T0V2X4Z6B8D
digest       sha256:b67e8578931eb656bdb6480539b9e5259d994fd72e00895a97fac7b811ac39bb
canonical    ok               (jcs/rfc8785, 1,904 bytes)
signature    valid            (ecdsa-p256-sha256, key ten_8f2c1a/2026-12,
                               epoch valid 2026-12-01 to 2027-03-01)
chain        contiguous       (5 receipts, sequence 418,820 to 418,824,
                               the segment starts at the genesis digest)
inclusion    proved           (checkpoint ckpt_00091422, log index 8,841,203, logged
                               2026-12-20T16:42:51.004Z,
                               checkpoint signed by provaneo-test-log/2026, covering
                               sequence 418,820 to 418,824)

This output states what was checked. It is not a statement that the
recorded action was correct, permitted or compliant.
```

Four checks, each reported on its own. The checker opens no network connection: there is
no HTTP client anywhere in its dependency tree, which a test asserts and `cargo tree`
confirms, and the trust root is a file you hand it rather than something it fetches.

Change a value in that file and run it again. The signature turns invalid, the record
stops matching the one of its name in the chain, and the inclusion proof no longer reaches
the root it names. Three checks notice independently, and the one that still
passes is `canonical`, because an edited file is still a well formed receipt.
`vectors/receipt/example-edited.json` is that file, if you would rather not make one.
Reformatting is the exception: reindent it, reorder the fields, put it on one line, and it
still passes, because the signature covers the canonical form rather than your layout.

**[Checking a receipt, step by step](docs/checking-a-receipt.md)** takes the same ground
slowly, on Windows, macOS or Linux, and says what every line of that output means.

## What a receipt cannot tell you

A valid signature says the record is the one the recorder issued and that nothing in it
has changed. It does not say the action was a good idea, and the output says so every
time it runs.

Nor can it prove that every action was recorded. An action the recorder never wrote down
leaves nothing behind. What the chain and the checkpoint do is narrower and still worth
having: a receipt that was written and later removed leaves a gap in the sequence, and an
anchored batch cannot be rewritten afterwards without the published root disagreeing. The
format's job is to make an edit or a deletion show up, not to make a silence impossible.

There is a second limit worth stating plainly. If the same party hands you both the
receipt and the trust root, a valid signature tells you the record has not changed since
it was signed, and nothing about whether that party is honest. A trust root is worth
something when you got it independently: published by the issuer at an address of their
own, agreed in a contract, or pinned when the relationship started. The format assumes
you obtained it that way; it cannot check that you did. The same applies with more force
to a checkpoint and to a log's key: take both from the log, not from whoever handed you
the receipts, or the anchor is checking one of the key holder's statements against
another.

There is a third limit, and it is the one that decides how much the rest is worth. A
signature is a question about a key, and the holder of that key can answer it either way.
Someone who holds the signing key can edit a receipt, sign it again, recompute every
`prev_hash` after it and sign the rest, and the canonical form, the signature and the
chain all pass, because the key answered all three. Only the anchor asks a question the
key holder cannot answer, because the root was countersigned by a witness, a party that
key holder does not control, before the edit was made. Not controlling it is the whole of
what a witness is: it does not make the witness independent, an outside party or a public
log, and the one Provaneo runs is ours. An unanchored receipt tells you what the key
holder says; the reader prints `not yet anchored` rather than letting that pass as
silence.

## What is here

| | |
| --- | --- |
| [`SPEC.md`](SPEC.md) | The specification. Normative, and written to be implemented without reading the code. |
| `schema/` | The [JSON Schema](schema/receipt-v1.schema.json) and a [machine-readable field registry](schema/field-registry.json). |
| `vectors/` | The conformance vectors, signed with a published test key. The [signed example](vectors/receipt/example-signed.json) is the one the quickstart checks, and the [edited copy](vectors/receipt/example-edited.json) is the one that must fail. |
| `vectors/inputs/` | The files the sample's digests are taken over, so every hash in the examples can be recomputed. |
| `crates/receipt-core` | The format in Rust: canonical form, digest, chain, signature, inclusion. |
| `crates/receipt-cli` | The `provaneo` command. |
| [`crates/receipt-wasm`](crates/receipt-wasm/README.md) | The same verifier compiled for a browser, so that a page can check a receipt without sending it anywhere. A build target, not another verifier: every verdict comes from `receipt-core` and is worded by it. |
| `js/` | The same format in JavaScript, no dependencies, for browsers and Node: canonical form, digest, signature, chain and inclusion, the same five things the command does. |

Two implementations, agreeing byte for byte on the published vectors, is what makes this a
format rather than a convention.

## Getting the checker

Binaries for Linux and Windows are on the releases page, x86_64 and arm64 of each, every
archive carrying the checker, the specification, the licence and the vectors. The arm64
pair appears on releases tagged after it was added and is not on releases already
published, so a release page showing only the two x86_64 files predates it.

The recorder has shipped arm64 for several releases. Until the pair above, a machine that
could run the recorder could not always run the checker that reads what it wrote, which is
the gap this closes.

**There is no Mac download in the current release, and the reason is machines rather than
code.** GitHub gave this organisation no macOS machine when 0.1.8 was built: the job
waited fifteen minutes without starting and was killed, twice, which published nothing at
all under that tag. The macOS leg is removed rather than left to decide each release by
chance, and it returns when there is a runner to put it on. v0.1.7 is the last release
carrying Mac archives.

On a Mac, or anywhere else without an archive on that page:

```
cargo build --release -p receipt-cli
```

The binaries are not code-signed yet, so Windows says the publisher is unknown if you open
one by double-clicking, and asks you to confirm. Run it from a terminal, as above, and that
screen does not appear at all. `SHA256SUMS` in the release carries the
digest of every archive, and `.github/workflows/release.yml` is the whole of how they
were built: from the tag, proving the binary both passes a good receipt and catches an
edited one before packaging it.

The other commands: `canonicalize` prints the bytes a signature is taken over, `digest`
prints their SHA-256, and `keygen` and `sign` exist for making test data. Neither
`canonicalize` nor `digest` needs a trust root.

`verify` does, and refuses without one, exiting 3 and explaining where to find it. The
chain and the inclusion proof are optional and report `not checked` when they are absent;
the signature is not, because without it nothing here says who issued the record, and a
reader who is told the record passed should not have to notice that the one check that
names its author never ran.

Otherwise exit status is 0 when no check failed and 1 when one did; a check that could
not run, such as the chain check on a single receipt, is reported as not checked and does
not fail the run. If you are scripting this, that distinction matters: forgetting
`--chain` gives you exit 0 and a `not checked` line, not a failure, so read the verdicts
rather than the exit status alone.
`--json` prints the same report for a machine.

## Running the tests

```
cargo test                   # the Rust suite, including the conformance vectors
node --test js/*.test.mjs    # the JavaScript port against the same vectors
cargo run --bin make-vectors # regenerates vectors/ byte for byte
```

`crates/receipt-wasm/tests/parity.test.mjs` needs both halves built first, with
`cargo build --release -p receipt-cli` and `crates/receipt-wasm/build.sh`. It runs every
case through the command and through the browser build and compares the two reports field
for field.

The vectors regenerate identically on every machine: the keys are fixed constants and
signing follows RFC 6979, so a regeneration that changes a byte is a change in the
format, and the diff says so. The samples that fail on purpose are every receipt directly under
`vectors/receipt/` except `example-signed.json` — `example-edited.json`,
`example-bad-signature.json`, `example-unsigned.json`,
`example-wrong-position.json` and `example-wrong-tenant.json` — together with
`segment-tampered.json` and `segment-gap.json`. Each exits 1.

`vectors/receipt/invalid/` holds the samples the published schema itself rejects, which
today is `example-malformed-prev-hash.json`. They are kept apart because every other
published vector is expected to validate against the schema and these are expected not
to: the schema check validates the first set and requires the second to be refused. A
checker must refuse them too, and this one does.

## Contributing

Code contributions are not open yet, and will need a signed agreement when they are.
Issues are welcome, and the most useful one is a checker of your own that disagrees with
the vectors: that is either a bug in the vectors or a gap in the specification, and both
matter.

The two private keys under `vectors/keys` are test keys, published deliberately, so that
nobody needs to be given anything to verify what is here. They sign the samples here and
nothing else.

## Version

`receipt/v1`. A minor version may add fields; the meaning of a field never changes; a
removal needs `receipt/v2` and a published migration. Section 10 of `SPEC.md` is the
whole policy.

Apache-2.0.
