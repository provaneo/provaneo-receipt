# receipt/v1

The record of one action taken by one software agent, signed by the system that observed
it and linked to the records either side of it.

This document is the specification. It is written for somebody implementing the format
without access to our code, and it is normative: where an implementation and this
document disagree, the document is right. The reference implementation in this
repository is one reader, not the definition.

Status: draft, version 1. Format version: `receipt/v1`.

## 1. What a receipt is, and is not

A receipt is a statement of fact by the system that recorded it: this agent, acting under
this human's delegation, called this tool, the customer's own policy returned this
decision, and this is what happened. Every field is an observed fact or a reference to
one.

A receipt is not a certificate. A valid signature says that the record is the one the
recorder issued and that nothing in it has changed since. It says nothing about whether
the action was correct, permitted, safe or compliant. Verifier output must preserve that
distinction, and section 9 says how.

Five design rules follow from this, and they constrain every later version:

1. One receipt describes one action. Not a session, not a conversation, not a task.
2. A receipt is complete on its own. Reading it requires no lookup against any service.
3. No derived judgments. No scores, no risk classifications, no summaries.
4. The canonical form is stable forever. A field may be added in a minor version; the
   meaning of an existing field never changes; removing one requires a major version and
   a published migration.
5. Unknown members are preserved by verifiers and ignored by consumers, so an extension
   never breaks verification.

## 2. The document

A receipt is a JSON object. Three members are required at the top level: `schema`,
`receipt_id` and `issued_at`. Everything else is strongly expected but absent rather than
invented when the recorder does not know it, because a guessed field is worse than a
missing one.

| Member | Type | Meaning |
| --- | --- | --- |
| `schema` | string | Fixed value `receipt/v1`. |
| `receipt_id` | string, ULID | Assigned by the recorder. Sorts by time. The deduplication key. |
| `issued_at` | string, RFC 3339 UTC | When the recorder created the record, to millisecond precision. Ends in `Z`. |
| `tenant_id` | string | Opaque tenant identifier. Never a customer name. |
| `sequence` | integer | Per-tenant monotonic position, assigned where the chain is assembled. |
| `prev_hash` | string | `sha256:` and the digest of the previous receipt's canonical form. The first receipt in a chain carries the genesis digest of section 6. |
| `principal` | object | The human. `type` (`human`, `scheduled`, `system`), `subject`, `idp`, `email_hash`, `delegation_id`, `delegated_at`. `email_hash` is keyed per tenant, never a bare digest of the address, and is still personal data; see below. The principal is **declared by the recorder, not authenticated**: a verifier can confirm that the declaration has not changed since it was signed, and cannot confirm that the named person was the person. Where no human is behind the action, `type` is `system`, and that absence is itself the finding. |
| `agent` | object | `id` (SPIFFE identifier where available, otherwise a stable name), `name`, `version`, `build_digest`, `runtime`. |
| `invocation` | object | `chain` (ordered hops, each `hop`, `actor`, and `receipt_id` where that hop was itself recorded), `trigger`, `session_id`, `trace_id` in W3C trace context form. |
| `action` | object | `protocol` with its revision, `transport`, `tool`, `tool_digest`, `params_hash`, `params_schema_hash`, `selectors`, `resource`. |
| `policy` | object | `bundle_id`, `bundle_digest`, `decision`, `matched`, `engine`, `evaluated_in_us`, `mode`, `fail_mode`. `mode` is `enforced` or `observed`, and it decides whether `decision` was applied. In `observed` mode a `deny` is recorded and not acted on, so a denied decision can sit beside a succeeded outcome: that pairing is the finding, not a contradiction. `fail_mode` is the configured behaviour when policy cannot be evaluated at all, and says nothing about a decision that was reached. |
| `outcome` | object | `status` (`succeeded`, `failed`, `unknown`), `code`, `latency_ms`, `error_class`. |
| `estate` | string | The system the action landed in. The join key when actions are grouped by the system they landed in. |
| `signature` | object | Detached. See section 5. |
| `anchor` | object | Detached, added asynchronously. See section 7. |

`policy.decision` has exactly four values: `allow`, `deny`, `allow_with_obligations`,
`not_evaluated`. There is no implicit allow. `outcome.status` has exactly three, and
`unknown` is a first-class value that is never quietly turned into `failed`.

Two fields deserve a note because they are the ones that catch what logs miss.
`action.tool_digest` is the hash of the tool definition as it was presented to the agent,
which is how tool substitution becomes visible after the fact. `action.params_hash` is
the digest of the canonical form of the parameters, computed in the recorder's own
process: no part of this format transmits parameter content, and an implementation that
carries parameters is not implementing this format.

A JSON Schema for the above is published at `schema/receipt-v1.schema.json`, and a
machine-readable field registry at `schema/field-registry.json`. Both are versioned in
this repository and tagged with the format version, and a test fails the build if one
declares a field the other does not.

The schema requires three members and no more, and it cannot require the signature: the
signature is detached, so the document the schema validates is the document that is about
to be signed, and a schema demanding a member that cannot be there yet could never validate
it. One consequence has to be said plainly rather than left for a reader to discover. A
receipt with no `signature` is a valid `receipt/v1` document, nothing attributes it to
anybody, and no later step can repair that: whoever wrote it cannot sign it afterwards
without changing the bytes that were recorded. The same holds for `prev_hash`, without
which nothing links the record to the one before it.

So schema validity is the weakest of three statements that can be made about a receipt, and
only the strongest is evidence:

| Statement | What it means |
| --- | --- |
| Schema-valid | The document has the right shape. It may carry nothing that any reader can check. |
| Complete | It also carries `tenant_id`, `sequence`, `prev_hash` and `signature`, so a reader has something to check. |
| Verified | A reader checked them, against a trust root it did not get from the same party. |

A service that receives receipts may accept an incomplete one, and ours does, because a
record arriving unsigned is itself worth keeping. What no implementation may do is report
such a document as having passed. A reader that reports the absence of a signature without
failing the record leaves a script no way to tell a checked receipt from an unattributable
one.

Every leaf this schema declares has an entry in the registry, except the members of array
items and of anything whose shape comes from a reference, which are represented by the
field that holds them. Every entry carries `does_not_assert`, the limit of that field:
what a reader must not conclude from it. Every field has one, so a missing statement is an
omission rather than a field without limits.

## 3. Canonical form

The canonical form is RFC 8785, the JSON Canonicalisation Scheme, over the receipt with
the detached members removed.

The detached members are `signature` and `anchor`, in that order of appearance. They are
removed because both are written after the bytes they would otherwise cover: a signature
cannot cover itself, and an anchor is produced minutes later by a different component.

Every other member is inside the canonical form, including members this version does not
define. An extension is signed whether or not the reader understands it.

Three rules carry RFC 8785, and each one has a way of going wrong:

- **Member order.** Object members are sorted by the UTF-16 code units of their names.
  Not by UTF-8 bytes, which order characters above U+FFFF differently, and not by a
  language's default string comparison where that is locale-aware. The published vectors
  include this case.
- **Strings.** The shortest legal escape. `\"` and `\\`, the five shortcuts `\b`, `\t`,
  `\n`, `\f`, `\r`, and `\u00xx` in lower-case hex for the remaining control characters.
  Nothing else is escaped. No Unicode normalisation is performed: a recorder that writes
  a decomposed string and one that writes a composed string have written different
  records, and the format does not hide that.
- **Numbers.** The ECMAScript `Number::toString` form, which RFC 8785 points at. Integers
  print as integers, `1.0` prints as `1`, `-0` prints as `0`, and the exponential form
  appears only at and beyond 1e21 and below 1e-7. A receipt carries integers only, so
  this rule matters for extensions rather than for the fields above.

Whitespace is insignificant and absent. The canonical form is UTF-8, with no byte order
mark.

## 4. Digest

The digest of a receipt is SHA-256 over the canonical bytes, written as `sha256:`
followed by 64 lower-case hexadecimal characters.

This one value does three jobs: it is what the signature is taken over, it is what the
next receipt carries as `prev_hash`, and it is the leaf that goes into the Merkle tree
when the batch is anchored. Documentation sometimes abbreviates a digest to
`sha256:9c1f...a37b`. A verifier must reject that form rather than accept it as a match.

## 5. Signature

Version 1 defines one algorithm and one encoding.

- `signature.alg` is `ecdsa-p256-sha256`: ECDSA on NIST P-256 over SHA-256 of the
  canonical bytes.
- `signature.canonicalization` is `jcs/rfc8785`.
- `signature.value` is the base64 encoding, standard alphabet with padding, of the raw
  64-byte r||s pair. DER is not accepted. One signature has one encoding, because two
  encodings of one signature become two digests of one receipt.
- `signature.key_id` names the tenant and the key epoch, in the form
  `<tenant_id>/<epoch>`, for example `ten_8f2c1a/2026-12`.

Keys rotate by epoch. Rotation does not invalidate earlier receipts: the trust root
publishes every epoch with its validity window, and a verifier checks that the receipt's
`issued_at` falls inside the window of the epoch that signed it.

Signing is deterministic in the reference implementation, following RFC 6979, which is
why the published vectors are byte-identical on every regeneration. Deterministic nonces
are recommended and not required: a verifier cannot tell the difference and must not try.

### `principal.email_hash`

`email_hash` is `sha256:` and the lower-case hex of HMAC-SHA256 over the address, under a
key the tenant holds:

```
email_hash = "sha256:" || hex(HMAC-SHA256(tenant_email_key, address))
```

The address is trimmed of surrounding whitespace, lower-cased, and normalised to
Unicode NFC. Nothing else is done to it: a plus tag is not stripped, a dot is not removed,
and a domain alias is not resolved, because two addresses that a mail provider happens to
treat alike are still two addresses to a reader.

`tenant_email_key` is at least 32 random bytes, generated per tenant, independent of the
signing key, and held only by the tenant. It does not rotate with the signing epoch: a
rotation would make the same person hash to two values and break the one thing the field
is for, which is joining that person's records together. The field is optional, and a
recorder with no key configured leaves it out. Leaving it out is correct; a bare digest of
an address is not, because an address is short enough to guess and a bare digest of one
can be reversed by trying candidates.

## 6. Chain

Receipts of one tenant form a hash chain. `sequence` is monotonic and
contiguous, and `prev_hash` is the digest of the receipt at `sequence - 1`. Both are
assigned atomically where the chain is assembled, so that a holder of any two receipts
can detect a gap or a fork without asking anyone.

The first receipt of a chain carries the genesis digest, which is 32 zero bytes and
cannot be the digest of any receipt:

```
sha256:0000000000000000000000000000000000000000000000000000000000000000
```

Verifying a segment means walking it in sequence order and checking three things at each
step: that the tenant is the same, that the sequence advances by exactly one, and that
`prev_hash` matches the digest of the receipt before it. A failure names the sequence
number where it happened, because that number is what somebody then goes looking for.

A segment proves its own internal consistency and nothing about its ends. Whether a chain
has been truncated at the tip is settled by the anchor, not by the chain.

## 7. Anchor

Receipts are anchored in batches. A batch is hashed into a Merkle tree, the root is put
into a signed checkpoint, and the checkpoint is countersigned by a witness. The
default batch is the earlier of one thousand receipts or sixty seconds.

Batches rather than individual entries, for two reasons. A public log is a public good
intended for software artefacts, and writing one entry per customer action would be both
discourteous and fragile. More importantly, a checkpoint carries a root, a sequence range
and a timestamp, and nothing else: no receipt content, no tenant identifier, no customer
name reaches the log.

Tree hashing follows RFC 6962, so an implementer has a published reference:

```
leaf(d)        = SHA-256(0x00 || d)      where d is the 32-byte receipt digest
node(l, r)     = SHA-256(0x01 || l || r)
```

Leaves are in sequence order. Where a level has an odd number of nodes, the last is
promoted unchanged to the next level.

The `anchor` member carries `checkpoint_id`, `log`, `entry_type`, `index`, `logged_at`
and `inclusion_proof`. `index` is the receipt's position in the log as a whole, while
`leaf_index` and `tree_size` are its position within the tree the checkpoint covers, so
the two are unrelated numbers and a small `leaf_index` beside a large `index` is correct.
`entry_type` names the entry format used when the checkpoint is mirrored to a public
transparency log, and does not change the leaf hashing above, which is always taken over
the receipt digest. It is present only where that mirroring has happened. A checkpoint
countersigned by a witness and not mirrored anywhere carries no `entry_type`, because a
value there would name a publication that has not taken place.

The proof carries `leaf_index`, `tree_size`, `root` and `path`,
where each step of the path is `{ "side": "left" | "right", "hash": "sha256:..." }` and
`side` says which side the sibling sits on.

A checkpoint is a JSON object with members `schema` (`checkpoint/v1`), `checkpoint_id`,
`log`, `root`, `tree_size`, `sequence_from`, `sequence_to`, `timestamp` and `signature`.
The signature covers the canonical form of the checkpoint with its own `signature` member
removed, by the same rules as section 3, and uses the same algorithm and encoding as
section 5.

A reader takes a checkpoint, and the log's public key, from the log, not from whoever
handed over the receipts. A checkpoint that arrives beside the receipts was chosen by
whoever assembled them, and a log key read from a trust root the tenant published is the
tenant's claim about whose key it is. Taking both from the log is what makes the check a
question the key holder cannot answer, which is the only reason the anchor exists.

What a witness is not is part of the format rather than a footnote to it, and the format
does not assume an honest one. A witness is a party the signing key holder does not
control; it is not for that reason independent, an outside party, or a public log, and a
checkpoint says a root was shown to that witness rather than shown to the world. The
witness Provaneo runs is ours, which is a limit a reader is owed plainly: a reader of one
of its checkpoints is trusting it not to have signed two histories under one log name.
[provaneo-witness](https://github.com/provaneo/provaneo-witness), under "What it is not",
is the whole of that limit, and a deployment whose only witness is its operator's own
should say so to whoever reads its receipts.

Where a checkpoint covers a receipt's sequence number and the copy of that receipt in
front of the reader carries no `anchor` member, that is a failure and not a receipt
awaiting its anchor. A receipt the log has covered cannot stop being covered, so the
absence is the finding. This verdict is reached only from a checkpoint whose own
signature verifies against a log key in the trust root. Sequence numbers run per tenant,
so a checkpoint issued by another log can cover the same numbers with nothing wrong
having happened, and a file claiming any range at all can be written by anyone. Where the
checkpoint cannot be authenticated, a verifier reports the receipt as not yet anchored
and says that a checkpoint was supplied which it could not check.

Inclusion is proved only when both halves hold: the path from the receipt digest reaches
the root, and the checkpoint carrying that root is signed by the log's published key.
Recomputing the root alone proves nothing, since the proof names the root it expects. A
verifier that has the proof but not the checkpoint says so rather than claiming inclusion.

## 8. Trust root

The trust root is the one document a verifier needs, and the only thing it ever fetches.
It is a cacheable JSON document naming the signing keys with their epochs and the logs in
use. It carries no signature of its own, and nothing in this specification produces or
checks one: a trust root is trusted because of where it was obtained, not because of
anything inside it. Obtaining it over a channel you trust is therefore the whole of its
security, and a verifier that fetches it from somewhere an attacker chose has already
lost, whatever the receipts say.

```json
{
  "schema": "trust-root/v1",
  "issued_at": "2026-12-23T00:00:00Z",
  "keys": [
    {
      "key_id": "ten_8f2c1a/2026-12",
      "tenant_id": "ten_8f2c1a",
      "alg": "ecdsa-p256-sha256",
      "not_before": "2026-12-01T00:00:00Z",
      "not_after": "2027-03-01T00:00:00Z",
      "public_key": { "kty": "EC", "crv": "P-256", "x": "...", "y": "..." }
    }
  ],
  "logs": [
    { "log": "...", "origin": "...", "alg": "ecdsa-p256-sha256", "public_key": { } }
  ]
}
```

A JSON Schema is published at `schema/trust-root-v1.schema.json`, and one for the
checkpoint of section 7 at `schema/checkpoint-v1.schema.json`. The published vectors are
validated against all three schemas in this repository's test suite, so a schema cannot
drift away from the documents it describes without something failing.

Public keys are JWKs, with `x` and `y` base64url without padding, as in RFC 7518.
Validity windows are half-open: `not_before` inclusive, `not_after` exclusive. Every
timestamp in a receipt, a checkpoint and a trust root is RFC 3339 in UTC and ends in `Z`,
which makes instants comparable as text. A timestamp with an offset is rejected rather
than converted, because the conversion is where a verifier acquires a timezone database
and stops being simple.

The `logs` array may carry more than one entry, so that a tenant running its own
witness is a trust root entry rather than a format change.

## 9. Verification

A verifier makes four checks, and reports each one separately:

| Check | What it establishes |
| --- | --- |
| canonical | The document is a `receipt/v1` object whose canonical bytes reproduce themselves. |
| signature | The record is the one the recorder issued, under a key valid at `issued_at`. |
| chain | The supplied segment is contiguous, or is broken at a named sequence number. |
| inclusion | The receipt was in the ledger no later than the checkpoint that covers it. |

Three rules govern the output.

First, a check that could not run says so. "Not checked" and "passed" are different
facts, and a reader is entitled to tell them apart at a glance. A single receipt with no
segment gives a chain check of "not checked", not a pass.

That rule has a limit, and the limit matters more than the rule. A check is "not checked"
when the reader lacks something the receipt may honestly not have with it: a segment, a
checkpoint. It is a failure when the receipt itself lacks what makes it evidence. A missing
signature is therefore a failure and not an absence of information, and so is a `sequence`
carried without a `prev_hash`, which claims a position in a chain and withholds the link
that would hold it there. In both cases a reader that merely reported the omission would
hand a script exit 0 for a record nobody can attribute to anyone.

Second, the output names only what was checked. It does not characterise the action. The
closing statement is part of the output rather than documentation about it:

```
This output states what was checked. It is not a statement that the
recorded action was correct, permitted or compliant.
```

Third, verification is offline. A verifier makes no network call. The trust root is a
file it is given. An implementation may offer to fetch a checkpoint, and must do so only
when asked explicitly.

## 10. Versioning

The format version is in `schema`. A minor version may add members and may add values to
an enumeration where the consumer's behaviour on an unrecognised value is defined. A
minor version never changes the meaning of an existing member and never changes the
canonical form, so every receipt ever written stays verifiable by every later verifier.

Removing a member, or changing what one means, requires `receipt/v2` and a published
migration. There is no deprecation by silence.

## 11. Conformance

An implementation conforms when it reproduces the published vectors in
`vectors/`, which cover canonicalisation edge cases, Unicode including the same text
composed and decomposed, number formatting, signature verification, a signature made with
a key belonging to another tenant, chain linkage, a chain with a gap, a chain edited after
issue, a `prev_hash` that is not a digest, and inclusion against a signed checkpoint. The vectors carry a published test key on purpose,
so that a third party can verify without being given anything.

Two implementations are published here, one in Rust and one in JavaScript, and both run
the same vectors. That is not redundancy: a canonical form with one implementation is a
convention, and the point of this format is that it outlives the company that wrote it.
