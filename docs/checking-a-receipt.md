# Checking a receipt

A record nobody can check is a claim, not evidence. This page walks through checking one
from start to finish, on Windows, macOS or Linux. It assumes you can open a terminal and
nothing beyond that: no GitHub account, no sign-up, and no account with us.

Where this sits: [the recorder](https://github.com/provaneo/provaneo-recorder) writes a
receipt for each tool call that goes through it,
this format says what a receipt holds, and the checker here proves a receipt is the one
that was issued. You are about to run the checker. You do not need the recorder first, because
a signed sample receipt comes with it.

The sample you are about to check says this, in plain words: an agent called `refund-bot`,
acting for a named person at a company, refunded an amount in the 100-500 bucket against a
payment on a support ticket. The receipt holds that bucket and a fingerprint of the
arguments rather than the amount; 142.50 USD is in `vectors/inputs/params.json`, the file
the fingerprint is taken over, which is published so every hash in the samples can be
recomputed. A policy rule should have stopped it for exceeding that person's daily refund
limit, and the refund went through anyway because the policy was only watching, not
enforcing. That is the kind of thing a receipt is for.

Four words you will meet before they are explained. The **trust root** is the file listing
the public keys of whoever issued a receipt, and when each key was valid. The **chain** is
the run of receipts either side of this one, each carrying the fingerprint of the one
before, so a removed record leaves a gap. A **checkpoint** is a signed statement from a log
that a batch of receipts existed by a certain time. The **vectors** are the sample records
in this repository, signed with a published test key so anybody can check them without
being given anything.

If you would rather not download anything, skip to section 9.

## 1. Get the checker

Open the [releases page](https://github.com/provaneo/provaneo-receipt/releases) and take
the file for your system. Where the names below say `vX.Y.Z`, the page shows the real
version, such as `v0.1.5`:

| Your system | The file |
| --- | --- |
| Windows, Intel or AMD | `provaneo-vX.Y.Z-windows-x86_64.zip` |
| Windows on ARM | `provaneo-vX.Y.Z-windows-arm64.zip` |
| Linux, Intel or AMD | `provaneo-vX.Y.Z-linux-x86_64.tar.gz` |
| Linux on ARM | `provaneo-vX.Y.Z-linux-arm64.tar.gz` |
| Mac, either kind | No download in the current release. Build it from source, below. |

The two ARM downloads appear on releases tagged after they were added, and are not on
releases already published. If the page you are looking at has only the two x86_64
files, it predates them: take a later release, or build from source.

If you are not sure which Windows you have, open Settings, then System, then About:
"System type" says either `x64-based processor` or `ARM-based processor`. On Linux,
`uname -m` prints `x86_64` or `aarch64`.

Each archive holds the checker, the specification, the licence, and a folder of sample
receipts to check. Nothing else, and nothing that runs on its own.

`SHA256SUMS` on the same page lists the fingerprint of every file, if you want to confirm
that what you downloaded is what was published. On Windows,
`Get-FileHash .\provaneo-vX.Y.Z-windows-x86_64.zip` prints it, with the name of the
file you actually took; on macOS and Linux,
`shasum -a 256 <file>`. Compare it with the line in `SHA256SUMS`. This is optional.

A matching fingerprint says the file is intact. It does not say we published it: anyone
can write a `SHA256SUMS` for files of their own. So `SHA256SUMS` is signed, and
`SHA256SUMS.sigstore.json` beside it on the releases page is the signature. It is a
keyless Sigstore signature, made by the release workflow itself, and what it attests is
that this repository's `release.yml` produced those bytes at that tag. There is no key of
ours for you to trust or for us to lose. To check it, with `pip install sigstore` and the
version you downloaded in place of `vX.Y.Z`:

```
sigstore verify identity SHA256SUMS \
    --bundle SHA256SUMS.sigstore.json \
    --cert-identity "https://github.com/provaneo/provaneo-receipt/.github/workflows/release.yml@refs/tags/vX.Y.Z" \
    --cert-oidc-issuer "https://token.actions.githubusercontent.com"
```

Both of those values matter, and a check that leaves either out is not a check: the
identity says which workflow in which repository signed, and the issuer says who vouched
for that identity, which here is GitHub's own token service. `cosign` verifies the same
bundle if you would rather use it. The signature covers `SHA256SUMS`, and `SHA256SUMS`
covers the archives, so checking the signature and then the fingerprint reaches every
file. This is optional too, and it is the part that would catch a file nobody here
published.

**On a Mac, there is nothing to download, and you need the source build.** GitHub gave
this organisation no macOS machine when 0.1.8 was built, twice, each time waiting fifteen
minutes without starting, so that release published nothing at all and the Mac leg was
removed rather than left to decide each release by chance. It returns when there is a
machine for it. If you would rather have a download than build, v0.1.7 on the same releases
page is the last release carrying Mac archives. It checks the same format, but it is older
than two things this guide describes: the checkpoint comparison in section 8, and the
`anchor removed` line in section 5.

The source build takes a few minutes and settles it: install [Rust](https://rustup.rs),
then paste these four lines:

```
git clone https://github.com/provaneo/provaneo-receipt.git
cd provaneo-receipt
cargo build --release -p receipt-cli
cp target/release/provaneo .
```

That leaves the same checker, and the samples, exactly where the commands below expect
them. Skip to section 4.

## 2. Unpack it

- **Windows**: right-click the file, choose Extract All, and pick a folder you can find
  again.
- **macOS**: double-click the file. A folder appears beside it.
- **Linux**: `tar -xzf provaneo-vX.Y.Z-linux-x86_64.tar.gz`, or
  `tar -xzf provaneo-vX.Y.Z-linux-arm64.tar.gz` on an ARM machine.

## 3. Open a terminal in that folder

- **Windows**: open the folder, click in the address bar at the top, type `powershell`
  and press Enter.
- **macOS**: right-click the folder, then Services, then New Terminal at Folder. Or open
  Terminal and type `cd `, then drag the folder onto the window and press Enter.
- **Linux**: `cd` into it, or right-click in the folder and open a terminal there.

## 4. Check the sample receipt

The archive comes with a receipt that is already signed, chained and anchored, so there is
something real to check before you have records of your own.

**Windows**

```
.\provaneo.exe verify vectors\receipt\example-signed.json --trust-root vectors\trust-root.json --chain vectors\chain\segment.json --checkpoint vectors\anchor\checkpoint.json
```

**macOS and Linux**

```
./provaneo verify vectors/receipt/example-signed.json \
    --trust-root vectors/trust-root.json \
    --chain vectors/chain/segment.json \
    --checkpoint vectors/anchor/checkpoint.json
```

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

Four checks, each with its own verdict, and two closing lines.

## 5. What each line means

| Line | Reading it |
| --- | --- |
| `receipt_id` | The identifier the recorder gave this record. An identifier survives an edit, so it is a label, never evidence. |
| `digest` | The fingerprint of this record. Every other check refers back to it, and it is what the next record in the chain carries. |
| `canonical ok` | The file is a well formed receipt, and its bytes are the exact bytes a signature is taken over. |
| `signature valid` | The record is the one the recorder issued, it has not changed since, and the key that signed it was valid at the time. |
| `chain contiguous` | The run of records you supplied is unbroken, and this record is one of them. |
| `inclusion proved` | The record was in the log no later than the checkpoint that covers it, which is what fixes when it existed. |
| `inclusion root recomputed` | The proof inside the receipt folds up to the root it names, and you did not supply the checkpoint carrying that root, so nobody has checked who signed it. This is what you get without `--checkpoint`. It is half of inclusion: the arithmetic holds, and the statement it rests on is unchecked. |
| `inclusion not yet anchored` | No checkpoint covers this record yet. Everything above this line is a question about the signing key, so whoever holds that key could have rewritten this record and signed it again, and nothing here would show it. |
| `inclusion anchor removed` | A checkpoint you supplied covers this record's position, its own signature checks out against the log, and the copy in front of you carries no anchor. A record the log has covered cannot stop being covered, so the absence is the finding. A checkpoint the reader cannot authenticate never produces this line: the record reads as not yet anchored instead. |

A check that could not run says `not checked` rather than passing quietly. Handing the
checker a single receipt with no chain gives you `chain not checked`, and that is the
honest answer: one record cannot be walked back.

The last two lines say that the output states what was checked, and that it is not a
statement that the recorded action was correct, permitted or compliant. That is the
boundary of what any signature can tell you, and it is printed every time on purpose.

One thing in the sample catches people out. Its policy section says the decision was
`deny`, while the outcome says the action succeeded. Both are true. The policy was running
in `observed` mode, which records a decision without acting on it, so the refund went
through against a rule that would have stopped it. A receipt reports what happened rather
than what should have, and that gap is exactly the kind of thing it exists to show.

## 6. Break it on purpose

Checking that a good record passes only proves half of it. The archive carries a copy of
the same receipt with one value changed after it was issued:

**Windows**

```
.\provaneo.exe verify vectors\receipt\example-edited.json --trust-root vectors\trust-root.json --chain vectors\chain\segment.json
```

**macOS and Linux**

```
./provaneo verify vectors/receipt/example-edited.json \
    --trust-root vectors/trust-root.json \
    --chain vectors/chain/segment.json
```

Three checks catch it independently, and the command exits with status 1 rather than 0:

```
signature    invalid          (signature does not check out against this key)
chain        differs          (5 receipts, sequence 418,820 to 418,824,
                               the segment holds a receipt with this identifier, and
                               it is not this one: the copy being verified was changed
                               after it was issued)
inclusion    not proved       (the path does not reach the root the proof names)
```

Inclusion is checked here without a checkpoint because the proof travels inside the
receipt, and an edited record no longer hashes up to the root that proof names.

The `canonical` line still passes, and it should: an edited receipt is still a well
formed receipt.

Make your own if you prefer: open `vectors/receipt/example-signed.json` in any text
editor, change a value inside it, save it under a new name and run that. Reformatting is
the exception, and deliberately so. Add spaces, reorder the fields, put it all on one
line, and it still passes, because the signature is taken over the canonical form rather
than over your file's layout. Change a value and nothing will save it.

## 7. Checking records of your own

The same command, with your own files. You need:

- the receipt, as JSON;
- the trust root of whoever issued it, which carries the public keys and the period each
  one was valid for;
- optionally the run of records around it, to check the chain;
- optionally the signed checkpoint named in the receipt's anchor. Inclusion is checked
  either way, because the proof travels inside the receipt; the checkpoint is what turns
  a recomputed root into a proved one, since a proof names the root it expects.

### If what you have is `receipts.jsonl`

The recorder writes one file, `receipts.jsonl`, with one receipt a line. `verify` checks
one receipt against the rest, so point it at a single receipt and hand it the whole file
as the chain. To take the last receipt out:

```
PowerShell:  Get-Content receipts.jsonl -Tail 1 | Out-File -Encoding utf8 receipt.json
shell:       tail -n 1 receipts.jsonl > receipt.json
```

`-Encoding utf8` is not decoration: Windows PowerShell 5.1 writes UTF-16 by default and
the checker will not read that file. Then:

```
provaneo verify receipt.json --trust-root trust-root.json --chain receipts.jsonl
```

`--chain` takes the file as it stands, either as one receipt a line or as a JSON array,
so it needs nothing done to it. Giving `receipts.jsonl` as the receipt itself refuses,
and prints these same two commands.

**Take the checkpoint from the log, not from whoever handed you the receipts.** This is
the one place where a file came from changes what it proves. The three checks above
inclusion all ask whether the signing key signed something, and the holder of that key can
sign whatever they like, including a rewritten record and a fresh checkpoint to match it.
A checkpoint fetched from the log is the one statement in the set that the key holder did
not make. A checkpoint that arrived in the same folder as the receipts was chosen by
whoever assembled the folder. The same goes for the log's public key: read it from the log
rather than from a trust root the same party published.

Leave out what you do not have. Each check reports separately, so a receipt with no
checkpoint still gives you a full answer about its signature.

`--trust-root` is the exception: leave it out and the command refuses to run at all,
exiting 3 and telling you where to find one. The chain and the inclusion proof are things
a receipt may honestly not have with it. The signature is not, and a verdict on a record
whose author was never checked is not worth printing.

If you are calling this from a script, read the verdicts rather than the exit status
alone. A check that could not run is reported as `not checked` and does not fail the run,
so forgetting `--chain` gives you exit 0 on a receipt whose chain nobody looked at.

What a missing signature does is the other way round, and the distinction is worth the
sentence. A receipt with no `signature` member satisfies the format, and the schema cannot
require one, because the signature is detached and the document the schema validates is the
document about to be signed. But nothing attributes such a record to anybody, and nothing
later can: signing it afterwards would change the bytes that were recorded. So the check
reads `absent` and fails the run. The same goes for a receipt carrying a `sequence` with no
`prev_hash`, which claims a place in a chain while withholding the link that holds it there.

The checker makes no network call at any point. There is no HTTP client inside it, and
nothing you check is sent anywhere.

## 8. Comparing checkpoints

One history cannot have two roots over one stretch of it. If you have a checkpoint from
the log and a checkpoint that came with the records, put them side by side:

```
./provaneo checkpoints from-the-log.json came-with-the-records.json \
  --trust-root trust-root.json
```

```
from-the-log.json             acme-prod sequence 0 to 7, 8 leaves, signature valid
came-with-the-records.json    acme-prod sequence 0 to 7, 8 leaves, signature broken

from-the-log.json (ckpt_00000000) and came-with-the-records.json (ckpt_00000000):
two different roots cover sequence 0 to 7.
```

The identifiers can be identical, which is why the command names the files. The signature
column is what decides whether the disagreement means anything: two files neither of which
the log signed say only that somebody wrote two files.

It also reports any stretch of sequence numbers that no checkpoint covers. That is
information rather than a fault. A history anchored from some point onward is ordinary,
and the report tells you where a change would not show.

## 9. If something goes wrong

**Windows says it protected your PC.** The downloads are not code-signed yet. Click More
info, then Run anyway. Running it from a terminal, as above, does not raise that screen at
all.

**macOS says the developer cannot be verified.** Same cause. Open System Settings, go to
Privacy & Security, scroll to Security, and click Open Anyway, which appears for about an
hour after you tried to run it. Or clear the download mark from the terminal with
`xattr -d com.apple.quarantine ./provaneo` and run it again.

**`command not found` or `not recognized`.** You are not in the folder you unpacked, or
you left off the `./` at the front on macOS and Linux. `ls` or `dir` should show
`provaneo` and a `vectors` folder.

**`provaneo: not found` on Alpine or another system without glibc.** That message is what
a shell says when the file is there but the system library it was built against is not.
The published Linux archive is built to carry its own, so take the current release: this
was true of releases before 0.1.10 and is fixed in it.

**`permission denied` on macOS or Linux.** `chmod +x ./provaneo`, then run it again.

**`digest is not 64 hex characters`.** The file holds a shortened hash such as
`sha256:9c1f...a37b`, which appears in documentation rather than in a real record. A
checker that accepted it would be accepting anything.

**`verify needs a trust root`.** The command stops rather than reporting, because
without the keys it cannot say who issued the record. The sample trust root is in the
archive at `vectors/trust-root.json`; for your own records, the recorder writes one when
you run `provaneo-recorder init`. If you only want to read a receipt rather than check
who signed it, `canonicalize` and `digest` work without one.

## 10. Without downloading anything

[provaneo.com/verify](https://provaneo.com/verify/) takes a receipt in your browser and
shows you its canonical form and its digest, without sending it anywhere. It stops short
of the signature, so it tells you what a record is, not that it is genuine. For that you
need the checker.

If your objection is to running a binary rather than to downloading, the `js/` folder in
this repository is the same format in JavaScript, with no dependencies: a hundred lines
you can read before you run them. That one is a download, of the repository.

## 11. Going deeper

`SPEC.md` is the specification: every field, the canonical form, how the chain and the
anchor are built, and how a verifier is expected to behave. It is written so that somebody
can implement the format without reading any of our code.

To produce receipts of your own rather than check the samples, you want
[the recorder](https://github.com/provaneo/provaneo-recorder). It stands in the path of
your agent's tool calls and writes a receipt for each one, which is the other half of
this. Its own guide, `docs/connecting-your-app.md`, names the file you open in four common
apps.
