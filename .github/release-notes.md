The checker for `receipt/v1`, built from this tag for Linux and Windows, x86_64 and arm64 of each.

**There is no Mac download in this release.** GitHub gave this organisation no macOS machine when v0.1.8 was built: the job waited fifteen minutes without starting and was killed, twice, so nothing at all was published under that tag. Rather than hold the release until a machine appears, the macOS leg is removed and this release carries the four archives it can actually build. v0.1.7 is the last release with Mac archives, and on a Mac `cargo build --release -p receipt-cli` produces the same checker from this same source. The Mac downloads return when there is a machine to build them on.

**The two ARM downloads are new.** `linux-arm64.tar.gz` and `windows-arm64.zip` appear from this release onwards and are not on any release already published; if you are reading the notes of an earlier tag, that release carries the two x86_64 archives only. Both are built natively on ARM machines rather than cross-built, and the release run checks each one against the published vectors on the architecture it ships for before packaging it. Nothing is claimed about rebuilding either to the same bytes: `docs/reproducing-a-release.md` says so in those words, and the rebuild comparison does not cover them.

Each archive carries the binary, the specification, the licence and the conformance vectors, so the first thing you can do after unpacking is check a receipt:

```
provaneo verify vectors/receipt/example-signed.json \
    --trust-root vectors/trust-root.json \
    --chain vectors/chain/segment.json \
    --checkpoint vectors/anchor/checkpoint.json
```

Four checks, reported separately, with no network call at any point. A check that could not run says so rather than passing quietly.

The binaries are not code-signed, so Windows will warn that the publisher is unknown and ask you to confirm before running. `SHA256SUMS` carries the digest of every archive, and the workflow that produced them is in `.github/workflows/release.yml`: it builds from this tag, runs the binary against the vectors before packaging it, and does nothing else.

The same checks run in your browser at https://provaneo.com/verify/, and the JavaScript implementation under `js/` needs nothing but Node.

On any machine without an archive here, a Mac included, `cargo build --release -p receipt-cli` produces the same checker from the same source.

## What is new in 0.1.17

**`verify` now reads the file the recorder writes.** The recorder writes `receipts.jsonl`, one receipt a line, and pointing the checker at it answered `not valid JSON: trailing characters at line 2 column 1` and exited 2. That named the symptom and not the cause, and no page here or in the recorder said how to get one receipt out of the file, so the sentence this whole product rests on, that anyone can check a receipt offline, ended at a parse error for anybody who had not already worked it out. A file holding one receipt now reads whichever way it is written, an export array of one included.

**A file holding several receipts is still refused, and that is deliberate.** The checker verifies one receipt against the chain around it, so given five it would have to pick one, and nothing in the output would say which one it picked: that answers a question you did not ask. Instead the refusal counts them and prints the two commands that do work, one for PowerShell and one for a shell. A test takes the recipe out of that message and runs it on every change, because an error that stops a reader without telling them what to type is the fault being fixed, and a recipe nobody runs is how it comes back.

**Linux and Windows ARM machines have their own downloads.** `provaneo-vX.Y.Z-linux-arm64.tar.gz` and `provaneo-vX.Y.Z-windows-arm64.zip`, built natively on ARM runners and checked against the published vectors on the architecture they ship for before packaging. If you installed the recorder on an ARM laptop, which ships arm64 archives of its own, you can now read what it writes on that same machine instead of building the checker from source.

**A `prev_hash` that is present but is not a digest now fails the check instead of being passed over.** `sequence` and `prev_hash` are one claim in two halves, and 0.1.15 refused a receipt that omitted the link. A receipt that kept the member and filled it with something that is not a digest at all was never parsed unless you also supplied `--chain`: the chain check read `not checked` and the run exited 0. So a script reading the exit status was told a record had passed when its only link to the record before it was unreadable and nobody had looked at it. Such a record now reports `chain incomplete` and exits 1. `vectors/receipt/invalid/example-malformed-prev-hash.json` is the case, and both published readers refuse it.

**The specification calls the countersigner a witness, because that is what it is.** Section 7 said the checkpoint was written to a transparency log. A witness is a party that the holder of the signing key does not control, which is the whole of what it is and the whole of what it proves; it is not thereby independent, an outside party or a public log, and `provaneo-witness` sets out that limit under "What it is not". Nothing about the format or the checks changes here.

**The sample receipts no longer claim a publication that never took place.** Every published sample carried `anchor.entry_type`, which section 7 gives only to a checkpoint that has been mirrored to a public transparency log. The sample checkpoint is signed by a test key published in this repository and is mirrored nowhere, so the field asserted something untrue in the first file anybody checks. No digest, signature, root or byte count moves with its removal, because `anchor` sits outside the canonical form. Three other statements the samples did not support are corrected in the same pass: the README named three failing samples where seven fail, the quickstart described the sample as recording a refund of 142.50 USD when the receipt carries a bucket and a fingerprint rather than the amount, and the table of line meanings had no row for `inclusion root recomputed`, which is what you get whenever the checkpoint is not supplied.

## What is new in 0.1.16

**A checkpoint carrying a member this version does not model now checks out instead of being reported as forged.** The signature on a checkpoint covers the document the witness wrote. The checker was rebuilding that document from the eight fields it knows and checking the signature against its own rebuilding, so a checkpoint carrying anything else failed, and the line a reader saw said the checkpoint's signature does not check out, which points the finger at the witness. It now canonicalises the document as it arrived with only the `signature` member removed, which is what the specification always said and what the JavaScript reader has always done. The practical consequence: until this release the anchoring format could not gain a member without every published checker calling a correctly signed checkpoint forged. `vectors/anchor/checkpoint-with-an-extra-member.json` is the case, and all three readers, the command, the browser build and the JavaScript port, now answer it alike.

Nothing else changes. A checkpoint whose signature really is wrong still fails, and so does one whose document has been edited after signing, which is the same thing said from the other side.

## What is new in 0.1.15

**A receipt with no signature now fails the check instead of reporting its absence.** Until this release the checker printed `signature absent` and exited 0, so a person read the truth and a script read a pass. If you call `provaneo verify` from a script, or `provaneo-recorder verify`, which is this same reader, that is the change to know about: a record nothing attributes to anybody now exits 1. Nothing about the format has changed here. A receipt without a `signature` member is still a valid `receipt/v1` document, and the schema cannot require one, because the signature is detached and the document the schema validates is the document about to be signed. What that means is now said in the specification rather than left for a reader to work out: such a record is attributable to nobody, and no later step repairs it, since signing it afterwards would change the bytes that were recorded.

**A receipt that claims a place in a chain without the link that holds it there is refused.** `sequence` and `prev_hash` are one claim in two halves. Section 6 gives every receipt both, the first one included, whose `prev_hash` is the genesis digest. A receipt carrying one without the other reads as a position in a chain nobody can walk, and the chain check now says so.

**The specification names three levels and says which one is evidence.** Schema-valid means the document has the right shape and may carry nothing a reader can check. Complete means it also carries `tenant_id`, `sequence`, `prev_hash` and `signature`. Verified means a reader checked them against a trust root it did not get from the same party. A service that receives receipts may accept an incomplete one. No reader may report one as having passed.

## What is new in 0.1.14

**A receipt can no longer be shown as proved while naming a position it does not hold.** The inclusion check folded the path a receipt carries and compared the result with the root, and never read the `leaf_index` and `tree_size` the receipt states, although it printed them back to you. So a record could reach the right root while claiming to sit somewhere else in the batch, and the reader repeated that claim beside the word `proved`. The checker now follows the exact sequence of turns a path to the stated position takes, so one position passes and every other fails, including a neighbour at the same depth, which shares the path's length and differs only in its order. Receipts written by `provaneo-recorder` are not affected: it builds its proofs with this same code and they were always consistent.

**The same check is in the JavaScript reader, and a new vector holds both to it.** `vectors/receipt/example-wrong-position.json` is the published example with a true path and a false position. Both implementations refuse it, which is what makes this a rule of the format rather than a habit of one program.

**The field registry says what `anchor/index` counts.** It is the record's position in the log as a whole, while `leaf_index` and `tree_size` are positions inside the one tree a checkpoint covers, so a small `leaf_index` beside a large `index` is correct and not a fault. The specification always said so; the machine-readable registry did not, and a table generated from it could mislead a reader into the mistake this release is otherwise about.

## What is new in 0.1.13

Nothing changes in the checker itself. Three things change in what you can find out about it.

**The Linux download can be rebuilt from source and compared, and the steps are published.** `docs/reproducing-a-release.md` gives the exact commands, the compiler version they must be run with, and what to check if your digest differs. The compiler is now pinned in `rust-toolchain.toml` rather than being whatever `stable` meant on the day, because a claim that holds only until the compiler changes under us is not a claim. Every release run now builds the source twice more, on two machines at two different directories, and fails if the binaries differ.

**Nothing is claimed for the Windows download, and the page says why.** Two builds of one commit differ in twenty bytes: the linker records when it ran in the PE header and the debug directory. That is the Windows toolchain, not the source, and we would rather name it than let one sentence cover both downloads.

**Every dependency is checked against a licence list, and the parts list now names each one.** The list holds ten permissive terms, each with its reason beside it, and the check reads the whole locked dependency graph on every change rather than only what a change adds. The parts list published with 0.1.12 recorded no licence for any of its 66 packages; this one carries each package's declared licence.

## What is new in 0.1.12

**`verify` now refuses to run without `--trust-root`, and exits 3.** Before this, leaving it out printed `signature  not checked` and exited **0**: a person reading the output saw the truth, and a script reading the exit status was told the receipt had passed. If you are scripting `provaneo verify` without a trust root, you will now get a non-zero exit where you used to get zero. That is the point of the change rather than a side effect of it. The chain and the inclusion proof are genuinely optional and still report `not checked` without failing; the signature is not optional, because without it nothing here says who issued the record. `canonicalize` and `digest` still need no trust root.

**A key is now bound to the tenant it names.** A `key_id` is `<tenant_id>/<epoch>`, and nothing compared the tenant inside it with the tenant the receipt claims, so a receipt naming one tenant and signed with another tenant's key from the same trust root verified as `valid`. It now reports `wrong tenant` on its own line, naming both, because the signature really is sound and the fault is whose key it is.

**The vectors prove that no normalisation is performed.** The same word composed and decomposed is now a published pair: different canonical bytes, different digests, both stable. An implementation that quietly normalises fails on it.

**`trust-root/v1` and `checkpoint/v1` have published schemas**, and every published vector is validated against all three schemas on every change. `receipt-v1.schema.json` had been published and validated by nothing until now. The specification is also corrected where it called the trust root a signed document: it carries no signature, and where you obtained it is the whole of its security.

**A pull request that brings in a copyleft dependency is now refused.** Dependency review runs with a denial list, and it was watched refusing a licence before being relied on. It reviews what a change adds rather than what is already here, which is the point: this binary is Apache-2.0 and a reciprocal licence arriving in its tree is a licence we would be breaking.

## What is new in 0.1.11

**`SHA256SUMS` is signed.** A fingerprint proves a download is intact; it does not say we published it, and anybody can write a `SHA256SUMS` of their own. `SHA256SUMS.sigstore.json` on this page is a keyless Sigstore signature made by this repository's release workflow, and `docs/checking-a-receipt.md` gives the exact command to check it, with the identity and the issuer spelled out. A signature nobody can check is decoration, so the command is part of the release rather than something to work out.

**A parts list.** `provaneo-vX.Y.Z-sbom.spdx.json` lists what is inside the binary, named and versioned, so a question about a crate can be answered from this page. It is covered by `SHA256SUMS`, and so by the signature.

**The reader is fuzzed.** Canonicalisation and receipt parsing now have fuzz targets that run on every change: malformed input must produce an error rather than a crash, and canonicalising twice must give the same bytes, because two readers that disagree about a digest announce nothing.

**The sample receipts changed.** The fourth receipt in the sample chain called a tool and an agent named after work that does not exist yet. They are ordinary names now. Every sample shares one Merkle tree, so the tree values and three signatures in `vectors/` moved with them. Nothing in the format changed, and the digest of the sample receipt is what it was.

## What is new in 0.1.10

**The Linux archive now starts on every common Linux system, Alpine included.** It was built against the build machine's C library, so on a system without glibc the loader it asked for was absent and the shell answered `provaneo: not found` — which reads like a missing file rather than a missing library. The Linux binary is now built against musl and carries its C library inside it: one archive, the same name as before, nothing for a reader to choose between. The checker opens no network connection and resolves no hostname, so there is nothing a static build costs it. The release workflow now refuses to publish unless every archive it expects is present, and asserts that the Linux binary names no loader and needs no shared library before it is packaged.

## What is new in 0.1.9

Nothing in the checker itself. 0.1.9 exists because v0.1.8 published no files: its macOS leg was never given a machine and the publishing step skipped behind it. The code is the 0.1.8 code, built and released without a Mac leg. Everything below describes it.

## What was new in 0.1.8

**`provaneo checkpoints`.** A checkpoint is the one statement about a set of records that whoever signed those records did not make. Two checkpoints that disagree mean the records were changed after they were anchored, or that two histories were anchored under one name. Give the command two or more checkpoint files for one log and it reports two different roots over one range, one root claimed for two ranges, and any stretch of sequence numbers no checkpoint covers. It names the files rather than the checkpoint identifiers, because two files carrying one identifier is the case it exists for. It exits 1 on a conflict.

**`inclusion` can now fail with `anchor removed`.** Where the checkpoint you supply covers a receipt's sequence number and the copy of that receipt in front of you carries no anchor, that is the finding, not a receipt waiting to be anchored. Taking the anchor off used to be the cheapest way to hide a change, and it used to read as `not yet anchored` and pass. The JavaScript implementation under `js/` carries the same rule, so the reader in your browser and the reader on your command line cannot disagree.

**`not yet anchored` now says what it means.** Where a receipt carries no anchor, the output says, in as many words, that nothing above that line would show a change made by whoever holds the signing key. That is true of the canonical form, the signature and the chain alike: all three are questions about that key.

**Take a checkpoint from the log, not from whoever handed you the receipts.** This is now said in the specification, in `README.md` and in `docs/checking-a-receipt.md`, because it is the hinge the whole thing turns on. A checkpoint that arrived beside the receipts was chosen by whoever assembled them, and a log's key read from a trust root the same party published is that party's claim about whose key it is.
