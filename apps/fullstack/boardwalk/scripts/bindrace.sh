#!/usr/bin/env bash
# Does Server::workers(N) bind reliably? Start and stop on a reserved port
# many times at each worker count and count the AddrInUse failures.
set -u
BIN=${BW_BIN:-target/release/boardwalk}
PORT=9790
export BW_ROOT=${BW_ROOT:-.} BW_PORT=$PORT BW_SKIP_H2=1 BW_SKIP_TLS=1 RUST_LOG=error

for w in 1 2 4 8 16; do
  fail=0
  for i in $(seq 1 20); do
    BW_WORKERS=$w setsid nohup "$BIN" > /tmp/br.log 2>&1 < /dev/null &
    sleep 1.2
    pid=$(ss -ltnp 2>/dev/null | grep ":$PORT " | grep -oE 'pid=[0-9]+' | head -1 | cut -d= -f2)
    if grep -q AddrInUse /tmp/br.log; then
      fail=$((fail + 1))
    fi
    [ -n "${pid:-}" ] && kill "$pid" 2>/dev/null
    sleep 0.6
  done
  echo "workers=$w: $fail of 20 starts hit AddrInUse"
done
