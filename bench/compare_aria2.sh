#!/usr/bin/env bash
# Compares Falcon's engine with aria2 on the same file, same connection count, from the local test server.
# Usage: bench/compare_aria2.sh [size_bytes] [connections] [per_conn_rate_bytes_s|0] [latency_ms] [runs]
set -euo pipefail
SIZE=${1:-1073741824}; CONNS=${2:-8}; RATE=${3:-0}; LAT=${4:-0}; RUNS=${5:-3}
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/engine/target/release"
PORT=$((20000 + RANDOM % 20000))
"$BIN/falcon-testserver" "127.0.0.1:$PORT" >/dev/null & SRV=$!
trap 'kill $SRV 2>/dev/null' EXIT
sleep 0.5
Q="size=$SIZE&seed=77"; [ "$RATE" != 0 ] && Q="$Q&rate=$RATE"; [ "$LAT" != 0 ] && Q="$Q&latency_ms=$LAT"
URL="http://127.0.0.1:$PORT/file?$Q"
WORK=$(mktemp -d)
t() { local s=$(date +%s.%N); "$@" >/dev/null 2>&1; local e=$(date +%s.%N); echo "$e - $s" | bc; }
fa=(); aa=(); fd=()
for i in $(seq 1 "$RUNS"); do
  rm -f "$WORK"/a/* "$WORK"/f/* "$WORK"/d/* 2>/dev/null || true; mkdir -p "$WORK"/a "$WORK"/f "$WORK"/d
  aa+=( "$(t aria2c -q -x "$CONNS" -s "$CONNS" -k 1M --min-split-size=1M --file-allocation=none --allow-overwrite=true -d "$WORK/a" -o out.bin "$URL")" )
  fa+=( "$(t "$BIN/falcon-cli" add "$URL" --dir "$WORK/f" --db "$WORK/f/s$i.db" --connections "$CONNS" --fixed --quiet)" )
  fd+=( "$(t "$BIN/falcon-cli" add "$URL" --dir "$WORK/d" --db "$WORK/d/s$i.db" --connections "$CONNS" --quiet)" )
done
med() { printf '%s\n' "$@" | sort -n | awk '{a[NR]=$1} END{print a[int((NR+1)/2)]}'; }
A=$(med "${aa[@]}"); F=$(med "${fa[@]}"); D=$(med "${fd[@]}")
MB=$(echo "$SIZE/1048576" | bc)
printf "size=%sMB conns=%s rate/conn=%s latency=%sms runs=%s\n" "$MB" "$CONNS" "$RATE" "$LAT" "$RUNS"
printf "aria2:            %6.2fs  %8.1f MB/s\n" "$A" "$(echo "$MB/$A" | bc -l)"
printf "falcon fixed:     %6.2fs  %8.1f MB/s  (%5.1f%% of aria2)\n" "$F" "$(echo "$MB/$F" | bc -l)" "$(echo "100*$A/$F" | bc -l)"
printf "falcon adaptive:  %6.2fs  %8.1f MB/s  (%5.1f%% of aria2)\n" "$D" "$(echo "$MB/$D" | bc -l)" "$(echo "100*$A/$D" | bc -l)"
rm -rf "$WORK"
