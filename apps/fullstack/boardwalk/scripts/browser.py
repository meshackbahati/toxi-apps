#!/usr/bin/env python3
"""Drive real Chrome against Boardwalk over the DevTools protocol.

No node, no puppeteer: the CDP session is a WebSocket, and we already have
a WebSocket client. What a browser does that curl does not is the point.
"""
import json
import os
import subprocess
import sys
import time
import urllib.request

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "clients"))
from wslib import WS  # noqa: E402

CHROME = os.environ.get("CHROME", "chrome-headless-shell")
CDP_PORT = 9798
APP = "http://127.0.0.1:9750"


class CDP:
    def __init__(self, ws_url):
        rest = ws_url.split("://", 1)[1]
        hostport, path = rest.split("/", 1)
        host, port = hostport.split(":")
        self.ws = WS(host, int(port), "/" + path, timeout=30)
        self.n = 0
        self.events = []

    def send(self, method, params=None, wait=True):
        self.n += 1
        self.ws.send_text(json.dumps({"id": self.n, "method": method,
                                      "params": params or {}}))
        if not wait:
            return None
        while True:
            msg = json.loads(self.ws.recv_text())
            if msg.get("id") == self.n:
                return msg.get("result", msg.get("error"))
            self.events.append(msg)

    def drain(self, seconds):
        end = time.time() + seconds
        self.ws.sock.settimeout(1.0)
        while time.time() < end:
            try:
                self.events.append(json.loads(self.ws.recv_text()))
            except Exception:
                pass
        self.ws.sock.settimeout(30)

    def evaluate(self, expr, await_promise=True):
        r = self.send("Runtime.evaluate", {
            "expression": expr, "awaitPromise": await_promise,
            "returnByValue": True,
        })
        return (r or {}).get("result", {}).get("value")


def main():
    proc = subprocess.Popen(
        [CHROME, f"--remote-debugging-port={CDP_PORT}", "--headless",
         "--no-sandbox", "--disable-gpu", "--disable-dev-shm-usage",
         "about:blank"],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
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
        else:
            print("chrome never came up"); return

        cdp = CDP(page[0]["webSocketDebuggerUrl"])
        cdp.send("Network.enable")
        cdp.send("Page.enable")
        cdp.send("Runtime.enable")
        cdp.send("Log.enable")

        print("=== 1. load the board page ===")
        cdp.send("Page.navigate", {"url": f"{APP}/board/1"})
        cdp.drain(6)

        reqs, resps, failures = {}, [], []
        for e in cdp.events:
            m = e.get("method")
            if m == "Network.requestWillBeSent":
                reqs[e["params"]["requestId"]] = e["params"]["request"]["url"]
            elif m == "Network.responseReceived":
                r = e["params"]["response"]
                resps.append((r["url"], r["status"], r.get("protocol"),
                              r.get("headers", {}).get("content-type", "")))
            elif m == "Network.loadingFailed":
                failures.append((reqs.get(e["params"]["requestId"], "?"),
                                 e["params"].get("errorText")))
        for url, status, proto, ct in resps:
            print(f"   {status} {proto or '-':8} {url.replace(APP,'')}  {ct}")
        for url, err in failures:
            print(f"   FAILED {url.replace(APP,'')}: {err}")

        print("=== 2. console messages the browser produced ===")
        logs = [e["params"] for e in cdp.events
                if e.get("method") in ("Runtime.consoleAPICalled",
                                       "Log.entryAdded")]
        if not logs:
            print("   none")
        for entry in logs[:10]:
            if "entry" in entry:
                print(f"   {entry['entry'].get('level')}: "
                      f"{entry['entry'].get('text')}")
            else:
                args = [a.get("value") for a in entry.get("args", [])]
                print(f"   {entry.get('type')}: {args}")

        print("=== 3. did the WebSocket connect and stay up? ===")
        print("   readyState:", cdp.evaluate(
            "new Promise(r=>setTimeout(()=>r(window.sock?window.sock.readyState:'no sock'),500))"))
        print("   live pane:", repr(cdp.evaluate(
            "document.querySelector('#live').textContent.trim().slice(0,80)")))

        print("=== 4. sign in and post a note through the page ===")
        cdp.evaluate("""(async () => {
            await fetch('/api/login', {method:'POST',
              headers:{'content-type':'application/json'},
              body: JSON.stringify({username:'browser', password:'password1'})});
            return 'logged in';
        })()""")
        before = cdp.evaluate("document.querySelectorAll('#notes li').length")
        cdp.evaluate("""(async () => {
            await fetch('/api/boards/1/notes', {method:'POST',
              headers:{'content-type':'application/json'},
              body: JSON.stringify({body:'posted by a real browser'})});
            return 'posted';
        })()""")
        time.sleep(2)
        after = cdp.evaluate("document.querySelectorAll('#notes li').length")
        print(f"   notes in the DOM: {before} -> {after} (live push)")

        print("=== 5. second load: does the browser re-download the assets? ===")
        cdp.events.clear()
        cdp.send("Page.reload", {"ignoreCache": False})
        cdp.drain(5)
        again = [(e["params"]["response"]["url"].replace(APP, ""),
                  e["params"]["response"]["status"],
                  e["params"]["response"].get("fromDiskCache"),
                  e["params"]["response"].get("encodedDataLength"))
                 for e in cdp.events
                 if e.get("method") == "Network.responseReceived"]
        for url, status, cached, size in again:
            print(f"   {status} fromCache={cached} {size}B {url}")

        print("=== 6. abort a fetch mid-flight ===")
        print("   ", cdp.evaluate("window.abortProbe(4000000)"))
        time.sleep(1)
        print("   server still answering:",
              cdp.evaluate("fetch('/healthz').then(r=>r.status)"))

        print("=== 7. cross-origin preflight (no CORS configured) ===")
        cdp.send("Page.navigate", {"url": "http://127.0.0.1:9751/"})
        cdp.drain(3)
        cdp.events.clear()
        out = cdp.evaluate(
            "fetch('http://127.0.0.1:9750/api/boards', "
            "{method:'POST', headers:{'content-type':'application/json'},"
            " body:'{}'}).then(r=>'status '+r.status).catch(e=>'blocked: '+e.message)")
        print("   ", out)
        pre = [(e["params"]["request"]["method"],
                e["params"]["request"]["url"].replace(APP, ""))
               for e in cdp.events if e.get("method") == "Network.requestWillBeSent"]
        print("   requests the browser made:", pre)

    finally:
        proc.terminate()
        try:
            proc.wait(timeout=10)
        except Exception:
            proc.kill()


if __name__ == "__main__":
    main()
