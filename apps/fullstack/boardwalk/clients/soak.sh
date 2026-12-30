#!/usr/bin/env bash
# Steady traffic against Boardwalk with an RSS sample every 15 seconds.
#   ./soak.sh <pid> <minutes> <outfile> [mix]
# mix: api (default), static, mixed
set -u
PID=${1:?server pid}
MINUTES=${2:-30}
OUT=${3:-soak.tsv}
MIX=${4:-api}
HOST=${BW_HOST:-127.0.0.1}
PORT=${BW_PORT:-9750}
BASE="http://$HOST:$PORT"

end=$(( $(date +%s) + MINUTES * 60 ))
printf 'ts\telapsed_s\trss_kb\tfds\tthreads\tconns\n' > "$OUT"

load() {
  while [ "$(date +%s)" -lt "$end" ]; do
    case "$MIX" in
      api)    curl -s -o /dev/null "$BASE/api/boards" "$BASE/healthz" "$BASE/api/boards/1/notes" ;;
      static) curl -s -o /dev/null "$BASE/static/app.css" "$BASE/static/app.js" ;;
      mixed)  curl -s -o /dev/null "$BASE/" "$BASE/static/app.css" "$BASE/api/boards" "$BASE/healthz" ;;
    esac
  done
}

for _ in $(seq 1 8); do load & done

start=$(date +%s)
while [ "$(date +%s)" -lt "$end" ]; do
  now=$(date +%s)
  rss=$(awk '/VmRSS/{print $2}' "/proc/$PID/status" 2>/dev/null)
  fds=$(ls "/proc/$PID/fd" 2>/dev/null | wc -l)
  thr=$(awk '/Threads/{print $2}' "/proc/$PID/status" 2>/dev/null)
  conns=$(ss -tn state established "( sport = :$PORT )" 2>/dev/null | tail -n +2 | wc -l)
  printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$now" "$((now - start))" "${rss:-0}" "$fds" "${thr:-0}" "$conns" >> "$OUT"
  sleep 15
done
wait
echo "soak finished, samples in $OUT"
