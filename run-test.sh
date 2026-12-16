#!/bin/bash

set -eu

# Changes to vrc-get that are not on vpai-fork yet (see CLAUDE.md). Applied to the working tree, not committed.
for patch in vrc-get-patches/*.patch; do
  [ -e "$patch" ] || continue
  if git -C vrc-get apply --reverse --check "../$patch" 2>/dev/null; then
    continue # already applied
  fi
  git -C vrc-get apply "../$patch"
done

cargo build --release

time RUST_BACKTRACE=1 ./target/release/rust-to-cs-compiler --manifest-path=exstd/excore --crate-name=excore > dotnet/r2CsRuntime/Core/Generated.cs.tmp \
  && cat < dotnet/r2CsRuntime/Core/Generated.cs.tmp > dotnet/r2CsRuntime/Core/Generated.cs
rm dotnet/r2CsRuntime/Core/Generated.cs.tmp

time RUST_BACKTRACE=1 ./target/release/rust-to-cs-compiler --manifest-path=exstd/exalloc --crate-name=exalloc > dotnet/r2CsRuntime/Alloc/Generated.cs.tmp \
  && cat < dotnet/r2CsRuntime/Alloc/Generated.cs.tmp > dotnet/r2CsRuntime/Alloc/Generated.cs
rm dotnet/r2CsRuntime/Alloc/Generated.cs.tmp

time RUST_BACKTRACE=1 ./target/release/rust-to-cs-compiler --manifest-path=exstd/exstd --crate-name=exstd > dotnet/r2CsRuntime/Std/Generated.cs.tmp \
  && cat < dotnet/r2CsRuntime/Std/Generated.cs.tmp > dotnet/r2CsRuntime/Std/Generated.cs
rm dotnet/r2CsRuntime/Std/Generated.cs.tmp

time RUST_BACKTRACE=1 ./target/release/rust-to-cs-compiler --manifest-path=exstd/exindexmap --crate-name=exindexmap > dotnet/r2CsRuntime/Indexmap/Generated.cs.tmp \
  && cat < dotnet/r2CsRuntime/Indexmap/Generated.cs.tmp > dotnet/r2CsRuntime/Indexmap/Generated.cs
rm dotnet/r2CsRuntime/Indexmap/Generated.cs.tmp

# the fixture crates run by dotnet/r2CsFixture.Tests (see tests/run.rs)
mkdir -p dotnet/r2CsFixture.Tests/Generated
rm -f dotnet/r2CsFixture.Tests/Generated/*.cs
for fixture in tests/fixtures/run/*/; do
  name=$(basename "$fixture")
  ./target/release/rust-to-cs-compiler --manifest-path="$fixture/Cargo.toml" --crate-name="$name" \
    > "dotnet/r2CsFixture.Tests/Generated/$name.cs" 2> "dotnet/r2CsFixture.Tests/Generated/$name.log" \
    || { cat "dotnet/r2CsFixture.Tests/Generated/$name.log"; exit 1; }
done

time RUST_BACKTRACE=1 ./target/release/rust-to-cs-compiler \
  --manifest-path="./vrc-get/vrc-get-vpm/Cargo.toml" \
  --crate-name="vrc_get_vpm" \
  > dotnet/r2CsNative/Out.cs.tmp \
  && cat < dotnet/r2CsNative/Out.cs.tmp > dotnet/r2CsNative/Out.cs \
&& git diff --no-index -R dotnet/r2CsNative/Out.cs dotnet/r2CsNative/Out.bak.cs -U10
