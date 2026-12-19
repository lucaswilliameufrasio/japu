"""Run against a local debug build with the runtime and axe-core installed."""
import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
from threading import Thread


class Fixture(BaseHTTPRequestHandler):
    def do_HEAD(self):
        assert self.path == "/missing"
        self.send_response(404)
        self.end_headers()

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.end_headers()
        html = Path("examples/formulario/index.html").read_text()
        if self.path == "/bad":
            html += '<a href="/missing">Broken</a><a href="https://example.org/">External</a><img src="data:,">'
        self.wfile.write(html.encode())


with TemporaryDirectory() as tmp, ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as server:
    Thread(target=server.serve_forever, daemon=True).start()
    base = Path(tmp) / "base.json"
    png = Path(tmp) / "image.png"

    def check(path, code, *args):
        p = run([os.getenv("JAPU", "target/debug/japu"), "--browser",
                 os.getenv("BROWSER_TEST", "firefox"), "verify",
                 f"http://127.0.0.1:{server.server_port}/{path}", "--json", *args],
                capture_output=True, timeout=60)
        assert p.returncode == code, (p.stdout, p.stderr)
        result = json.loads(p.stdout)
        assert result["exit"] == code
        assert result["status"] == ["PASS", "FAIL", "ERROR"][code]
        return p.stdout, result

    try:
        data, result = check("", 0, "--axe", "--metrics", "--links", "--screenshot", png)
        assert png.read_bytes().startswith(b"\x89PNG\r\n\x1a\n")
        assert png.stat().st_mode & 0o777 == 0o600
        assert "axe violações=0" in result["lines"] and b"ttfb_ms=" in data
        base.write_bytes(data)
        data, result = check("bad", 1, "--axe", "--links", "--diff", base, "--failures-only")
        assert b"+ links=1 falhas=1 ignorados=1" in data and b"HTTP=404" in data
        assert b"+   axe image-alt" in data and b"example.org" not in data
        data, result = check("index.html", 1, "--tokens", "128")
        assert len(data) <= 128 and result["truncated"]
        base.write_bytes(data)
        check("", 2, "--diff", base)
        check("", 2, "--screenshot", png)
        assert check("", 0, "--failures-only")[1]["lines"] == []
    finally:
        server.shutdown()
