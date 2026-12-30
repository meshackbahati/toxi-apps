#!/usr/bin/env python3
"""HTTP probes: aborts, oversize uploads, idle connections, static files.

  python3 http_probes.py <probe> [args...]

probes:
  abort-headers        send a request head then vanish
  abort-body N         start an N byte POST, send half, vanish
  oversize N           declare N bytes against the 10 MB limit, then send them
  oversize-chunked N   same but chunked, so no content-length to refuse early
  idle N               hold N idle connections open and wait
  bigfile PATH         GET a path repeatedly and report wall time
  head PATH            HEAD a static file
  range PATH           GET with a Range header
"""
import os
import socket
import sys
import time

HOST = os.environ.get("BW_HOST", "127.0.0.1")
PORT = int(os.environ.get("BW_PORT", "9750"))


def conn():
    s = socket.create_connection((HOST, PORT), timeout=30)
    s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    return s


def abort_headers():
    s = conn()
    s.sendall(f"POST /api/echo HTTP/1.1\r\nHost: {HOST}\r\nContent-Length: 1000\r\n\r\n".encode())
    time.sleep(0.2)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, __import__("struct").pack("ii", 1, 0))
    s.close()
    print("head sent, socket reset before the body")


def abort_body(n):
    s = conn()
    s.sendall(f"POST /api/echo HTTP/1.1\r\nHost: {HOST}\r\nContent-Length: {n}\r\n\r\n".encode())
    s.sendall(b"x" * (n // 2))
    time.sleep(0.2)
    s.setsockopt(socket.SOL_SOCKET, socket.SO_LINGER, __import__("struct").pack("ii", 1, 0))
    s.close()
    print(f"sent {n // 2} of {n} bytes then reset")


def oversize(n):
    s = conn()
    s.sendall(f"POST /api/echo HTTP/1.1\r\nHost: {HOST}\r\nContent-Length: {n}\r\n\r\n".encode())
    s.settimeout(10)
    sent = 0
    chunk = b"x" * 65536
    refused = None
    try:
        while sent < n:
            s.sendall(chunk[: min(len(chunk), n - sent)])
            sent += min(len(chunk), n - sent)
            if sent % (32 * 1024 * 1024) == 0:
                s.setblocking(False)
                try:
                    peek = s.recv(4096)
                    if peek:
                        refused = peek.split(b"\r\n")[0].decode()
                        break
                except BlockingIOError:
                    pass
                finally:
                    s.setblocking(True)
    except Exception as e:
        print(f"send stopped after {sent} bytes: {e}")
    if refused is None:
        try:
            s.settimeout(10)
            refused = s.recv(4096).split(b"\r\n")[0].decode()
        except Exception as e:
            refused = f"no reply: {e}"
    print(f"sent {sent} bytes, server said: {refused}")
    s.close()


def oversize_chunked(n):
    s = conn()
    s.sendall(
        f"POST /api/echo HTTP/1.1\r\nHost: {HOST}\r\n"
        "Transfer-Encoding: chunked\r\n\r\n".encode()
    )
    body = b"x" * 65536
    sent = 0
    reply = None
    try:
        while sent < n:
            s.sendall(f"{len(body):x}\r\n".encode() + body + b"\r\n")
            sent += len(body)
            s.setblocking(False)
            try:
                peek = s.recv(4096)
                if peek:
                    reply = peek.split(b"\r\n")[0].decode()
                    break
            except BlockingIOError:
                pass
            finally:
                s.setblocking(True)
    except Exception as e:
        reply = f"send failed after {sent}: {e}"
    print(f"chunked: sent {sent} bytes, server said: {reply}")
    s.close()


def idle(n):
    socks = []
    failed = 0
    for i in range(n):
        try:
            s = conn()
            s.sendall(b"")
            socks.append(s)
        except Exception as e:
            failed = n - i
            print(f"stopped at {i}: {e}")
            break
    print(f"holding {len(socks)} idle connections ({failed} not opened)")
    sys.stdout.flush()
    try:
        time.sleep(float(os.environ.get("BW_IDLE_SECONDS", "120")))
    finally:
        for s in socks:
            s.close()


def simple(method, path, extra=""):
    s = conn()
    s.sendall(f"{method} {path} HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\n{extra}\r\n".encode())
    data = b""
    while True:
        chunk = s.recv(65536)
        if not chunk:
            break
        data += chunk
    s.close()
    return data


def bigfile(path):
    for i in range(3):
        start = time.time()
        data = simple("GET", path)
        head = data.split(b"\r\n\r\n", 1)[0]
        print(f"run {i}: {len(data)} bytes in {time.time() - start:.2f}s, "
              f"{head.splitlines()[0].decode()}")


def head(path):
    print(simple("HEAD", path).split(b"\r\n\r\n")[0].decode())


def rangereq(path):
    print(simple("GET", path, "Range: bytes=0-99\r\n").split(b"\r\n\r\n")[0].decode())


def main():
    which = sys.argv[1]
    rest = sys.argv[2:]
    if which == "abort-headers":
        abort_headers()
    elif which == "abort-body":
        abort_body(int(rest[0]))
    elif which == "oversize":
        oversize(int(rest[0]))
    elif which == "oversize-chunked":
        oversize_chunked(int(rest[0]))
    elif which == "idle":
        idle(int(rest[0]))
    elif which == "bigfile":
        bigfile(rest[0])
    elif which == "head":
        head(rest[0])
    elif which == "range":
        rangereq(rest[0])
    else:
        print(__doc__)


if __name__ == "__main__":
    main()
