"""Session lifecycle: python3 tests/isolation.py after cargo build --release (or JAPU=path).

Parallel browsers, blocked subresources, interruption and leftovers. BROWSERS
selects the engines (comma separated). Seatbelt rules are probed by cargo test.
"""
import os
import signal
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from subprocess import DEVNULL, PIPE, Popen, run
from threading import Event, Thread

JAPU = os.getenv("JAPU", "target/release/japu")
MAC = sys.platform == "darwin"
BROWSERS = os.getenv("BROWSERS", "firefox,chrome,brave" if MAC else "firefox,brave,chromium").split(",")
opened, release = Event(), Event()
leaks = []


class Page(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.server is other:
            leaks.append(self.path)
        if self.path == "/slow":
            opened.set()
            release.wait(30)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        html = '<!doctype html><link rel="icon" href="data:,"><h1>Oi</h1>'
        if self.path == "/leak":
            html += f'<img alt="x" src="http://localhost:{other.server_port}/leak.png">'
        try:
            self.wfile.write(html.encode())
        except OSError:
            pass


def sessions():
    if MAC:
        root = Path(tempfile.gettempdir()).resolve()
        dirs = {str(p) for p in root.glob("japu-*")}
        pattern = f"{root}/japu-|bin/agent-browser"
    else:
        dirs, pattern = set(), "/app/agent-browser"
    return dirs, set(run(["pgrep", "-f", pattern], stdout=PIPE, text=True).stdout.split())


def verify(browser, path):
    return run([JAPU, "--browser", browser, "verify", f"http://127.0.0.1:{local.server_port}{path}"],
               capture_output=True, text=True, timeout=120)


# Loopback only: a LAN listener would expose the test and trigger the macOS
# firewall prompt. "localhost" is another host for --allowed-domains.
local, other = (ThreadingHTTPServer(("127.0.0.1", 0), Page) for _ in range(2))
for server in (local, other):
    Thread(target=server.serve_forever, daemon=True).start()
before = sessions()

with ThreadPoolExecutor() as pool:
    for browser, result in zip(BROWSERS, pool.map(lambda b: verify(b, "/"), BROWSERS)):
        assert result.returncode == 0, (browser, result.stdout, result.stderr)
for browser in BROWSERS:
    result = verify(browser, "/leak")
    assert result.returncode == 1 and "falhas=1" in result.stdout, (browser, result.stdout, result.stderr)
assert not leaks, leaks

for browser in BROWSERS:
    for sig in (signal.SIGINT, signal.SIGKILL):
        opened.clear()
        release.clear()
        child = Popen([JAPU, "--browser", browser, "verify", f"http://127.0.0.1:{local.server_port}/slow"],
                      stdout=DEVNULL, stderr=PIPE, text=True)
        if not opened.wait(45):
            child.kill()
            raise AssertionError((browser, "page not requested", child.communicate()[1]))
        assert sessions()[1] - before[1], "control: the browser must be running"
        child.send_signal(sig)
        child.wait(10)
        deadline = time.monotonic() + 10
        while sessions() != before and time.monotonic() < deadline:
            time.sleep(0.2)
        release.set()
        assert sessions() == before, (browser, sig.name, sessions(), before)
print("isolation OK", ",".join(BROWSERS))
