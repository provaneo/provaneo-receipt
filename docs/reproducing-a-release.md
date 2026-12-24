# Reproducing a release

A signature says these bytes came from us. It does not say what is in them. The way to
answer that for yourself is to build the same source and get the same bytes, and this
page is the method, with the digests to compare against.

The claim is narrow on purpose, and the limits are stated below rather than left for you
to discover.

## What is claimed

**The Linux binary.** Built from the tag, with the toolchain pinned in
`rust-toolchain.toml` and the flags below, it is byte for byte the binary inside
`provaneo-vX.Y.Z-linux-x86_64.tar.gz`. Where you build it does not matter.

Every release run builds the source twice more, on two machines at two different
directories, and fails if those two binaries differ. So the claim is checked as each
release is made rather than when somebody thinks to ask.

## What is not claimed

- **Windows.** The same comparison runs for the Windows binary, but it reports and does
  not yet fail: it has not been watched holding over time, and a claim nobody has tested
  is not a claim. When it has, this page will say so.
- **Any release before the toolchain was pinned**, which includes v0.1.12 and everything
  earlier. They were built with whatever `stable` meant on the day. One run on
  24 December 2026 upgraded the toolchain *mid-run*, 1.100.1 to 1.101.0, and both halves
  happened to land on the same version; an hour earlier they would not have, and nothing
  would have said so. That is why the version is now written down.
- **The archive files**, as a claim, although they are built to be comparable: entries
  sorted, every timestamp taken from the commit rather than the clock, owners dropped,
  and gzip told to record neither name nor time. Compare the binary first; it is the
  thing you are trusting.

## The method

You need the toolchain named in `rust-toolchain.toml` at the tag you are checking.
`rustup` will install it for you from that file. Then:

```
git clone https://github.com/provaneo/provaneo-receipt
cd provaneo-receipt
git checkout vX.Y.Z

RUSTFLAGS="--remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$PWD=/src" \
  cargo build --release --locked -p receipt-cli --target x86_64-unknown-linux-musl

sha256sum target/x86_64-unknown-linux-musl/release/provaneo
```

Then compare that digest with the binary from the release:

```
tar -xzf provaneo-vX.Y.Z-linux-x86_64.tar.gz
sha256sum provaneo-vX.Y.Z-linux-x86_64/provaneo
```

Three parts of that are not decoration:

- **`--locked`** builds the dependency versions in `Cargo.lock` rather than resolving
  fresh ones. Without it you are building something else.
- **`--target x86_64-unknown-linux-musl`** is what the release ships: one Linux binary
  that carries its own C library and starts on Alpine as well as on glibc systems.
- **The two `--remap-path-prefix` flags are part of the digest.** Measured on
  24 December 2026 at one commit: with them the binary is `cad1ba7d…`, without them
  `30236b6c…`. They keep a builder's home directory and working path out of the binary,
  and you must pass them to land on our bytes.

## Where to build, and why we do not care

The recorder, our other product, requires a fixed build directory to reproduce, because
something in its dependency tree writes its own build directory into generated code. If
you have read their method and expected the same requirement here, this is the
difference and it is a difference in dependencies rather than in care.

Nothing in this tree does that, and it was measured rather than assumed: two builds at
different directories with **no** path remapping at all still produced identical bytes
(`30236b6c…` both). So you may build wherever you like. If a dependency of that kind
ever arrives, the comparison in `.github/workflows/reproducible.yml` is what will notice,
and this page will change.

## If your digest differs

Check, in this order:

1. `rustc --version` against `rust-toolchain.toml` at that tag. A different compiler is
   the usual answer.
2. That you passed both remap flags, exactly as written.
3. That you passed `--locked`, and that `Cargo.lock` is the one from the tag.
4. That you built the musl target and compared against the Linux archive.

If all four match and the digests still differ, that is worth reporting as a fault:
open an issue with your `rustc --version`, your command line and your digest. A
reproducibility claim that cannot be falsified by a stranger is not worth making.
