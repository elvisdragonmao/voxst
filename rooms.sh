#!/bin/sh
set -eu

if [ $# -lt 1 ]; then
    echo "Usage: $0 <server_bin> [room_count] [base_port] [listen_addr] [world_dir]" >&2
    echo "Example: $0 ./server 3 46000 0.0.0.0 ./world/saves" >&2
    exit 1
fi

BIN="$1"
COUNT="${2:-3}"
BASE_PORT="${3:-46000}"
LISTEN="${4:-0.0.0.0}"
WORLD_DIR="${5:-./world/saves}"

if [ ! -x "$BIN" ]; then
    echo "Error: '$BIN' does not exist or is not executable." >&2
    exit 1
fi

PIDS=""

cleanup() {
    trap - INT TERM EXIT
    if [ -n "$PIDS" ]; then
        echo ""
        echo "[rooms] stopping all rooms..."
        kill $PIDS 2>/dev/null || true
        wait $PIDS 2>/dev/null || true
    fi
}

trap cleanup INT TERM EXIT

i=1
while [ "$i" -le "$COUNT" ]; do
    port=$((BASE_PORT + i - 1))
    world="${WORLD_DIR}/room${i}.lua"

    echo "[rooms] starting room ${i}: ${LISTEN} TCP/UDP=${port} world=${world}"
    "$BIN" \
        --listen "$LISTEN" \
        --port "$port" \
        --world "$world" &
    PIDS="$PIDS $!"
    i=$((i + 1))
done

echo "[rooms] ${COUNT} room(s) running. Press Ctrl+C to stop all."
wait
