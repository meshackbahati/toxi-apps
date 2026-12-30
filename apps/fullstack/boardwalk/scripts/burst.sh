#!/usr/bin/env bash
# Is the memory a 20k-connection burst costs retained and reused, or lost?
#   BW_BIN=target/release/boardwalk scripts/burst.sh
set -u
PORT=${BW_PORT:-9755}
BIN=${BW_BIN:-target/release/boardwalk}
HERE=$(cd "$(dirname "$0")" && pwd)
rss() { grep VmRSS "/proc/$1/status" 2>/dev/null | tr -dc '0-9'; }
conns() { ss -tn state established "( sport = :$PORT )" 2>/dev/null | tail -n +2 | wc -l; }

stop_floods() {
  for p in $(pgrep -x python3); do
    if tr '\0' ' ' < "/proc/$p/cmdline" 2>/dev/null | grep -q 'http_probes'; then
      kill "$p" 2>/dev/null
    fi
  done
}

ulimit -n 65535
stop_floods
BW_PORT=$PORT BW_WORKERS=2 BW_SKIP_H2=1 BW_SKIP_TLS=1 RUST_LOG=warn \
  setsid nohup "$BIN" > burst-server.log 2>&1 < /dev/null &
P=$!
sleep 3
echo "fresh server pid=$P baseline=$(rss "$P") kB"

for burst in 1 2 3; do
  BW_HOST=127.0.0.1 BW_PORT=$PORT BW_IDLE_SECONDS=120 \
    setsid nohup python3 "$HERE/../clients/http_probes.py" idle 20000 > "burst$burst.log" 2>&1 < /dev/null &
  sleep 30
  echo "burst $burst  holding $(conns) conns: rss=$(rss "$P") kB fds=$(ls "/proc/$P/fd" | wc -l)"
  stop_floods
  sleep 25
  echo "burst $burst  released $(conns) conns: rss=$(rss "$P") kB fds=$(ls "/proc/$P/fd" | wc -l)"
done
echo "health=$(curl -s -m5 -o /dev/null -w '%{http_code}' http://127.0.0.1:$PORT/healthz)"
kill "$P"
