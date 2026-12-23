The reader for `receipt/v1`, built from this tag for Linux and Windows.

Each archive carries the binary, the specification, the licence and the conformance
vectors, so the first thing you can do after unpacking is check a receipt:

```
provaneo verify vectors/receipt/example-signed.json \
    --trust-root vectors/trust-root.json \
    --chain vectors/chain/segment.json \
    --checkpoint vectors/anchor/checkpoint.json
```

Four checks, reported separately, with no network call at any point. A check that could
not run says so rather than passing quietly.

The binaries are not code-signed, so Windows will warn that the publisher is unknown and
ask you to confirm before running. `SHA256SUMS` carries the digest of every
archive, and the workflow that produced them is in `.github/workflows/release.yml`: it
builds from this tag, runs the binary against the vectors before packaging it, and does
nothing else.

The same checks run in your browser at https://provaneo.com/verify/, and the JavaScript
implementation under `js/` needs nothing but Node.

macOS builds follow in a later version; until then, `cargo build --release -p receipt-cli` on a Mac
produces the same reader from the same source.
