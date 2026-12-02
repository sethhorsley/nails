#!/usr/bin/env bash
# Installs the nails CLI from this checkout, then compiles the framework into
# the shared build directory (`nails setup`) so `nails new` only compiles the
# app itself.
#
#   script/install.sh
set -euo pipefail

repo="$(cd "$(dirname "$0")/.." && pwd)"
cargo install --path "$repo/crates/nails-cli"
"${CARGO_HOME:-$HOME/.cargo}/bin/nails" setup
