import json, sys, time, urllib.request
sys.path.insert(0, ".")
from wslib import WS
HOST, PORT, BOARD = "127.0.0.1", 9750, "1"
COOKIE = open("/tmp/bwc").read().strip()
BIG = "x" * 100_000

def post(i):
    req = urllib.request.Request(f"http://{HOST}:{PORT}/api/boards/{BOARD}/notes",
        data=json.dumps({"body": f"{i:05d}" + BIG}).encode(), method="POST")
    req.add_header("content-type", "application/json"); req.add_header("cookie", COOKIE)
    urllib.request.urlopen(req, timeout=30).read()

ws = WS(HOST, PORT, "/ws/board/" + BOARD, timeout=20)
ws.recv_text()
# shrink the receive window so the server fills it quickly
import socket as sk
ws.sock.setsockopt(sk.SOL_SOCKET, sk.SO_RCVBUF, 4096)
N = 300
for i in range(N):
    post(i)
print(f"posted {N} notes of ~100 KB while the client read nothing")
time.sleep(3)
ws.sock.settimeout(8)
seen, lagged, ids = 0, 0, []
try:
    while True:
        t = ws.recv_text()
        seen += 1
        if lagged in t:
            lagged += 1
        else:
            try:
                ids.append(int(json.loads(t)["note"]["body"][:5]))
            except Exception:
                pass
except Exception:
    pass
print(f"client received {seen} frames ({lagged} lag notices) out of {N} notes")
if ids:
    missing = sorted(set(range(N)) - set(ids))
    print(f"note bodies received: {len(ids)}; missing {len(missing)}")
    if missing:
        print(f"  first missing: {missing[:10]}")
ws.close()
