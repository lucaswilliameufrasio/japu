"""MCP stdio check: python3 tests/mcp.py after cargo build --release (or JAPU=path)."""
import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from subprocess import PIPE, Popen
from threading import Thread


class Fixture(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.end_headers()
        self.wfile.write(Path("examples/formulario/index.html").read_bytes())

    def log_message(self, *args):
        pass


browser = os.getenv("BROWSER_TEST", "firefox")
server = Popen([os.getenv("JAPU", "target/release/japu"), "mcp"], stdin=PIPE, stdout=PIPE, text=True)
counter = 0


def send(method, params=None, notify=False):
    global counter
    message = {"jsonrpc": "2.0", "method": method}
    if params is not None:
        message["params"] = params
    if not notify:
        counter += 1
        message["id"] = counter
    server.stdin.write(json.dumps(message) + "\n")
    server.stdin.flush()
    if notify:
        return None
    line = server.stdout.readline()
    reply = json.loads(line)
    assert reply["id"] == counter, reply
    return reply, len(line.encode())


def tool(name, **arguments):
    reply, _ = send("tools/call", {"name": name, "arguments": arguments})
    result = reply["result"]
    text = result["content"][0]["text"]
    print(f"--- {name}: isError={result['isError']}\n{text}")
    return result["isError"], text


with ThreadingHTTPServer(("127.0.0.1", 0), Fixture) as http:
    Thread(target=http.serve_forever, daemon=True).start()
    url = f"http://127.0.0.1:{http.server_port}/"
    try:
        reply, _ = send("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                       "clientInfo": {"name": "test", "version": "0"}})
        assert reply["result"]["protocolVersion"] == "2025-06-18"
        assert reply["result"]["serverInfo"]["name"] == "japu"
        send("notifications/initialized", notify=True)
        reply, size = send("tools/list")
        names = [t["name"] for t in reply["result"]["tools"]]
        assert names == ["doctor", "verify", "run"], names
        assert size < 1200, size
        print(f"tools/list: {size} bytes")
        error, text = tool("doctor", browser=browser)
        assert not error and text.startswith("OK:"), text
        error, text = tool("verify", url=url, browser=browser, checks=["axe"], failures_only=True)
        assert not error and text.endswith("PASS"), text
        steps = [["fill", "#name", "Ana"], ["click", "#submit"], ["expect", "#result", "Olá, Bia"]]
        error, text = tool("run", url=url, browser=browser, steps=steps)
        assert error and text.endswith("FAIL"), text
        steps[-1][2] = "Olá, Ana"
        error, text = tool("run", url=url, browser=browser, steps=steps)
        assert not error and text.endswith("PASS"), text
        error, text = tool("verify", url="http://example.org/")
        assert error and text.startswith("ERROR"), text
        reply, _ = send("nope")
        assert reply["error"]["code"] == -32601
    finally:
        server.stdin.close()
        assert server.wait(timeout=10) == 0
        http.shutdown()
print("OK")
