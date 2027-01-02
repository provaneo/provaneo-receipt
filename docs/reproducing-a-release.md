# Reproducing a release

A signature says these bytes came from us. It does not say what is in them. The way to
answer that for yourself is to build the same source and get the same bytes, and this
page is the method, with the digests to compare against.

The claim is narrow on purpose, and the limits are stated below rather than left for you
to discover.

## What is claimed, download by download

There are four downloads and the answer is not the same for all of them. It was measured
for each rather than stated for the set, and two of the four have not been measured at
all.

**`provaneo-vX.Y.Z-linux-x86_64.tar.gz` — no published download rebuilds to the same
bytes, so nothing is claimed for it today.** For the current release, v0.1.13, the binary
in that archive is `56d9dbaf…` and rebuilding it from the tag gives `678ec976…`. The
reason is that the release and the check that compares it were built on different Ubuntu
images, which changes the C toolchain that links the musl target and so changes the
bytes.

The method below is published all the same, because it is how you check us and because
it is what we are working to. Build from the tag, with the toolchain pinned in
`rust-toolchain.toml` and the flags below, and where you build it does not matter: two
rebuilds at different directories on two machines do agree with each other. What they do
not yet do is agree with the file on the releases page. This paragraph changes on the day
a published download has been rebuilt and matched, and not before.

**`provaneo-vX.Y.Z-windows-x86_64.zip` — nothing is claimed. It does not reproduce, and
here is exactly why.** Two builds of one commit, measured on 24 December 2026, differed
in **twenty bytes**: the four-byte `TimeDateStamp` in the PE header at offset 256 held
`1798130889` in one and `1798130900` in the other, eleven seconds apart, and the
remaining sixteen are the debug directory's signature. That is the linker recording when
it ran. It says nothing about the source and we cannot remove it from here. The
comparison still runs on every release and reports, so if that ever changes we will see
it; until then this page claims nothing for the Windows download, and you should not
read the Linux claim as covering it.

**`provaneo-vX.Y.Z-linux-arm64.tar.gz` and `provaneo-vX.Y.Z-windows-arm64.zip` — nothing
is claimed for either, because nothing has been measured for either.** These two archives
were added after the measurements above were taken. No rebuild of either has been
compared with a published download, and the rebuild comparison in
`.github/workflows/reproducible.yml` does not cover them. Do not read the x86_64
paragraphs as covering the arm64 archive beside them: the Linux claim is about the Linux
x86_64 download and the Windows paragraph is about the Windows x86_64 download, and
neither says anything about an arm64 file. This paragraph changes when somebody measures
them, and not before.

## Also not claimed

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
- **`--target x86_64-unknown-linux-musl`** is what the x86_64 Linux release ships: one
  Linux binary that carries its own C library and starts on Alpine as well as on glibc
  systems. The arm64 Linux archive is built the same way against
  `aarch64-unknown-linux-musl`, and the method above will rebuild it if you substitute
  that triple throughout — but see above: nothing has been measured for it, so a digest
  that matches or differs proves nothing either way yet.
- **The two `--remap-path-prefix` flags are part of the digest.** Measured on
  24 December 2026 at one commit: with them the binary is `cad1ba7d…`, without them
  `30236b6c…`, and with cargo's `trim-paths` instead of them `d16060c3…`. Three methods,
  three different binaries, all reproducible in themselves. You must pass these flags,
  exactly as written, to land on ours. They also keep a builder's home directory out of
  the binary: without them the same build carries seven mentions of `/home/runner`.

  They cannot live in `.cargo/config.toml` where a clone would carry them for you,
  because they name `$HOME` and `$PWD` and cargo's configuration expands neither.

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
