#!/usr/bin/env python3
"""Force Chrome onto QUIC for the h3 port and see what it negotiates."""
import json
import os
import subprocess
import sys
import time
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from browser import CDP, CHROME  # noqa: E402

CDP_PORT = 9799
ORIGIN = "https://127.0.0.1:9753"

proc = subprocess.Popen(
    [CHROME, f"--remote-debugging-port={CDP_PORT}", "--headless",
     "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage",
     "--ignore-certificate-errors",
     "--enable-quic",
     "--quic-version=h3",
     "--ignore-certificate-errors-spki-list=yM/UAyBo8ixutk8E5kS58eLIYMYUdeh8nXeKj982row=",
     "--origin-to-force-quic-on=127.0.0.1:9753",
     "about:blank"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
try:
    page = []
    for _ in range(40):
        try:
            tabs = json.load(urllib.request.urlopen(
                f"http://127.0.0.1:{CDP_PORT}/json", timeout=2))
            page = [t for t in tabs if t["type"] == "page"]
            if page:
                break
        except Exception:
            pass
        time.sleep(0.5)

    cdp = CDP(page[0]["webSocketDebuggerUrl"])
    for m in ("Network.enable", "Page.enable", "Runtime.enable", "Log.enable"):
        cdp.send(m)

    for attempt in (1, 2):
        cdp.events.clear()
        cdp.send("Page.navigate", {"url": ORIGIN + "/healthz"})
        cdp.drain(6)
        seen = False
        for e in cdp.events:
            if e.get("method") == "Network.responseReceived":
                r = e["params"]["response"]
                print(f"   attempt {attempt}: {r['status']} proto={r.get('protocol')} "
                      f"{r['url']}")
                seen = True
            if e.get("method") == "Network.loadingFailed":
                print(f"   attempt {attempt}: FAILED {e['params'].get('errorText')}")
                seen = True
        if not seen:
            print(f"   attempt {attempt}: nothing observed")

    body = cdp.evaluate("document.body ? document.body.innerText.slice(0,120) : 'no body'")
    print("   body:", repr(body))

    print("   several requests over the same QUIC connection:")
    out = cdp.evaluate("""(async()=>{
        const t=[]; for (let i=0;i<5;i++){
          const r = await fetch('/healthz'); t.push(r.status);
        } return t.join(',');
    })()""")
    print("      statuses:", out)
finally:
    proc.terminate()
    try:
        proc.wait(timeout=10)
    except Exception:
        proc.kill()
