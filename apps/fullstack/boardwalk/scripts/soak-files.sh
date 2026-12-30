#!/usr/bin/env bash
# Steady static-file traffic over a rotating set of files, RSS sampled.
#   soak2.sh <server-pid> <minutes> <outfile> [port]
set -u
PID=$1; MINUTES=$2; OUT=$3; PORT=${4:-9756}
end=$(( $(date +%s) + MINUTES * 60 ))
printf 'elapsed_s\trss_kb\tfds\tthreads\n' > "$OUT"

load() {
  while [ "$(date +%s)" -lt "$end" ]; do
    for _ in $(seq 0 39); do
      f=$(( RANDOM % 400 ))
      curl -s -o /dev/null "http://127.0.0.1:$PORT/files/asset$f.bin" \
                           "http://127.0.0.1:$PORT/healthz"
    done
  done
}
for _ in $(seq 1 6); do load & done

start=$(date +%s)
while [ "$(date +%s)" -lt "$end" ]; do
  rss=$(grep VmRSS "/proc/$PID/status" 2>/dev/null | tr -dc '0-9')
  fds=$(ls "/proc/$PID/fd" 2>/dev/null | wc -l)
  thr=$(grep Threads "/proc/$PID/status" 2>/dev/null | tr -dc '0-9')
  printf '%s\t%s\t%s\t%s\n' "$(( $(date +%s) - start ))" "${rss:-0}" "$fds" "${thr:-0}" >> "$OUT"
  sleep 20
done
wait
echo "soak done"
