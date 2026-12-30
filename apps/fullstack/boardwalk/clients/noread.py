import json, sys, time, urllib.request
sys.path.insert(0, ".")
from wslib import WS
HOST, PORT, BOARD = "127.0.0.1", 9750, "1"
COOKIE = open("/tmp/bwc").read().strip()
BIG = "z" * 20_000
N = 400

def post(i):
    req = urllib.request.Request(f"http://{HOST}:{PORT}/api/boards/{BOARD}/notes",
        data=json.dumps({"body": f"{i:05d}" + BIG}).encode(), method="POST")
    req.add_header("content-type", "application/json"); req.add_header("cookie", COOKIE)
    urllib.request.urlopen(req, timeout=30).read()

ws = WS(HOST, PORT, "/ws/board/" + BOARD, timeout=60)
ws.recv_text()
for i in range(N):
    post(i)
print(f"posted {N} while the client read nothing at all")
time.sleep(5)
ws.sock.settimeout(20)
got, lag, frames = [], 0, 0
t0 = time.time()
try:
    while time.time() - t0 < 60:
        t = ws.recv_text(); frames += 1
        if "lagged" in t:
            lag += 1; continue
        try: got.append(int(json.loads(t)["note"]["body"][:5]))
        except Exception: pass
except Exception as e:
    print("  drain ended:", type(e).__name__)
missing = sorted(set(range(N)) - set(got))
print(f"drained {frames} frames, {len(got)} notes, {lag} lag notices, {len(missing)} missing")
if missing: print(f"  missing {missing[0]}..{missing[-1]}, e.g. {missing[:8]}")
ws.close()
