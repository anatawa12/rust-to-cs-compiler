#!/bin/bash

set -eu

# Changes to vrc-get that are not on vpai-fork yet (see CLAUDE.md). Applied to the working tree, not committed.
# A later patch may change the same lines as an earlier one, so only the last applied one can be
# found (by applying it in reverse): the ones after it are applied.
patches=()
for patch in vrc-get-patches/*.patch; do
  [ -e "$patch" ] && patches+=("$patch")
done
applied=${#patches[@]}
while [ "$applied" -gt 0 ] && ! git -C vrc-get apply --reverse --check "../${patches[applied-1]}" 2>/dev/null; do
  applied=$((applied - 1))
done
for patch in "${patches[@]:applied}"; do
  git -C vrc-get apply "../$patch"
done

cargo build --release

# The options of the transpiler that are on by default; 0 turns one off (see CLAUDE.md). The
# runtime and the fixtures are transpiled the same way.
# - R2CS_SERDE_JSON: serde's input traits are fixed to the JSON reader of exstd/r2cs_json; with 0,
#   serde is transpiled generic over them, as the real one is (`--no-serde-json`).
# - R2CS_CS_LISTS: slices and `Vec` are the lists of C#, which cannot take a part of themselves;
#   with 0 they are the runtime's own (`--no-cs-lists`).
# - R2CS_INT_SIZES: `usize` and `isize` are C#'s `int`; with 0, `nuint` and `nint` (`--no-int-sizes`).
# - R2CS_DEFAULT_KEYS: the keys of maps and sets are compared by the equality of C# (paths as
#   strings); with 0, by the witnesses of Rust (`--no-default-keys`).
# - R2CS_CS_ENUMS: enums without fields are C# enums; with 0, classes (`--no-cs-enums`).
option_args=()
[ "${R2CS_SERDE_JSON:-1}" = 1 ] || option_args+=(--no-serde-json)
[ "${R2CS_CS_LISTS:-1}" = 1 ] || option_args+=(--no-cs-lists)
[ "${R2CS_INT_SIZES:-1}" = 1 ] || option_args+=(--no-int-sizes)
[ "${R2CS_DEFAULT_KEYS:-1}" = 1 ] || option_args+=(--no-default-keys)
[ "${R2CS_CS_ENUMS:-1}" = 1 ] || option_args+=(--no-cs-enums)
# tells the C# build (dotnet/Directory.Build.targets)
rm -f dotnet/r2CsRuntime/no-cs-enums.marker
[ "${R2CS_CS_ENUMS:-1}" = 1 ] || : > dotnet/r2CsRuntime/no-cs-enums.marker
rm -f dotnet/r2CsRuntime/no-cs-lists.marker
[ "${R2CS_CS_LISTS:-1}" = 1 ] || : > dotnet/r2CsRuntime/no-cs-lists.marker
rm -f dotnet/r2CsRuntime/no-int-sizes.marker
[ "${R2CS_INT_SIZES:-1}" = 1 ] || : > dotnet/r2CsRuntime/no-int-sizes.marker
rm -f dotnet/r2CsRuntime/no-default-keys.marker
[ "${R2CS_DEFAULT_KEYS:-1}" = 1 ] || : > dotnet/r2CsRuntime/no-default-keys.marker

# Transpiles a crate into $3. The transpiler exits with 1 when it reported unsupported constructs:
# the output is still written (the C# build fails at them), and this script exits with 1 at the
# end. Any other failure (a crash) keeps the previous output and stops here.
errors=0
transpile() {
  local status=0
  time RUST_BACKTRACE=1 ./target/release/rust-to-cs-compiler "${option_args[@]}" --manifest-path="$1" --crate-name="$2" > "$3.tmp" || status=$?
  case $status in
    0) ;;
    1) errors=1 ;;
    *) rm -f "$3.tmp"; echo "transpiling $2 failed with $status" >&2; exit "$status" ;;
  esac
  cat < "$3.tmp" > "$3"
  rm "$3.tmp"
}

transpile exstd/excore excore dotnet/r2CsRuntime/Core/Generated.cs
transpile exstd/exalloc exalloc dotnet/r2CsRuntime/Alloc/Generated.cs
transpile exstd/exstd exstd dotnet/r2CsRuntime/Std/Generated.cs
transpile exstd/exindexmap exindexmap dotnet/r2CsRuntime/Indexmap/Generated.cs
mkdir -p dotnet/r2CsRuntime/Url dotnet/r2CsRuntime/Uuid dotnet/r2CsRuntime/Tokio
transpile exstd/exurl exurl dotnet/r2CsRuntime/Url/Generated.cs
transpile exstd/exuuid exuuid dotnet/r2CsRuntime/Uuid/Generated.cs
transpile exstd/extokio extokio dotnet/r2CsRuntime/Tokio/Generated.cs
# the functions for the expansions of serde_derive, which are not transpiled with `--serde-json`
mkdir -p dotnet/r2CsRuntime/R2csSerde
if [ "${R2CS_SERDE_JSON:-1}" != 1 ]; then
  transpile exstd/r2cs_serde r2cs_serde dotnet/r2CsRuntime/R2csSerde/Generated.cs
else
  : > dotnet/r2CsRuntime/R2csSerde/Generated.cs
fi
# vrc-get-vpm and its dependencies are transpiled in vrc-get-ws, with the versions of vrc-get's lock
cp vrc-get/Cargo.lock vrc-get-ws/Cargo.lock
# the real serde_core (the traits and the impls of serde; the items the runtime cannot have are
# skipped in r2cs-attrs.toml)
transpile ./vrc-get-ws/Cargo.toml serde_core dotnet/r2CsRuntime/SerdeCore/Generated.cs
# the real serde_json (zmij and memchr, which it uses, are hand-written: Zmij/Zmij.cs,
# Memchr/Memchr.cs; its unsafe functions are in SerdeJson/Read.cs)
mkdir -p dotnet/r2CsRuntime/SerdeJson
transpile ./vrc-get-ws/Cargo.toml serde_json dotnet/r2CsRuntime/SerdeJson/Generated.cs
# the real serde (the facade, with the helpers of serde_derive's expansions), of the version
# vrc-get-vpm uses
transpile ./vrc-get-ws/Cargo.toml serde dotnet/r2CsRuntime/Serde/Generated.cs
# the JSON reader that serde reads with when its input traits are fixed (see above; an empty file
# tells the C# build that it is not, see dotnet/Directory.Build.targets)
mkdir -p dotnet/r2CsRuntime/R2csJson
if [ "${R2CS_SERDE_JSON:-1}" != 1 ]; then
  : > dotnet/r2CsRuntime/R2csJson/Generated.cs
else
  transpile ./vrc-get-ws/Cargo.toml r2cs_json dotnet/r2CsRuntime/R2csJson/Generated.cs
fi
# the real equivalent (indexmap's key lookup trait)
mkdir -p dotnet/r2CsRuntime/Equivalent
transpile ./vrc-get-ws/Cargo.toml equivalent dotnet/r2CsRuntime/Equivalent/Generated.cs
# the real serde-value (ordered-float and num-traits, which it uses, are hand-written:
# OrderedFloat/OrderedFloat.cs)
mkdir -p dotnet/r2CsRuntime/SerdeValue
transpile ./vrc-get-ws/Cargo.toml serde_value dotnet/r2CsRuntime/SerdeValue/Generated.cs
# the real serde_path_to_error (itoa, which it uses, is hand-written: Itoa/Itoa.cs)
mkdir -p dotnet/r2CsRuntime/SerdePathToError
transpile ./vrc-get-ws/Cargo.toml serde_path_to_error dotnet/r2CsRuntime/SerdePathToError/Generated.cs
# the real hex (`decode_to_slice` is hand-written: Hex/Hex.cs)
transpile ./vrc-get-ws/Cargo.toml hex dotnet/r2CsRuntime/Hex/Generated.cs

# the fixture crates run by dotnet/r2CsFixture.Tests (see tests/run.rs)
mkdir -p dotnet/r2CsFixture.Tests/Generated
rm -f dotnet/r2CsFixture.Tests/Generated/*.cs
for fixture in tests/fixtures/run/*/; do
  name=$(basename "$fixture")
  ./target/release/rust-to-cs-compiler "${option_args[@]}" --manifest-path="$fixture/Cargo.toml" --crate-name="$name" \
    > "dotnet/r2CsFixture.Tests/Generated/$name.cs" 2> "dotnet/r2CsFixture.Tests/Generated/$name.log" \
    || { cat "dotnet/r2CsFixture.Tests/Generated/$name.log"; exit 1; }
done

transpile ./vrc-get-ws/Cargo.toml vrc_get_vpm dotnet/r2CsNative/Out.cs
# vrc-get-vpm's HttpClient on System.Net.Http
mkdir -p dotnet/r2CsNative/NetHttp
transpile ./vrc-get-ws/Cargo.toml net_http dotnet/r2CsNative/NetHttp/Generated.cs
# VPAI's config and install flow (the C# side has the dialogs and Unity)
transpile ./vrc-get-ws/Cargo.toml vpai dotnet/Vpai/Generated.cs

# the changes from the last ./copy.sh (not a failure)
git diff --no-index -R dotnet/r2CsNative/Out.cs dotnet/r2CsNative/Out.bak.cs -U10 || true

exit "$errors"
