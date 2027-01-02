// The same vectors the Rust suite runs, which is the point: two implementations, one
// canonical form. Run with: node --test js/
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  canonicalize, digest, verifyChain, verifyInclusion, verifySignature, GENESIS,
  halfAChain,
} from "./receipt.mjs";

const read = (p) => JSON.parse(readFileSync(new URL(`../vectors/${p}`, import.meta.url), "utf8"));
const trustRoot = read("trust-root.json");
const tenantKey = trustRoot.keys[0].public_key;
const logKey = trustRoot.logs[0].public_key;

test("canonical form matches the published vectors", () => {
  for (const c of read("canonical/vectors.json")) {
    assert.equal(canonicalize(c.input), c.canonical, c.name);
  }
});

test("digests match the published vectors", async () => {
  for (const c of read("canonical/vectors.json")) {
    const bytes = new TextEncoder().encode(c.canonical);
    const hash = [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))]
      .map((b) => b.toString(16).padStart(2, "0")).join("");
    assert.equal("sha256:" + hash, c.digest, c.name);
  }
});

test("the worked example verifies completely", async () => {
  const receipt = read("receipt/example-signed.json");
  const checkpoint = read("anchor/checkpoint.json");
  assert.equal((await verifySignature(receipt, tenantKey)).verdict, "valid");
  assert.equal((await verifyChain(read("chain/segment.json"))).verdict, "contiguous");
  assert.equal((await verifyInclusion(receipt, checkpoint, logKey)).verdict, "proved");
});

test("a changed signature is invalid", async () => {
  const bad = read("receipt/example-bad-signature.json");
  assert.equal((await verifySignature(bad, tenantKey)).verdict, "invalid");
});

test("an edited receipt breaks the chain", async () => {
  assert.equal((await verifyChain(read("chain/segment-tampered.json"))).verdict, "broken");
  assert.equal((await verifyChain(read("chain/segment-gap.json"))).verdict, "broken");
});

test("an edited copy does not pass as present in the segment", async () => {
  // The identifier survives an edit, so matching by identifier would call this present.
  const edited = read("receipt/example-edited.json");
  const chain = await verifyChain(read("chain/segment.json"), edited);
  assert.equal(chain.verdict, "differs");
  assert.equal((await verifySignature(edited, tenantKey)).verdict, "invalid");
});

test("the chain starts at the genesis digest", async () => {
  const segment = read("chain/segment.json");
  assert.equal(segment[0].prev_hash, GENESIS);
  for (let i = 1; i < segment.length; i++) {
    assert.equal(segment[i].prev_hash, await digest(segment[i - 1]));
  }
});

test("inclusion is not proved without the checkpoint", async () => {
  const result = await verifyInclusion(read("receipt/example-signed.json"), null, logKey);
  assert.equal(result.state, "not_checked");
});

// A copy of an anchored receipt with the anchor member taken off is the cheapest way to
// try to hide a rewrite, so the reader has to catch it. The verdict accuses somebody,
// which is why the two tests below exist in a pair: the guilty case, and the case where
// the same shape of file says nothing because its checkpoint cannot be authenticated.
test("an anchored receipt handed over without its anchor is caught", async () => {
  const { anchor, ...stripped } = read("receipt/example-signed.json");
  const result = await verifyInclusion(stripped, read("anchor/checkpoint.json"), logKey);
  assert.equal(result.verdict, "anchor removed");
  assert.equal(result.state, "failed");
});

test("an unauthenticated checkpoint cannot accuse an unanchored receipt", async () => {
  const { anchor, ...stripped } = read("receipt/example-signed.json");
  const checkpoint = read("anchor/checkpoint.json");

  // No key for the log: the reader has nothing to check the checkpoint against.
  const unchecked = await verifyInclusion(stripped, checkpoint, undefined);
  assert.equal(unchecked.verdict, "not yet anchored");
  assert.equal(unchecked.state, "not_checked");

  // A file claiming the same range, signed by nobody who holds the log's key.
  const forged = { ...checkpoint, root: "sha256:" + "11".repeat(32) };
  const claimed = await verifyInclusion(stripped, forged, logKey);
  assert.equal(claimed.verdict, "not yet anchored");
  assert.equal(claimed.state, "not_checked");
});

// Folding to the right root is not the same as holding the place the receipt claims.
// rootFromProof never reads leaf_index or tree_size, so the position is checked here or
// nowhere, and both readers must answer the published file the same way.
test("a proof that names a place it cannot hold is refused", async () => {
  const source = read("receipt/example-signed.json");

  // 9 of 5 is no position at all; leaf 4 is promoted and carries one step, not three;
  // leaf 0 sits at the same depth as leaf 2, so only the order of the fold separates them.
  for (const claimed of [9, 4, 0]) {
    const receipt = structuredClone(source);
    receipt.anchor.inclusion_proof.leaf_index = claimed;
    const result = await verifyInclusion(receipt, undefined, logKey);
    assert.equal(result.verdict, "not proved", `leaf_index ${claimed}`);
    assert.equal(result.state, "failed", `leaf_index ${claimed}`);
  }
});

test("the published wrong-position vector is refused", async () => {
  const result = await verifyInclusion(read("receipt/example-wrong-position.json"), undefined, logKey);
  assert.equal(result.verdict, "not proved");
  assert.equal(result.state, "failed");
});

// The schema cannot require a detached signature: the document it validates is the document
// being signed. So an unsigned receipt is schema-valid, and the reader is the only thing
// standing between that document and somebody treating it as evidence.
test("a receipt with no signature does not pass", async () => {
  const result = await verifySignature(read("receipt/example-unsigned.json"), undefined);
  assert.equal(result.verdict, "absent");
  assert.equal(result.state, "failed");
});

test("a position with no link to hold it is refused", async () => {
  const source = read("receipt/example-signed.json");

  for (const drop of ["prev_hash", "sequence"]) {
    const receipt = structuredClone(source);
    delete receipt[drop];
    assert.ok(halfAChain(receipt), `without ${drop} this should read as half a claim`);
    const result = await verifyChain(undefined, receipt);
    assert.equal(result.verdict, "incomplete", `without ${drop}`);
    assert.equal(result.state, "failed", `without ${drop}`);
  }

  assert.equal(halfAChain(source), null, "the published vector carries both halves");
});

// A link that cannot be a digest holds nothing, so it does not report better than no link
// at all. Both readers accepted this until it was checked: with no segment supplied the
// link was never parsed, so a receipt withholding it by writing the abbreviated form that
// section 4 rejects outright verified clean, while omitting the member failed.
test("a prev_hash that is not a digest is half a chain", async () => {
  const receipt = read("receipt/invalid/example-malformed-prev-hash.json");
  assert.equal(receipt.prev_hash, "sha256:9c1f...a37b", "the vector should carry the bad link");
  assert.ok(halfAChain(receipt), "a link that cannot be a digest should read as half a claim");
  const result = await verifyChain(undefined, receipt);
  assert.equal(result.verdict, "incomplete");
  assert.equal(result.state, "failed");
});

// The JavaScript reader has always kept the document and removed only the detached member,
// which is why it accepted this while the command line refused it. The vector exists so the
// two cannot drift apart again without a test saying so.
test("a checkpoint may carry a member this version does not model", async () => {
  const wider = read("anchor/checkpoint-with-an-extra-member.json");
  assert.ok(wider.witness_region, "the vector should carry the unmodelled member");
  const result = await verifyInclusion(read("receipt/example-signed.json"), wider, logKey);
  assert.equal(result.verdict, "proved");
  assert.equal(result.state, "ok");
});
