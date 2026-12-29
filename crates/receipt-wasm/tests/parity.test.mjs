// The browser build and the command line must give one answer.
//
// The browser build is a build target of the same verifier, not a second one, and this
// test is what holds that true: every case here runs the receipt through the published
// command-line reader and through the WebAssembly build, and the two reports have to be
// the same object, field for field, down to the words inside each verdict. A difference
// here is not a cosmetic difference; it means a receipt read in a page and the same
// receipt read at a terminal could be described differently, which is the one thing a
// record of what happened must never do.
//
// It lives here and not in js/, which holds the JavaScript port of the format and is run
// by a job that builds neither half: a glob over that folder swept this in and all
// thirteen cases failed for want of a binary nobody had asked it to build.
//
// Needs both halves built first:
//   cargo build --release -p receipt-cli
//   crates/receipt-wasm/build.sh
// Run with: node --test crates/receipt-wasm/tests/parity.test.mjs

import { test, before } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdtempSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { isAbsolute, join } from "node:path";
import { fileURLToPath } from "node:url";

const repo = fileURLToPath(new URL("../../..", import.meta.url));
const at = (p) => (isAbsolute(p) ? p : join(repo, p));
const text = (p) => readFileSync(at(p), "utf8");

const cli = process.env.PROVANEO_CLI ?? at("target/release/provaneo");
const pkg = at("crates/receipt-wasm/pkg/receipt_wasm.js");
const trustRootPath = "vectors/trust-root.json";

let Verifier;
let verifier;

before(async () => {
  for (const [what, path] of [["the reader", cli], ["the browser build", pkg]]) {
    assert.ok(existsSync(path), `${what} is not built: ${path} does not exist. See the header of this file.`);
  }
  // The web target loads its own WebAssembly from a URL in a browser. Here the bytes are
  // handed to it directly, which is also what a Worker does with an imported module.
  const wasm = await import(pkg);
  await wasm.default({
    module_or_path: readFileSync(at("crates/receipt-wasm/pkg/receipt_wasm_bg.wasm")),
  });
  Verifier = wasm.Verifier;
  verifier = new Verifier(text(trustRootPath));
});

/** The reader's own report, as it prints it. */
function fromCommandLine(receipt, { chain, checkpoint } = {}) {
  const args = ["verify", at(receipt), "--trust-root", at(trustRootPath), "--json"];
  if (chain) args.push("--chain", at(chain));
  if (checkpoint) args.push("--checkpoint", at(checkpoint));
  try {
    return { report: JSON.parse(execFileSync(cli, args, { encoding: "utf8" })), status: 0 };
  } catch (e) {
    // Exit 1 means a check failed, and the report is still on standard output.
    if (e.status === 1) return { report: JSON.parse(e.stdout), status: 1 };
    throw e;
  }
}

/** The same report, worked out in the build a browser loads. */
function fromBrowserBuild(receipt, { chain, checkpoint } = {}) {
  const report = verifier.verify(
    text(receipt),
    chain ? text(chain) : undefined,
    checkpoint ? text(checkpoint) : undefined,
  );
  return { report, status: report.passed ? 0 : 1 };
}

const cases = [
  ["the worked example, signature alone", "vectors/receipt/example-signed.json", {}],
  ["the worked example, with its chain", "vectors/receipt/example-signed.json",
    { chain: "vectors/chain/segment.json" }],
  ["the worked example, with its chain and checkpoint", "vectors/receipt/example-signed.json",
    { chain: "vectors/chain/segment.json", checkpoint: "vectors/anchor/checkpoint.json" }],
  ["a receipt edited after signing", "vectors/receipt/example-edited.json", {}],
  ["a signature that is not the signature", "vectors/receipt/example-bad-signature.json", {}],
  ["a key belonging to another tenant", "vectors/receipt/example-wrong-tenant.json", {}],
  ["a receipt in the wrong position", "vectors/receipt/example-wrong-position.json",
    { chain: "vectors/chain/segment.json" }],
  ["a chain with a receipt rewritten inside it", "vectors/receipt/example-signed.json",
    { chain: "vectors/chain/segment-tampered.json" }],
  ["a chain with a receipt missing from it", "vectors/receipt/example-signed.json",
    { chain: "vectors/chain/segment-gap.json" }],
  ["a receipt nothing attributes to anybody", "vectors/receipt/example-unsigned.json", {}],
  ["a checkpoint carrying a member no reader models", "vectors/receipt/example-signed.json",
    { checkpoint: "vectors/anchor/checkpoint-with-an-extra-member.json" }],
];

for (const [name, receipt, extras] of cases) {
  test(`one answer: ${name}`, () => {
    const reader = fromCommandLine(receipt, extras);
    const browser = fromBrowserBuild(receipt, extras);
    assert.deepEqual(browser.report, reader.report);
    assert.equal(browser.status, reader.status);
  });
}

test("the worked example passes in both, and the signature itself is what passed", () => {
  const { report, status } = fromBrowserBuild("vectors/receipt/example-signed.json", {});
  assert.equal(status, 0);
  assert.equal(report.passed, true);
  // Reading `passed` alone would also be satisfied by four checks that never ran.
  const signature = report.checks.find((c) => c.check === "signature");
  assert.equal(signature.state, "ok");
});

test("an altered copy is rejected by both, and for the same reason", () => {
  const altered = JSON.parse(text("vectors/receipt/example-signed.json"));
  altered.action.tool = "a tool nobody called";
  const path = join(mkdtempSync(join(tmpdir(), "receipt-parity-")), "altered.json");
  writeFileSync(path, JSON.stringify(altered));

  const reader = fromCommandLine(path, {});
  const browser = { report: verifier.verify(JSON.stringify(altered)) };

  assert.equal(reader.status, 1);
  assert.equal(reader.report.passed, false);
  assert.equal(browser.report.passed, false);
  assert.deepEqual(browser.report, reader.report);
  assert.equal(browser.report.checks.find((c) => c.check === "signature").state, "failed");
});

test("the digest of the canonical form is the same in both", () => {
  const receipt = "vectors/receipt/example-signed.json";
  const reader = execFileSync(cli, ["digest", at(receipt)], { encoding: "utf8" }).trim();
  assert.match(reader, /^sha256:[0-9a-f]{64}$/);
  return import(pkg).then((wasm) => {
    assert.equal(wasm.digest(text(receipt)), reader);
    assert.equal(wasm.canonicalize(text(receipt)),
      execFileSync(cli, ["canonicalize", at(receipt)], { encoding: "utf8" }).trimEnd());
  });
});

test("without a trust root there is no verdict, and the two refusals read differently", () => {
  assert.throws(() => new Verifier(""), /verify needs a trust root/);
  assert.throws(() => new Verifier("{ not a trust root"), /the trust root could not be read/);

  // The reader refuses the same case rather than reporting "not checked" on a signature.
  try {
    execFileSync(cli, ["verify", at("vectors/receipt/example-signed.json")], { encoding: "utf8" });
    assert.fail("the reader returned a verdict with no trust root");
  } catch (e) {
    assert.equal(e.status, 3);
    assert.match(e.stderr, /verify needs a trust root/);
  }
});
