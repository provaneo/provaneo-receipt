// receipt/v1, in JavaScript. The second implementation, which exists so that the
// canonical form has two independent readers that agree byte for byte on the published
// vectors. No dependencies: Node 20 or newer, or any browser with WebCrypto.
//
// JavaScript gets two of the three hard parts for free. Sorting strings compares UTF-16
// code units, which is what RFC 8785 asks for, and String(number) is the number format
// the RFC points at. Only the string escaping has to be written out.

const DETACHED = ["signature", "anchor"];
export const SCHEMA = "receipt/v1";
export const ALG = "ecdsa-p256-sha256";
export const CANONICALIZATION = "jcs/rfc8785";
export const GENESIS =
  "sha256:0000000000000000000000000000000000000000000000000000000000000000";

const ESCAPES = { 0x08: "\\b", 0x09: "\\t", 0x0a: "\\n", 0x0c: "\\f", 0x0d: "\\r" };

function jcsString(s) {
  let out = '"';
  for (const ch of s) {
    const code = ch.codePointAt(0);
    if (ch === '"') out += '\\"';
    else if (ch === "\\") out += "\\\\";
    else if (ESCAPES[code]) out += ESCAPES[code];
    else if (code < 0x20) out += "\\u" + code.toString(16).padStart(4, "0");
    else out += ch;
  }
  return out + '"';
}

export function canonicalize(value) {
  if (value === null || typeof value !== "object") {
    if (typeof value === "number" && !Number.isFinite(value)) {
      throw new Error(`not a finite number: ${value}`);
    }
    return typeof value === "string" ? jcsString(value) : String(value);
  }
  if (Array.isArray(value)) return "[" + value.map(canonicalize).join(",") + "]";
  const keys = Object.keys(value).sort(); // UTF-16 code unit order
  return "{" + keys.map((k) => jcsString(k) + ":" + canonicalize(value[k])).join(",") + "}";
}

/** The receipt without the members written after the bytes they would cover. */
export function body(receipt) {
  const out = { ...receipt };
  for (const key of DETACHED) delete out[key];
  return out;
}

const hex = (buffer) =>
  [...new Uint8Array(buffer)].map((b) => b.toString(16).padStart(2, "0")).join("");

export async function sha256(bytes) {
  return new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
}

export async function digest(receipt) {
  const bytes = new TextEncoder().encode(canonicalize(body(receipt)));
  return "sha256:" + hex(await sha256(bytes));
}

export function parseDigest(s) {
  const m = /^sha256:([0-9a-f]{64})$/.exec(s ?? "");
  if (!m) throw new Error(`digest is not sha256 and 64 hex characters: ${s}`);
  return Uint8Array.from(m[1].match(/../g).map((b) => parseInt(b, 16)));
}

const b64 = (s) => Uint8Array.from(atob(s), (c) => c.charCodeAt(0));

export async function verifySignature(receipt, jwk) {
  const sig = receipt.signature;
  if (!sig) {
    return {
      state: "failed",
      verdict: "absent",
      note: "the receipt carries no signature member, so nothing attributes it to anyone and no reader can ever establish who wrote it",
    };
  }
  if (sig.alg !== ALG) return { state: "failed", verdict: "unsupported", note: sig.alg };
  if (sig.canonicalization !== CANONICALIZATION) {
    return { state: "failed", verdict: "unsupported", note: sig.canonicalization };
  }
  const raw = b64(sig.value);
  if (raw.length !== 64) {
    return { state: "failed", verdict: "invalid", note: `${raw.length} bytes, not 64` };
  }
  const key = await crypto.subtle.importKey(
    "jwk",
    { kty: jwk.kty, crv: jwk.crv, x: jwk.x, y: jwk.y, ext: true },
    { name: "ECDSA", namedCurve: "P-256" },
    false,
    ["verify"],
  );
  const bytes = new TextEncoder().encode(canonicalize(body(receipt)));
  const ok = await crypto.subtle.verify({ name: "ECDSA", hash: "SHA-256" }, key, raw, bytes);
  return ok
    ? { state: "ok", verdict: "valid", note: `${sig.alg}, key ${sig.key_id}` }
    : { state: "failed", verdict: "invalid", note: "does not check out against this key" };
}

/**
 * Walks a segment in sequence order and reports the first break. Passing the receipt as
 * well also searches the segment for it by digest, so that an edited copy, which keeps its
 * identifier, is reported as differing rather than as present.
 */
// `sequence` and `prev_hash` are one claim in two halves: a place in a chain, and the link
// that holds it there. Section 6 of the specification gives every receipt both, the first one
// included, whose prev_hash is the genesis digest. A receipt carrying one without the other
// says it sits in a chain nobody can walk.
export function halfAChain(receipt) {
  const hasSequence = receipt.sequence !== undefined && receipt.sequence !== null;
  const hasPrev = typeof receipt.prev_hash === "string";
  if (hasSequence && !hasPrev) {
    return `the receipt claims sequence ${receipt.sequence} and carries no prev_hash, so nothing links it to the receipt before it`;
  }
  if (!hasSequence && hasPrev) {
    return "the receipt carries a prev_hash and no sequence, so there is no position for that link to hold";
  }
  // A link that cannot be a digest holds nothing. Section 4 rejects the abbreviated form
  // outright, and withholding the link by writing one is not a better position than
  // omitting the member, so it does not report better. Parsed here rather than only when a
  // segment is supplied, because otherwise a single receipt carrying gibberish reads as
  // "not checked".
  if (hasSequence && hasPrev) {
    try {
      parseDigest(receipt.prev_hash);
    } catch (e) {
      return `the receipt claims sequence ${receipt.sequence} and its prev_hash is not a digest, so nothing links it to the receipt before it: ${e.message}`;
    }
  }
  return null;
}

export async function verifyChain(segment, receipt) {
  const half = receipt ? halfAChain(receipt) : null;
  if (half) {
    return { state: "failed", verdict: "incomplete", note: half };
  }
  if (!segment || segment.length < 2) {
    return { state: "not_checked", verdict: "not checked" };
  }
  for (let i = 1; i < segment.length; i++) {
    const [a, b] = [segment[i - 1], segment[i]];
    if (b.sequence !== a.sequence + 1) {
      return {
        state: "failed",
        verdict: "broken",
        note: `sequence jumps from ${a.sequence} to ${b.sequence}`,
      };
    }
    if (b.prev_hash !== (await digest(a))) {
      return { state: "failed", verdict: "broken", note: `prev_hash at ${b.sequence}` };
    }
  }
  if (receipt) {
    const want = await digest(receipt);
    const digests = await Promise.all(segment.map(digest));
    if (!digests.includes(want)) {
      const named = segment.some((r) => r.receipt_id === receipt.receipt_id);
      return named
        ? { state: "failed", verdict: "differs", note: "changed after it was issued" }
        : { state: "failed", verdict: "not in segment", note: "" };
    }
  }
  return {
    state: "ok",
    verdict: "contiguous",
    note: `${segment.length} receipts, ${segment[0].sequence} to ${segment.at(-1).sequence}`,
  };
}

// RFC 6962 hashing: a zero byte in front of a leaf, a one byte in front of a node.
async function leafHash(receiptDigest) {
  return sha256(Uint8Array.from([0x00, ...receiptDigest]));
}
async function nodeHash(left, right) {
  return sha256(Uint8Array.from([0x01, ...left, ...right]));
}

// The sides a proof must carry for this leaf in a tree of this size. It mirrors the Rust
// port's walk: pairs are hashed, a lone node at the end of a level is promoted unchanged
// and contributes no step, and a node's own position decides which side its sibling sits
// on. The sequence differs for every leaf, so it pins a position rather than a depth.
export function sidesExpected(leafIndex, treeSize) {
  if (!Number.isInteger(leafIndex) || !Number.isInteger(treeSize)) return null;
  if (treeSize < 1 || leafIndex < 0 || leafIndex >= treeSize) return null;
  let i = leafIndex;
  let n = treeSize;
  const sides = [];
  while (n > 1) {
    if ((i ^ 1) < n) sides.push(i % 2 === 0 ? "right" : "left");
    n = Math.ceil(n / 2);
    i = Math.floor(i / 2);
  }
  return sides;
}

// Whether the proof's own numbers can describe the path it carries. The root check never
// reads leaf_index or tree_size, so without this a receipt can fold to the right root
// while stating a position it does not hold, and a reader is shown that position beside
// the word proved.
export function positionIsConsistent(proof) {
  const place = `${proof.leaf_index} of ${proof.tree_size}`;
  const expected = sidesExpected(proof.leaf_index, proof.tree_size);
  if (expected === null) return `the proof places the record at ${place}, which is not a position in that tree`;
  const path = proof.path ?? [];
  if (expected.length !== path.length) {
    return `the proof carries ${path.length} steps, and a path to ${place} has ${expected.length}`;
  }
  for (let k = 0; k < expected.length; k += 1) {
    if (path[k].side !== expected[k]) return `the proof folds in an order no path to ${place} takes`;
  }
  return null;
}

export async function rootFromProof(receiptDigest, proof) {
  let node = await leafHash(receiptDigest);
  for (const step of proof.path) {
    const sibling = parseDigest(step.hash);
    if (step.side === "left") node = await nodeHash(sibling, node);
    else if (step.side === "right") node = await nodeHash(node, sibling);
    else throw new Error(`proof step side is neither left nor right: ${step.side}`);
  }
  return "sha256:" + hex(node);
}

async function checkpointSigned(checkpoint, logKey) {
  if (!logKey) return false;
  const { signature, ...signed } = checkpoint;
  if (!signature || typeof signature.value !== "string") return false;
  const key = await crypto.subtle.importKey(
    "jwk",
    { kty: logKey.kty, crv: logKey.crv, x: logKey.x, y: logKey.y, ext: true },
    { name: "ECDSA", namedCurve: "P-256" },
    false,
    ["verify"],
  );
  return crypto.subtle.verify(
    { name: "ECDSA", hash: "SHA-256" },
    key,
    b64(signature.value),
    new TextEncoder().encode(canonicalize(signed)),
  );
}

export async function verifyInclusion(receipt, checkpoint, logKey) {
  const a = receipt.anchor;
  if (!a) {
    // A checkpoint that covers this receipt's position, beside a copy carrying no
    // anchor, is a copy with its anchor taken off. A receipt the log has covered cannot
    // stop being covered, so this is a failure and not a receipt awaiting its anchor.
    if (
      checkpoint &&
      typeof receipt.sequence === "number" &&
      checkpoint.sequence_from <= receipt.sequence &&
      receipt.sequence <= checkpoint.sequence_to
    ) {
      // This verdict accuses somebody, so it is only reached from a checkpoint that has
      // been authenticated. Sequence numbers run per tenant, so a checkpoint from another
      // log can cover the same numbers innocently, and anyone can write a file claiming
      // any range. Where the signature cannot be checked, the weaker true thing is said.
      if (await checkpointSigned(checkpoint, logKey)) {
        return {
          state: "failed",
          verdict: "anchor removed",
          note: `checkpoint ${checkpoint.checkpoint_id} covers sequence ${receipt.sequence}`,
        };
      }
      return {
        state: "not_checked",
        verdict: "not yet anchored",
        note: "a checkpoint was supplied claiming to cover this sequence, and its own signature could not be checked",
      };
    }
    return { state: "not_checked", verdict: "not yet anchored" };
  }
  if (!a.inclusion_proof) return { state: "not_checked", verdict: "no proof" };
  const misplaced = positionIsConsistent(a.inclusion_proof);
  if (misplaced) return { state: "failed", verdict: "not proved", note: misplaced };
  const reached = await rootFromProof(parseDigest(await digest(receipt)), a.inclusion_proof);
  if (reached !== a.inclusion_proof.root) {
    return { state: "failed", verdict: "not proved", note: "the path does not reach the root" };
  }
  if (!checkpoint) return { state: "not_checked", verdict: "root recomputed" };
  if (checkpoint.root !== a.inclusion_proof.root) {
    return { state: "failed", verdict: "not proved", note: "the checkpoint names another root" };
  }
  if (!logKey) return { state: "not_checked", verdict: "root recomputed", note: "no log key" };
  const ok = await checkpointSigned(checkpoint, logKey);
  return ok
    ? { state: "ok", verdict: "proved", note: `checkpoint ${checkpoint.checkpoint_id}` }
    : { state: "failed", verdict: "not proved", note: "checkpoint signature" };
}
