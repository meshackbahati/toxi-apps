import json, sys, threading, time, urllib.request
sys.path.insert(0, ".")
from wslib import WS
HOST, PORT, BOARD = "127.0.0.1", 9750, "1"
COOKIE = open("/tmp/bwc").read().strip()
BIG = "y" * 20_000
N = 400

def post(i):
    req = urllib.request.Request(f"http://{HOST}:{PORT}/api/boards/{BOARD}/notes",
        data=json.dumps({"body": f"{i:05d}" + BIG}).encode(), method="POST")
    req.add_header("content-type", "application/json"); req.add_header("cookie", COOKIE)
    urllib.request.urlopen(req, timeout=30).read()

ws = WS(HOST, PORT, "/ws/board/" + BOARD, timeout=30)
ws.recv_text()
got, lag = [], 0
stop = False

def reader():
    global lag
    ws.sock.settimeout(15)
    while not stop:
        try:
            t = ws.recv_text()
        except Exception:
            return
        if "lagged" in t:
            lag += 1
            continue
        try:
            got.append(int(json.loads(t)["note"]["body"][:5]))
        except Exception:
            pass
        time.sleep(0.02)          # a client that reads, but slowly

th = threading.Thread(target=reader, daemon=True); th.start()
for i in range(N):
    post(i)
print(f"posted {N}")
time.sleep(25)
stop = True
missing = sorted(set(range(N)) - set(got))
print(f"received {len(got)} of {N}, {lag} lag notices, {len(missing)} never arrived")
if missing:
    print(f"  missing range: {missing[0]}..{missing[-1]} (e.g. {missing[:8]})")
ws.close()
