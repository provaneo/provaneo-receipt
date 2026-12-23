# Checking a receipt

A record nobody can check is a claim, not evidence. This page walks through checking one
from start to finish, on Windows, macOS or Linux. It assumes you can open a terminal and
nothing beyond that: no Rust, no GitHub account, no sign-up, and no account with us.

If you would rather not download anything, skip to the last section.

## 1. Get the reader

Open the [releases page](https://github.com/provaneo/provaneo-receipt/releases) and take
the file for your system:

| Your system | The file |
| --- | --- |
| Windows | `provaneo-vX.Y.Z-windows-x86_64.zip` |
| Mac, Apple silicon (M1 and later) | Not published yet. See below. |
| Mac, Intel | Not published yet. See below. |
| Linux | `provaneo-vX.Y.Z-linux-x86_64.tar.gz` |

Each archive holds the reader, the specification, the licence, and a folder of sample
receipts to check. Nothing else, and nothing that runs on its own.

macOS downloads are not published yet. On a Mac,
`cargo build --release -p receipt-cli` builds the same reader from the same source and
puts it in `target/release`, and every step below then reads the same. The rest of this
page applies either way.

`SHA256SUMS` on the same page lists the fingerprint of every file, if you want to confirm
that what you downloaded is what was published. On Windows,
`Get-FileHash .\provaneo-vX.Y.Z-windows-x86_64.zip` prints it; on macOS and Linux,
`shasum -a 256 <file>`. Compare it with the line in `SHA256SUMS`. This is optional.

## 2. Unpack it

- **Windows**: right-click the file, choose Extract All, and pick a folder you can find
  again.
- **macOS**: double-click the file. A folder appears beside it.
- **Linux**: `tar -xzf provaneo-vX.Y.Z-linux-x86_64.tar.gz`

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

You should see four checks, each with its own verdict, and two closing lines.

## 5. What each line means

| Line | Reading it |
| --- | --- |
| `digest` | The fingerprint of this record. Every other check refers back to it, and it is what the next record in the chain carries. |
| `canonical ok` | The file is a well formed receipt, and its bytes are the exact bytes a signature is taken over. |
| `signature valid` | The record is the one the recorder issued, it has not changed since, and the key that signed it was valid at the time. |
| `chain contiguous` | The run of records you supplied is unbroken, and this record is one of them. |
| `inclusion proved` | The record was in the ledger no later than the checkpoint that covers it, which is what fixes when it existed. |

A check that could not run says `not checked` rather than passing quietly. Handing the
reader a single receipt with no chain gives you `chain not checked`, and that is the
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
signature    invalid         (signature does not check out against this key)
chain        differs         (5 receipts, sequence 418,820 to 418,824,
                              the segment holds a receipt with this identifier, and it
                              is not this one: the copy being verified was changed
                              after it was issued)
inclusion    not proved      (the path does not reach the root the proof names)
```

Inclusion is checked here without a checkpoint because the proof travels inside the
receipt, and an edited record no longer hashes up to the root that proof names.

The first line still passes, because an edited receipt is still a well formed receipt.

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
- optionally the signed checkpoint named in the receipt's anchor, to check inclusion.

Leave out what you do not have. Each check reports separately, so a receipt with no
checkpoint still gives you a full answer about its signature.

The reader makes no network call at any point. There is no HTTP client inside it, and
nothing you check is sent anywhere.

## 8. If something goes wrong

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

**`permission denied` on macOS or Linux.** `chmod +x ./provaneo`, then run it again.

**`digest is not 64 hex characters`.** The file holds a shortened hash such as
`sha256:9c1f...a37b`, which appears in documentation rather than in a real record. A
reader that accepted it would be accepting anything.

**`no trust root; pass --trust-root`.** The signature cannot be checked without the keys.
The sample trust root is in the archive at `vectors/trust-root.json`.

## 9. Without downloading anything

[provaneo.com/verify](https://provaneo.com/verify/) does the first steps in your browser:
paste a receipt, and the page puts it into canonical form and computes its digest without
sending it anywhere.

The `js/` folder in this repository is the same format implemented in JavaScript with no
dependencies. `node --test js/*.test.mjs` runs it against the same samples, if you have
Node and would rather read a hundred lines of JavaScript than trust a binary.

## 10. Going deeper

`SPEC.md` is the specification: every field, the canonical form, how the chain and the
anchor are built, and how a verifier is expected to behave. It is written so that somebody
can implement the format without reading any of our code.
