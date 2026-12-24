#!/bin/sh
# Runs inside the system under test: the published reader against this repository's own
# published vectors. $1 = the unpacked archive, $2 = the vectors directory.
set -u
kit=${1:-/kit}
vectors=${2:-/kit/vectors}
bin="$kit/provaneo"
failed=0
say() { echo "  $1 $2"; [ "$1" = "FAIL" ] && failed=1; return 0; }
echo "system: $( (. /etc/os-release 2>/dev/null; echo "${PRETTY_NAME:-unknown}") )"

if "$bin" --version >"$kit/version.txt" 2>&1; then
  say PASS "runs: $(cat "$kit/version.txt")"
else
  say FAIL "does not run: $(head -2 "$kit/version.txt" | tr '\n' ' ')"
  echo "exit 1 (nothing else can be tested)"; exit 1
fi

if "$bin" verify "$vectors/receipt/example-signed.json" \
     --trust-root "$vectors/trust-root.json" \
     --chain "$vectors/chain/segment.json" >"$kit/ok.txt" 2>&1; then
  if grep -q '^signature *valid' "$kit/ok.txt" && grep -q '^chain *contiguous' "$kit/ok.txt"; then
    say PASS "a sound receipt passes: signature valid, chain contiguous"
  else
    say FAIL "exit 0 without a valid signature and a contiguous chain"
  fi
else
  say FAIL "a sound receipt was rejected: $(tail -3 "$kit/ok.txt" | tr '\n' ' ')"
fi

# Each of these must fail, and fail for its own stated reason. A reader that rejects
# everything would pass a test that only counted exit codes.
for case in "receipt/example-edited.json:^signature *invalid:an edited receipt" \
            "receipt/example-bad-signature.json:^signature *invalid:a receipt signed with the wrong key"; do
  file=${case%%:*}; rest=${case#*:}; pattern=${rest%%:*}; what=${rest#*:}
  "$bin" verify "$vectors/$file" --trust-root "$vectors/trust-root.json" \
    --chain "$vectors/chain/segment.json" >"$kit/bad.txt" 2>&1
  code=$?
  if [ $code -eq 1 ] && grep -q "$pattern" "$kit/bad.txt"; then
    say PASS "$what is caught, exit 1"
  else
    say FAIL "$what was not caught the expected way (exit $code)"
  fi
done

if "$bin" digest "$vectors/receipt/example-signed.json" >"$kit/digest.txt" 2>&1 \
   && grep -q 'sha256:' "$kit/digest.txt"; then
  say PASS "digest: $(tr -d '\n' < "$kit/digest.txt" | cut -c1-26)..."
else
  say FAIL "digest failed: $(tail -2 "$kit/digest.txt" | tr '\n' ' ')"
fi

if "$bin" canonicalize "$vectors/receipt/example-signed.json" >"$kit/canonical.txt" 2>&1 \
   && [ -s "$kit/canonical.txt" ]; then
  say PASS "canonical form: $(wc -c < "$kit/canonical.txt" | tr -d ' ') bytes"
else
  say FAIL "canonicalize failed: $(tail -2 "$kit/canonical.txt" | tr '\n' ' ')"
fi

[ $failed -eq 0 ] && echo "ALL CHECKS PASSED" || echo "SOME CHECKS FAILED"
exit $failed
