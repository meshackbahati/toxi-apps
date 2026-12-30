#!/usr/bin/env python3
"""The same app in a real browser, but over TLS, so ALPN picks h2 and the
page's WebSocket runs as wss."""
import json
import os
import subprocess
import sys
import time
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from browser import CDP, CHROME  # noqa: E402

CDP_PORT = 9799
APP = "https://127.0.0.1:9752"

proc = subprocess.Popen(
    [CHROME, f"--remote-debugging-port={CDP_PORT}", "--headless",
     "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage",
     "--ignore-certificate-errors", "about:blank"],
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

    cdp.send("Page.navigate", {"url": APP + "/board/1"})
    cdp.drain(7)

    print("=== over TLS ===")
    for e in cdp.events:
        if e.get("method") == "Network.responseReceived":
            r = e["params"]["response"]
            print("   {} {:9} reused={:5} {}".format(
                r["status"], r.get("protocol") or "-",
                str(r.get("connectionReused")), r["url"].replace(APP, "")))

    errs = [e["params"]["entry"]["text"]
            for e in cdp.events if e.get("method") == "Log.entryAdded"]
    print("   console errors:", errs[:5] or "none")

    print("   wss readyState:", cdp.evaluate(
        "new Promise(r=>setTimeout(()=>r(window.sock?window.sock.readyState:'no sock'),1500))"))
    print("   live pane:", repr(cdp.evaluate(
        "document.querySelector('#live').textContent.trim().slice(0,70)")))

    cdp.evaluate("""(async()=>{ await fetch('/api/login',{method:'POST',
        headers:{'content-type':'application/json'},
        body:JSON.stringify({username:'browser',password:'password1'})}); })()""")
    before = cdp.evaluate("document.querySelectorAll('#notes li').length")
    cdp.evaluate("""(async()=>{ await fetch('/api/boards/1/notes',{method:'POST',
        headers:{'content-type':'application/json'},
        body:JSON.stringify({body:'over tls and h2'})}); })()""")
    time.sleep(2)
    after = cdp.evaluate("document.querySelectorAll('#notes li').length")
    print(f"   notes in the DOM: {before} -> {after} (pushed over wss)")

    print("   upload a file through the page over h2:")
    out = cdp.evaluate("""(async()=>{
        const fd = new FormData();
        fd.append('file', new Blob(['x'.repeat(50000)]), 'browser.bin');
        const r = await fetch('/api/boards/1/upload', {method:'POST', body: fd});
        return r.status + ' ' + (await r.text()).slice(0,80);
    })()""")
    print("      ", out)
finally:
    proc.terminate()
    try:
        proc.wait(timeout=10)
    except Exception:
        proc.kill()
