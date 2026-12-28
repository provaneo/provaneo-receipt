#!/usr/bin/env bash
# Build the verifier for a browser.
#
# Output: crates/receipt-wasm/pkg, holding a plain ES module and the WebAssembly beside
# it. Nothing imports it through a bundler plugin and nothing needs a Node step to use
# it: a page imports the module, the module loads the WebAssembly file next to itself.
#
# Needs: the wasm32 target (rustup target add wasm32-unknown-unknown) and wasm-bindgen
# at the version crates/receipt-wasm/Cargo.lock resolves wasm-bindgen to, which is
# checked below, because a mismatch between the two is a runtime fault in a page rather
# than a build error here.
set -euo pipefail

cd "$(dirname "$0")/../.."

crate_version=$(cargo metadata --format-version 1 --locked \
  | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="wasm-bindgen"))')
tool_version=$(wasm-bindgen --version | awk '{print $2}')
if [ "$crate_version" != "$tool_version" ]; then
  echo "wasm-bindgen: the crate is $crate_version and the tool is $tool_version." >&2
  echo "Install the matching tool: cargo install wasm-bindgen-cli --version $crate_version" >&2
  exit 1
fi

cargo build --profile wasm-release -p receipt-wasm --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir crates/receipt-wasm/pkg \
  target/wasm32-unknown-unknown/wasm-release/receipt_wasm.wasm

wasm=crates/receipt-wasm/pkg/receipt_wasm_bg.wasm

# Optional, and the module works without it: wasm-opt reads the whole module at once and
# removes what the compiler could not see was unreachable, then takes the symbol names
# out. Roughly two fifths of the file. When it is absent the build says so rather than
# quietly shipping a larger module than the size written down.
if command -v wasm-opt > /dev/null; then
  wasm-opt -Oz --strip-debug --strip-producers "$wasm" -o "$wasm.opt"
  mv "$wasm.opt" "$wasm"
else
  echo "wasm-opt is not installed, so this module is larger than the size in the notes." >&2
fi

js=crates/receipt-wasm/pkg/receipt_wasm.js
# Per file, because that is how a server sends them. One figure for the two concatenated
# and gzipped together is a number nothing produces, and it reads as authoritative because
# it is precise.
for file in "$wasm" "$js"; do
  printf '%s bytes, %s gzipped  %s\n' \
    "$(wc -c < "$file")" "$(gzip -9 -c "$file" | wc -c)" "$file"
done
