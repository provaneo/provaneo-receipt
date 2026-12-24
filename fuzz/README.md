# Fuzzing

Two targets, both aimed at the code a stranger's bytes reach first.

| Target | What it asserts |
| --- | --- |
| `canonical_form` | Canonicalising any JSON value finishes, and doing it twice gives the same bytes. |
| `receipt_parsing` | Parsing any UTF-8 gives a receipt or an error, never a panic, and every accessor, the body, the canonical form and the digest survive whatever parsed. |

A panic in either is a reader that dies on a file instead of reporting on it. The
second property of `canonical_form` matters as much: two readers that disagree about
a digest announce nothing, where a crash at least announces itself.

Run one locally, with a nightly compiler and `cargo install cargo-fuzz`:

```
cargo +nightly fuzz run canonical_form -- -max_total_time=60
```

CI runs both for a minute each on every push and pull request. That is not a thorough
search, and it is not meant to be: it is a minute that stands between a regression and
the main branch. Run one for an hour when the parsing or the canonical form changes.

## Regressions

`regressions/<target>/` holds every input that has ever made a target fail. Each run
replays all of them before it searches for anything new, so a fault that is fixed stays
fixed. When a target fails, the input is in `artifacts/<target>/` and belongs in
`regressions/<target>/` in the same commit as the fix, with a word in the commit message
about what it did.
