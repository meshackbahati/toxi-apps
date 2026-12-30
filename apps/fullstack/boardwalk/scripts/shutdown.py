#!/usr/bin/env python3
"""Does graceful shutdown wait for an in-flight request, as the log says?

Start a slow upload, send SIGTERM while it is still arriving, and see
whether the response ever comes back.
"""
import os
import signal
import socket
import subprocess
import time

PORT = 9757
BIN = os.environ.get("BW_BIN", "target/release/boardwalk")
env = dict(os.environ,
           BW_ROOT=os.environ.get("BW_ROOT", "."), BW_PORT=str(PORT),
           BW_WORKERS="2", BW_SKIP_H2="1", BW_SKIP_TLS="1", RUST_LOG="info")

proc = subprocess.Popen([BIN], env=env,
                        stdout=open("shutdown.log", "w"),
                        stderr=subprocess.STDOUT, start_new_session=True)
time.sleep(4)

TOTAL = 400_000
s = socket.create_connection(("127.0.0.1", PORT), timeout=30)
s.sendall(f"POST /api/echo HTTP/1.1\r\nHost: x\r\nContent-Length: {TOTAL}\r\n\r\n".encode())

# Dribble the body over about eight seconds, well inside the idle timeout.
sent = 0
chunk = b"x" * 25_000
t0 = time.time()
termed_at = None
try:
    for i in range(16):
        s.sendall(chunk)
        sent += len(chunk)
        if i == 3:
            proc.send_signal(signal.SIGTERM)
            termed_at = time.time()
            print(f"SIGTERM sent at t={termed_at - t0:.1f}s, {sent} of {TOTAL} bytes in")
        time.sleep(0.5)
except Exception as e:
    print(f"send failed after {sent} bytes at t={time.time() - t0:.1f}s: {e}")

s.settimeout(20)
try:
    reply = s.recv(4096)
    if reply:
        print(f"response at t={time.time() - t0:.1f}s: {reply.splitlines()[0].decode()}")
        print(f"  tail: {reply[-80:]!r}")
    else:
        print(f"connection closed with no response at t={time.time() - t0:.1f}s")
except Exception as e:
    print(f"no response at t={time.time() - t0:.1f}s: {type(e).__name__}")
s.close()

for _ in range(40):
    if proc.poll() is not None:
        break
    time.sleep(0.5)
exited = time.time()
print(f"process exited {exited - termed_at:.1f}s after SIGTERM (code {proc.returncode})")
