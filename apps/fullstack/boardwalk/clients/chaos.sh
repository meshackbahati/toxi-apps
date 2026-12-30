#!/usr/bin/env bash
# Things that happen to a real deployment.
#   ./chaos.sh db-restart         stop and start postgres under the server
#   ./chaos.sh fd-squeeze <pid>   report fd use while a flood of connections lands
#   ./chaos.sh disk-full <dir>    fill a loopback filesystem and upload into it
set -u
HOST=${BW_HOST:-127.0.0.1}
PORT=${BW_PORT:-9750}
BASE="http://$HOST:$PORT"

probe() { curl -s -o /dev/null -w '%{http_code}' -m 10 "$1"; }

db_restart() {
  echo "before: healthz=$(probe "$BASE/healthz") boards=$(probe "$BASE/api/boards")"
  sudo docker stop "${BW_PG_CONTAINER:-boardpg}" >/dev/null
  echo "postgres stopped"
  for i in 1 2 3; do
    echo "  down $i: healthz=$(probe "$BASE/healthz") boards=$(probe "$BASE/api/boards")"
    sleep 2
  done
  sudo docker start "${BW_PG_CONTAINER:-boardpg}" >/dev/null
  echo "postgres started"
  for i in $(seq 1 20); do
    h=$(probe "$BASE/healthz"); b=$(probe "$BASE/api/boards")
    echo "  up +$((i * 2))s: healthz=$h boards=$b"
    [ "$h" = "200" ] && [ "$b" = "200" ] && { echo "recovered after ~$((i * 2))s"; return 0; }
    sleep 2
  done
  echo "DID NOT RECOVER"
  return 1
}

fd_squeeze() {
  pid=${1:?pid}
  echo "soft limit: $(cat /proc/$pid/limits | awk '/open files/{print $4}')"
  python3 "$(dirname "$0")/http_probes.py" idle 20000 &
  flood=$!
  for _ in $(seq 1 12); do
    echo "fds=$(ls /proc/$pid/fd 2>/dev/null | wc -l) health=$(probe "$BASE/healthz")"
    sleep 2
  done
  kill $flood 2>/dev/null
  sleep 2
  echo "after: fds=$(ls /proc/$pid/fd 2>/dev/null | wc -l) health=$(probe "$BASE/healthz")"
}

disk_full() {
  dir=${1:?mount dir}
  echo "filling $dir"
  dd if=/dev/zero of="$dir/ballast" bs=1M 2>/dev/null || true
  df -h "$dir" | tail -1
  echo "upload onto a full disk:"
  curl -s -i -m 30 -b "$BW_COOKIE" -F "file=@/etc/hostname" "$BASE/api/boards/1/upload" | head -20
  rm -f "$dir/ballast"
}

case "${1:-}" in
  db-restart) db_restart ;;
  fd-squeeze) fd_squeeze "${2:-}" ;;
  disk-full)  disk_full "${2:-}" ;;
  *) sed -n '2,5p' "$0" ;;
esac
