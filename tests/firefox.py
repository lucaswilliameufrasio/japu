"""Integration check: run with python3 tests/firefox.py after cargo build."""
from http.server import BaseHTTPRequestHandler, HTTPServer
from threading import Thread
import subprocess
import sys

browser = sys.argv[1] if len(sys.argv) > 1 else "firefox"


class Fixture(BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(500 if self.path == "/api" else 200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        html = """<!doctype html><button onclick="document.querySelector('output').textContent=document.querySelector('input').value">Salvar</button><input aria-label="Nome" value="PRIVATE_TEST"><output></output>
                  <link rel="icon" href="data:,">"""
        if self.path == "/empty":
            html = '<!doctype html><input type="hidden"><svg hidden style="display:none"></svg>'
        if self.path == "/bad":
            html += """<style>body{margin:0;min-width:500px}</style>
                       <script>fetch('/api');console.error('PRIVATE_TEST');
                       throw Error('PRIVATE_TEST')</script>"""
        if self.path == "/labels":
            html += '<button>Token PRIVATE_TEST</button><button>ana@example.com</button>'
        if self.path == "/covered":
            html += '<div style="position:fixed;inset:0;background:black"></div>'
        if self.path == "/modal":
            # controles inertes atrás de um modal não recebem foco nem clique: não estão "cobertos"
            html = ('<!doctype html><link rel="icon" href="data:,"><div inert><button>Pausar</button>'
                    '<input aria-label="Nome"></div><div role="dialog" style="position:fixed;inset:0;'
                    'background:#123;color:#fff"><button>Voltar</button></div>')
        if self.path == "/a11y":
            html += '<button id="PRIVATE_TEST"></button><p style="background:white;color:#aaa">PRIVATE_TEST</p>'
        if self.path == "/large":
            html += '<p style="background:white;color:#888;font-size:24px">Texto</p>'
        if self.path == "/gradient":
            html += '<p style="background:linear-gradient(red,blue)">Texto</p>'
        self.wfile.write(html.encode())


def check(cmd, path, code, *expected, steps=None, markers=None):
    url = f"http://127.0.0.1:{server.server_port}{path}"
    result = subprocess.run(["target/debug/japu", "--browser", browser, cmd, url], capture_output=True,
                            text=True, timeout=60, input=steps, env=markers)
    print(result.stdout, result.stderr)
    assert result.returncode == code
    assert "PRIVATE_TEST" not in result.stdout + result.stderr
    assert "ana@example.com" not in result.stdout
    for fragment in expected:
        assert fragment in result.stdout, fragment


with HTTPServer(("127.0.0.1", 0), Fixture) as server:
    Thread(target=server.serve_forever, daemon=True).start()
    try:
        check("inspect", "/", 0, "Salvar")
        check("inspect", "/labels", 0, "[omitido]")
        check("verify", "/empty", 1, "vazia=true")
        check("verify", "/covered", 1, "cobertos=2", "coberto html>:nth-child(")
        check("verify", "/modal", 0, "PASS")
        check("verify", "/a11y", 1, "sem-nome=1 contraste=1", "contraste 2.32:1")
        check("verify", "/large", 0, "PASS")
        check("verify", "/gradient", 0, "contraste indeterminado:")
        # Synthetic environments only: no MCP executable on the test PATH.
        if browser == "firefox":
            for marker in ["OPENCODE", "CLAUDECODE", "CODEX_THREAD_ID", "GROK_SESSION_ID"]:
                check("verify", "/", 0, "PASS", markers={"PATH": "/nonexistent", marker: "fixture"})
        check("run", "/", 0, "3 expect", "PASS",
              steps='[["fill","input","Ana"],["click","button"],["expect","output","Ana"]]')
        check("run", "/", 1, "FAIL", steps='[["expect","button","Ausente"]]')
        check("verify", "/", 0, "1440x900", "768x1024", "390x844", "PASS")
        check("verify", "/bad", 1, "390x844 overflow=110px", "falhas=1",
              "console=1", "JS=1", "GET 500", "JS Error linha=", "FAIL")
    finally:
        server.shutdown()
