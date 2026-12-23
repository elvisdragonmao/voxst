#!/bin/sh
set -eu
cd "$(dirname "$0")"

bin=voxst
if [ "${1:-}" = server ]; then
    bin=server
    shift
fi

exec cargo run --locked --release --bin "$bin" -- "$@"
