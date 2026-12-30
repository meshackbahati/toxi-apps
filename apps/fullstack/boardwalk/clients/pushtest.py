import json, sys, time, threading, urllib.request
sys.path.insert(0, ".")
from wslib import WS

HOST, PORT, BOARD = "127.0.0.1", 9750, "1"
COOKIE = open("/tmp/bwc").read().strip()

def post_note(body):
    req = urllib.request.Request(f"http://{HOST}:{PORT}/api/boards/{BOARD}/notes",
                                 data=json.dumps({"body": body}).encode(), method="POST")
    req.add_header("content-type", "application/json")
    req.add_header("cookie", COOKIE)
    urllib.request.urlopen(req, timeout=10).read()

for path, label in (("/ws/push/", "push-only (never calls recv)"),
                    ("/ws/board/", "framework (select loop)"),
                    ("/ws/raw/", "hand-rolled split")):
    ws = WS(HOST, PORT, path + BOARD)
    print(f"--- {label}")
    print("    hello:", ws.recv_text()[:60])
    post_note("first")
    ws.sock.settimeout(4)
    t0 = time.time()
    try:
        msg = ws.recv_text()
        print(f"    note arrived after {time.time()-t0:.2f}s: {msg[:70]}")
    except Exception as e:
        print(f"    NOTHING ARRIVED within 4s ({e.__class__.__name__})")
        post_note("second")
        try:
            msg = ws.recv_text()
            print(f"    ...but it appeared after a SECOND push: {msg[:70]}")
        except Exception:
            print("    ...and still nothing after a second push")
    ws.close()
