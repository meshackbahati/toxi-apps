#!/usr/bin/env python3
"""WebSocket probes against a running Boardwalk.

  python3 ws_probes.py <probe> [host] [port] [board]

probes:
  echo         one client, round trip
  case         handshake with `Upgrade: WebSocket` (capital W)
  fanout N     N clients in one room, one note posted, count who got it
  slow         one reader that never reads, see whether it loses messages
  vanish N     N clients that disappear without a close frame
  storm N      N connect/disconnect cycles as fast as they will go
  halfframe    send half a frame header and stop
"""
import json
import socket
import sys
import time
import urllib.request

sys.path.insert(0, __import__("os").path.dirname(__file__))
from wslib import WS  # noqa: E402

HOST = sys.argv[2] if len(sys.argv) > 2 else "127.0.0.1"
PORT = int(sys.argv[3]) if len(sys.argv) > 3 else 9750
BOARD = sys.argv[4] if len(sys.argv) > 4 else "1"
PATH = f"/ws/board/{BOARD}"


def api(path, payload=None, cookie=None, method=None):
    data = json.dumps(payload).encode() if payload is not None else None
    req = urllib.request.Request(f"http://{HOST}:{PORT}{path}", data=data, method=method)
    req.add_header("content-type", "application/json")
    if cookie:
        req.add_header("cookie", cookie)
    with urllib.request.urlopen(req, timeout=20) as r:
        return r.status, r.read().decode(), r.headers.get("set-cookie")


def sign_in(username="probe", password="probe-password"):
    try:
        api("/api/register", {"username": username, "password": password})
    except Exception:
        pass
    _, _, cookie = api("/api/login", {"username": username, "password": password})
    return cookie.split(";")[0]


def probe_echo():
    ws = WS(HOST, PORT, PATH)
    print("hello:", ws.recv_text())
    ws.send_text(json.dumps({"type": "echo", "n": 1}))
    print("echo :", ws.recv_text())
    ws.close()


def probe_case():
    try:
        ws = WS(HOST, PORT, PATH, upgrade_header="WebSocket")
        print("accepted:", ws.status)
        ws.close()
    except ConnectionError as e:
        print("refused:", e)


def probe_fanout(n):
    clients = []
    for _ in range(n):
        c = WS(HOST, PORT, PATH)
        c.recv_text()
        clients.append(c)
    cookie = sign_in()
    api(f"/api/boards/{BOARD}/notes", {"body": "fanout"}, cookie=cookie)
    got = 0
    for c in clients:
        c.sock.settimeout(5)
        try:
            if "fanout" in c.recv_text():
                got += 1
        except Exception:
            pass
    print(f"{got}/{n} clients received the note")
    for c in clients:
        c.close()


def probe_slow():
    """One client that opens and never reads. Then a second that does."""
    slow = WS(HOST, PORT, PATH)
    slow.recv_text()
    fast = WS(HOST, PORT, PATH)
    fast.recv_text()
    cookie = sign_in()
    for i in range(400):
        api(f"/api/boards/{BOARD}/notes", {"body": f"n{i}"}, cookie=cookie)
    time.sleep(2)
    slow.sock.settimeout(5)
    seen, lagged = 0, 0
    try:
        while True:
            text = slow.recv_text()
            if '"lagged"' in text:
                lagged += 1
            seen += 1
    except Exception:
        pass
    print(f"slow client saw {seen} frames, {lagged} lag notices, 400 were sent")
    slow.close()
    fast.close()


def probe_vanish(n):
    socks = []
    for _ in range(n):
        c = WS(HOST, PORT, PATH)
        c.recv_text()
        socks.append(c)
    # RST rather than FIN: the server never sees a clean close.
    for c in socks:
        c.sock.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER,
                          __import__("struct").pack("ii", 1, 0))
        c.sock.close()
    print(f"{n} clients reset without closing")


def probe_storm(n):
    ok = 0
    start = time.time()
    for _ in range(n):
        try:
            c = WS(HOST, PORT, PATH)
            c.close()
            ok += 1
        except Exception as e:
            print("failed:", e)
            break
    print(f"{ok}/{n} connect-disconnect cycles in {time.time() - start:.1f}s")


def probe_halfframe():
    ws = WS(HOST, PORT, PATH)
    ws.recv_text()
    # Text frame claiming 100 bytes, then nothing.
    ws.send_raw(bytes([0x81, 0xE4]) + b"\x00\x00\x00\x00" + b"half")
    time.sleep(1)
    ws.sock.close()
    print("sent a truncated frame and dropped the socket")


def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "echo"
    arg = int(sys.argv[5]) if len(sys.argv) > 5 else 50
    {
        "echo": probe_echo,
        "case": probe_case,
        "fanout": lambda: probe_fanout(arg),
        "slow": probe_slow,
        "vanish": lambda: probe_vanish(arg),
        "storm": lambda: probe_storm(arg),
        "halfframe": probe_halfframe,
    }[which]()


if __name__ == "__main__":
    main()
