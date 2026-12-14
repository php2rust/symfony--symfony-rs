#!/usr/bin/env bash
# Regenerates crates/icu-transliterator/data/ (the CLDR transform rules
# ICU4X compiles, as JSON lines, and ids.tsv) with scripts/icu-data.
#
# Sources (sparse git clones into the ignored oracle/out/icu-src):
# - CLDR 49.0.0's cldr-json (cldr-transforms, cldr-core): the first CLDR
#   whose rules ICU4X 2.3's generator compiles completely (cldr-json has
#   transforms from 46.0.0; 46's Han-Latin fails to compile);
# - Unicode 15.0's character database (unicode-org/unicodetools
#   data/ucd/15.0.0, data/emoji/15.0): the Unicode version of the oracle's
#   ICU 72, for the property sets in the rules.
#
#   bash scripts/icu-data.sh
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
src="$root/oracle/out/icu-src"
mkdir -p "$src"

if [ ! -d "$src/cldr-json/.git" ]; then
    git clone -q --depth 1 --branch 49.0.0 --filter=blob:none --sparse \
        https://github.com/unicode-org/cldr-json.git "$src/cldr-json"
    git -C "$src/cldr-json" sparse-checkout set cldr-json/cldr-transforms cldr-json/cldr-core
fi
if [ ! -d "$src/unicodetools/.git" ]; then
    git clone -q --depth 1 --filter=blob:none --sparse \
        https://github.com/unicode-org/unicodetools.git "$src/unicodetools"
    git -C "$src/unicodetools" sparse-checkout set unicodetools/data/ucd/15.0.0 unicodetools/data/emoji/15.0
fi
rscd="$src/rscd-15.0"
if [ ! -d "$rscd" ]; then
    mkdir -p "$rscd"
    cp -r "$src/unicodetools/unicodetools/data/ucd/15.0.0" "$rscd/ucd"
    cp -r "$src/unicodetools/unicodetools/data/emoji/15.0" "$rscd/emoji"
fi

cp "$src/cldr-json/LICENSE" "$root/crates/icu-transliterator/data/LICENSE"
CARGO_TARGET_DIR="$src/target" cargo run --quiet --release --manifest-path "$root/scripts/icu-data/Cargo.toml" -- \
    "$src/cldr-json/cldr-json" "$rscd" "$root/crates/icu-transliterator/data"
