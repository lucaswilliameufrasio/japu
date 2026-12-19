#!/usr/bin/env python3
"""Benchmark local e reproduzível do Japu sobre examples/formulario.

Mede tokens o200k_base, tempo de parede e pico de RSS do `japu` instalado no
PATH. Opcionalmente compara o texto de `japu inspect` com o snapshot completo
do agent-browser em uma sessão descartável. Não lê segredos nem modifica o
repositório.
"""

from __future__ import annotations

import argparse
import functools
import http.server
import json
import os
import platform
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXAMPLE_DIR = ROOT / "examples" / "formulario"
JOURNEY = [
    ["fill", "#name", "Ana"],
    ["click", "#submit"],
    ["expect", "#result", "Olá, Ana"],
]
JOURNEY_INPUT = json.dumps(JOURNEY, ensure_ascii=False) + "\n"
SAMPLE_INTERVAL_S = 0.02
AGENT_BROWSER_RELATIVE = Path(
    "runtime/node_modules/@agent-browser/cli-linux-x64-gnu/bin/agent-browser"
)


class SetupError(RuntimeError):
    """Problema de ambiente ou dependência (código de saída 2)."""


class BenchmarkError(RuntimeError):
    """Código, veredito, marcador ou medição fora do esperado (código 1)."""


class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, format: str, *args: object) -> None:  # noqa: A002
        return


def find_japu(value: str) -> str:
    path = Path(value).expanduser()
    if os.sep in value:
        if path.is_file() and os.access(path, os.X_OK):
            return str(path.resolve())
        raise SetupError(f"japu não encontrado ou sem permissão de execução: {value}")
    found = shutil.which(value)
    if not found:
        raise SetupError(
            "japu não encontrado no PATH; use --japu /caminho/para/japu "
            "ou instale conforme o README"
        )
    return str(Path(found).resolve())


def find_agent_browser(japu_path: str, explicit: str | None) -> Path | None:
    if explicit:
        path = Path(explicit).expanduser()
        if path.is_file() and os.access(path, os.X_OK):
            return path.resolve()
        return None
    candidate = Path(japu_path).resolve().parent.parent / AGENT_BROWSER_RELATIVE
    if candidate.is_file() and os.access(candidate, os.X_OK):
        return candidate
    found = shutil.which("agent-browser")
    return Path(found) if found else None


def load_tokenizer():
    try:
        import tiktoken
    except ImportError as exc:
        raise SetupError(
            "tiktoken não está disponível; execute com "
            "`uv run --no-project --with tiktoken==0.14.0 python3 benchmarks/run.py` "
            "ou em um ambiente Python que já tenha tiktoken"
        ) from exc
    try:
        encoder = tiktoken.get_encoding("o200k_base")
    except Exception as exc:  # rede/cache ausente ou versão incompatível
        raise SetupError(
            f"não foi possível carregar o codificador o200k_base: {exc}"
        ) from exc
    return encoder, getattr(tiktoken, "__version__", "desconhecida")


def count_tokens(encoder, text: str) -> int:
    return len(encoder.encode(text, disallowed_special=()))


def _proc_info(pid: int) -> tuple[int, int, int] | None:
    try:
        with open(f"/proc/{pid}/stat", encoding="utf-8", errors="replace") as handle:
            stat = handle.read()
    except OSError:
        return None
    end = stat.rfind(")")
    if end < 0:
        return None
    fields = stat[end + 2 :].split()
    if len(fields) < 4:
        return None
    try:
        ppid = int(fields[1])
        sid = int(fields[3])
    except ValueError:
        return None
    rss_kib = 0
    try:
        with open(
            f"/proc/{pid}/status", encoding="utf-8", errors="replace"
        ) as status:
            for line in status:
                if line.startswith("VmRSS:"):
                    parts = line.split()
                    if len(parts) >= 2:
                        rss_kib = int(parts[1])
                    break
    except (OSError, ValueError):
        pass
    return ppid, sid, rss_kib


def process_tree_rss_kib(root_pid: int) -> int:
    """Soma VmRSS (KiB) do processo e descendentes da sessão criada por setsid."""
    try:
        names = os.listdir("/proc")
    except OSError:
        return 0
    info: dict[int, tuple[int, int, int]] = {}
    for name in names:
        if not name.isdigit():
            continue
        pid = int(name)
        parsed = _proc_info(pid)
        if parsed is not None:
            info[pid] = parsed
    children: dict[int, list[int]] = {}
    roots = {root_pid}
    for pid, (ppid, sid, _rss) in info.items():
        children.setdefault(ppid, []).append(pid)
        if sid == root_pid:
            roots.add(pid)
    seen: set[int] = set()
    stack = list(roots)
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        stack.extend(children.get(current, ()))
    return sum(info[pid][2] for pid in seen if pid in info)


def measure_command(
    cmd: list[str],
    *,
    input_text: str | None,
    timeout: float,
    cwd: Path,
) -> dict[str, object]:
    """Executa um comando e coleta código, saída, tempo e picos de RSS."""
    with (
        tempfile.TemporaryFile() as fin,
        tempfile.TemporaryFile() as fout,
        tempfile.TemporaryFile() as ferr,
    ):
        if input_text is not None:
            fin.write(input_text.encode("utf-8"))
            fin.seek(0)
        start = time.perf_counter()
        proc = subprocess.Popen(
            cmd,
            stdin=fin if input_text is not None else subprocess.DEVNULL,
            stdout=fout,
            stderr=ferr,
            cwd=str(cwd),
            start_new_session=True,
        )
        peak_tree_kib = 0
        timed_out = False
        status = 0
        usage = None
        while True:
            sample = process_tree_rss_kib(proc.pid)
            if sample > peak_tree_kib:
                peak_tree_kib = sample
            wpid, status, usage = os.wait4(proc.pid, os.WNOHANG)
            if wpid == proc.pid:
                break
            if time.perf_counter() - start > timeout:
                timed_out = True
                try:
                    os.killpg(proc.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                _, status, usage = os.wait4(proc.pid, 0)
                break
            time.sleep(SAMPLE_INTERVAL_S)
        elapsed = time.perf_counter() - start
        code = os.waitstatus_to_exitcode(status)
        proc.returncode = code
        if usage is None:
            raise BenchmarkError("rusage indisponível para o processo")
        if peak_tree_kib <= 0:
            peak_tree_kib = int(usage.ru_maxrss)
        fout.seek(0)
        ferr.seek(0)
        stdout = fout.read().decode("utf-8", "replace")
        stderr = ferr.read().decode("utf-8", "replace")
        return {
            "code": code,
            "stdout": stdout,
            "stderr": stderr,
            "time_s": elapsed,
            "peak_rss_kib": int(peak_tree_kib),
            "timed_out": timed_out,
        }


def detect_verdict(text: str) -> str | None:
    lines = [line.strip() for line in text.splitlines() if line.strip()]
    markers = [line for line in lines if line in ("PASS", "FAIL")]
    if not markers:
        return None
    if len(markers) == 1 and lines and lines[-1] == markers[0]:
        return markers[0]
    return "INVALIDO"


def build_cases(base_url: str) -> list[dict[str, object]]:
    return [
        {
            "name": "inspect",
            "args": ["inspect", f"{base_url}/"],
            "input": None,
            "expected_code": 0,
            "expected_verdict": None,
            "required": ["referências"],
        },
        {
            "name": "verify",
            "args": ["verify", f"{base_url}/"],
            "input": None,
            "expected_code": 0,
            "expected_verdict": "PASS",
            "required": ["390x844 OK", "HTTP=200"],
        },
        {
            "name": "run",
            "args": ["run", f"{base_url}/"],
            "input": JOURNEY_INPUT,
            "expected_code": 0,
            "expected_verdict": "PASS",
            "required": ["1 fill", "2 click", "3 expect", "HTTP=200"],
        },
        {
            "name": "verify_fail",
            "args": ["verify", f"{base_url}/index.html"],
            "input": None,
            "expected_code": 1,
            "expected_verdict": "FAIL",
            "required": ["390x844 overflow=110px", "HTTP=200"],
        },
    ]


def validate_case(name: str, case: dict[str, object], result: dict[str, object]) -> None:
    text = str(result["stdout"]) + str(result["stderr"])
    verdict = detect_verdict(text)
    problems: list[str] = []
    if result["timed_out"]:
        problems.append("tempo esgotado")
    if result["code"] != case["expected_code"]:
        problems.append(
            f"código {result['code']} (esperado {case['expected_code']})"
        )
    if verdict != case["expected_verdict"]:
        problems.append(
            f"veredito {verdict!r} (esperado {case['expected_verdict']!r})"
        )
    for fragment in case["required"]:
        if fragment not in text:
            problems.append(f"trecho ausente: {fragment!r}")
    if problems:
        raise BenchmarkError(
            f"caso {name}: " + "; ".join(problems)
            + f"\n--- stdout ---\n{result['stdout']}"
            + f"--- stderr ---\n{result['stderr']}"
        )


def run_plain(
    cmd: list[str],
    *,
    timeout: float,
    env: dict[str, str],
    cwd: Path,
) -> tuple[int, str, str]:
    proc = subprocess.Popen(
        cmd,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        errors="replace",
        env=env,
        cwd=str(cwd),
        start_new_session=True,
    )
    try:
        stdout, stderr = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        proc.communicate()
        raise BenchmarkError(f"tempo esgotado ao executar {cmd[0]}")
    return proc.returncode, stdout, stderr


def snapshot_comparison(
    *,
    agent_browser: Path,
    url: str,
    timeout: float,
) -> dict[str, object]:
    """Roda agent-browser snapshot em uma sessão descartável (somente Firefox)."""
    firefox = Path("/usr/bin/firefox")
    if not firefox.is_file():
        found = shutil.which("firefox")
        if not found:
            return {
                "available": False,
                "reason": "Firefox não encontrado em /usr/bin/firefox",
            }
        firefox = Path(found)
    tmp = Path(tempfile.mkdtemp(prefix="japu-bench-snapshot-"))
    socket_dir = tmp / "s"
    socket_dir.mkdir()
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": str(tmp),
        "TMPDIR": str(tmp),
        "AGENT_BROWSER_SOCKET_DIR": str(socket_dir),
        "XDG_CACHE_HOME": str(tmp / "cache"),
        "XDG_CONFIG_HOME": str(tmp / "config"),
        "XDG_DATA_HOME": str(tmp / "data"),
        "XDG_STATE_HOME": str(tmp / "state"),
    }
    session = f"japu-bench-{os.getpid()}"
    base = [str(agent_browser), "--session", session]
    snapshot_text = ""
    main_error: Exception | None = None
    close_code: int | None = None
    close_error: Exception | None = None
    try:
        code, _out, err = run_plain(
            base
            + [
                "--engine",
                "firefox",
                "--executable-path",
                str(firefox),
                "--allowed-domains",
                "127.0.0.1",
                "--idle-timeout",
                "45s",
                "open",
                url,
            ],
            timeout=timeout,
            env=env,
            cwd=tmp,
        )
        if code != 0:
            raise BenchmarkError(f"agent-browser open retornou {code}: {err.strip()}")
        code, out, err = run_plain(
            base + ["snapshot"], timeout=timeout, env=env, cwd=tmp
        )
        if code != 0:
            raise BenchmarkError(f"agent-browser snapshot retornou {code}: {err.strip()}")
        snapshot_text = out
        if not snapshot_text.strip():
            raise BenchmarkError("agent-browser snapshot retornou saída vazia")
    except Exception as exc:  # noqa: BLE001 - comparação opcional deve reportar motivo
        main_error = exc
    finally:
        try:
            close_code, _close_out, close_err = run_plain(
                base + ["close"], timeout=min(timeout, 20.0), env=env, cwd=tmp
            )
            if close_code != 0:
                close_error = BenchmarkError(
                    f"agent-browser close retornou {close_code}: {close_err.strip()}"
                )
        except Exception as exc:  # noqa: BLE001
            close_error = exc
        shutil.rmtree(tmp, ignore_errors=True)
    if main_error is not None:
        raise main_error
    if close_error is not None:
        raise close_error
    if close_code != 0:
        raise BenchmarkError(f"agent-browser close retornou {close_code}")
    return {
        "available": True,
        "agent_browser": str(agent_browser),
        "snapshot_text": snapshot_text,
    }


def short_commit() -> str | None:
    try:
        result = subprocess.run(
            ["git", "-C", str(ROOT), "rev-parse", "--short=7", "HEAD"],
            capture_output=True,
            text=True,
            timeout=5,
        )
        if result.returncode == 0:
            return result.stdout.strip()
    except (OSError, subprocess.SubprocessError):
        pass
    return None


def platform_summary() -> str:
    return f"{platform.system()} {platform.release()} {platform.machine()}"


def summarize_case(
    case: dict[str, object],
    runs: list[dict[str, object]],
    encoder,
) -> dict[str, object]:
    tokens = [int(run["tokens"]) for run in runs]
    times = [float(run["time_s"]) for run in runs]
    rss = [int(run["peak_rss_kib"]) for run in runs]
    if len(set(tokens)) == 1:
        token_value: int | str = tokens[0]
    else:
        token_value = f"{min(tokens)}-{max(tokens)}"
    return {
        "name": str(case["name"]),
        "executed_command": [str(part) for part in case["executed"]],
        "stdin": case["input"],
        "expected_code": case["expected_code"],
        "expected_verdict": case["expected_verdict"],
        "code": int(runs[0]["code"]),
        "verdict": detect_verdict(str(runs[0]["stdout"]) + str(runs[0]["stderr"])),
        "tokens": token_value,
        "tokens_per_run": tokens,
        "time_s_median": round(statistics.median(times), 3),
        "time_s_min": round(min(times), 3),
        "time_s_max": round(max(times), 3),
        "peak_rss_kib_max": max(rss),
        "peak_rss_kib_runs": rss,
    }


def run_benchmark(args: argparse.Namespace) -> int:
    if not EXAMPLE_DIR.is_dir():
        raise SetupError(f"diretório de exemplo não encontrado: {EXAMPLE_DIR}")
    encoder, tiktoken_version = load_tokenizer()
    japu_path = find_japu(args.japu)
    agent_browser = find_agent_browser(japu_path, args.agent_browser)
    generated_at = datetime.now(timezone.utc).isoformat(timespec="seconds")
    commit = short_commit()

    handler = functools.partial(QuietHandler, directory=str(EXAMPLE_DIR))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    base_url = f"http://127.0.0.1:{server.server_port}"
    results: list[dict[str, object]] = []
    try:
        for case in build_cases(base_url):
            executed = [japu_path, "--browser", args.browser, *case["args"]]
            case["executed"] = executed
            runs: list[dict[str, object]] = []
            for _ in range(args.runs):
                result = measure_command(
                    executed,
                    input_text=case["input"],
                    timeout=args.timeout,
                    cwd=ROOT,
                )
                validate_case(str(case["name"]), case, result)
                text = str(result["stdout"]) + str(result["stderr"])
                result["tokens"] = count_tokens(encoder, text)
                runs.append(result)
            results.append(summarize_case(case, runs, encoder))

        snapshot: dict[str, object] | None = None
        if args.snapshot:
            if args.browser != "firefox":
                snapshot = {
                    "available": False,
                    "reason": "comparação de snapshot só é feita com o navegador Firefox",
                }
            elif agent_browser is None:
                snapshot = {
                    "available": False,
                    "reason": "agent-browser não encontrado ao lado do japu nem no PATH",
                }
            else:
                try:
                    raw = snapshot_comparison(
                        agent_browser=agent_browser,
                        url=f"{base_url}/",
                        timeout=args.timeout,
                    )
                except Exception as exc:  # noqa: BLE001
                    snapshot = {"available": False, "reason": str(exc)}
                else:
                    if raw.get("available"):
                        snapshot_text = str(raw["snapshot_text"])
                        snapshot_tokens = count_tokens(encoder, snapshot_text)
                        inspect_case = next(
                            (item for item in results if item["name"] == "inspect"),
                            None,
                        )
                        inspect_tokens = (
                            inspect_case["tokens"] if inspect_case is not None else None
                        )
                        snapshot = {
                            "available": True,
                            "agent_browser": raw["agent_browser"],
                            "command": [
                                str(agent_browser),
                                "--session",
                                f"japu-bench-{os.getpid()}",
                                "snapshot",
                            ],
                            "tokens": snapshot_tokens,
                            "inspect_tokens": inspect_tokens,
                            "ratio_snapshot_over_inspect": (
                                round(snapshot_tokens / inspect_tokens, 3)
                                if isinstance(inspect_tokens, int)
                                and inspect_tokens > 0
                                else None
                            ),
                        }
                    else:
                        snapshot = raw
    finally:
        server.shutdown()
        server.server_close()
        thread.join(timeout=5)

    payload: dict[str, object] = {
        "ok": True,
        "commit": commit,
        "generated_at_utc": generated_at,
        "platform": platform_summary(),
        "python": platform.python_version(),
        "japu_path": japu_path,
        "browser": args.browser,
        "encoder": "o200k_base",
        "tiktoken_version": tiktoken_version,
        "runs": args.runs,
        "sample_interval_s": SAMPLE_INTERVAL_S,
        "rss_metric": (
            "maior soma de VmRSS (KiB) da árvore de processos da execução, "
            "amostrada a cada 20 ms; inclui o navegador e é um limite inferior"
        ),
        "cases": results,
        "snapshot": snapshot,
    }

    if args.json:
        print(json.dumps(payload, ensure_ascii=False, indent=2))
        return 0

    print(f"commit: {commit or 'desconhecido'}")
    print(f"data_utc: {generated_at}")
    print(f"japu: {japu_path} (navegador={args.browser})")
    print(f"codificador: o200k_base (tiktoken {tiktoken_version})")
    print(f"plataforma: {platform_summary()}")
    print(f"execucoes_por_caso: {args.runs}")
    print()
    headers = [
        "caso",
        "codigo",
        "veredito",
        "tokens",
        "tempo_med_s",
        "rss_pico_mib",
    ]
    rows: list[list[str]] = []
    for item in results:
        verdict = item["verdict"] if item["verdict"] is not None else "-"
        rows.append(
            [
                str(item["name"]),
                str(item["code"]),
                str(verdict),
                str(item["tokens"]),
                f"{item['time_s_median']:.2f}",
                f"{int(item['peak_rss_kib_max']) / 1024:.1f}",
            ]
        )
    widths = [
        max(len(headers[index]), *(len(row[index]) for row in rows))
        for index in range(len(headers))
    ]
    print(
        "  ".join(
            headers[index].ljust(widths[index]) for index in range(len(headers))
        )
    )
    for row in rows:
        print(
            "  ".join(
                row[index].ljust(widths[index]) for index in range(len(headers))
            )
        )
    print()
    if snapshot is not None:
        if snapshot.get("available"):
            snapshot_tokens = int(snapshot["tokens"])
            inspect_tokens = snapshot.get("inspect_tokens")
            if isinstance(inspect_tokens, int) and inspect_tokens > 0:
                percent = inspect_tokens / snapshot_tokens * 100
                ratio = snapshot_tokens / inspect_tokens
                print(
                    "snapshot_completo: "
                    f"{snapshot_tokens} tokens (agent-browser snapshot, Firefox)"
                )
                print(
                    f"japu_inspect: {inspect_tokens} tokens "
                    f"= {percent:.1f}% do snapshot "
                    f"(snapshot tem {ratio:.2f}x mais tokens)"
                )
            else:
                print(
                    f"snapshot_completo: {snapshot_tokens} tokens "
                    "(agent-browser snapshot, Firefox)"
                )
        else:
            print(f"snapshot_completo: indisponivel ({snapshot.get('reason')})")
        print()
    print("benchmark: OK")
    return 0


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description=(
            "Mede tokens o200k_base, tempo e pico de RSS do Japu instalado "
            "usando examples/formulario."
        )
    )
    parser.add_argument(
        "--japu",
        default="japu",
        help="caminho ou nome do executável japu no PATH (padrão: japu)",
    )
    parser.add_argument(
        "--browser",
        choices=("firefox", "brave", "chromium"),
        default="firefox",
        help="navegador passado a japu (padrão: firefox)",
    )
    parser.add_argument(
        "--runs",
        type=int,
        default=3,
        help="execuções por caso (padrão: 3)",
    )
    parser.add_argument(
        "--timeout",
        type=float,
        default=60.0,
        help="tempo máximo por comando em segundos (padrão: 60)",
    )
    parser.add_argument(
        "--snapshot",
        action="store_true",
        help=(
            "compara o texto de japu inspect com agent-browser snapshot "
            "em sessão descartável (somente Firefox)"
        ),
    )
    parser.add_argument(
        "--agent-browser",
        default=None,
        help="caminho do executável agent-browser (padrão: ao lado do japu ou PATH)",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="imprime o resultado completo em JSON",
    )
    args = parser.parse_args(argv)
    if args.runs < 1:
        parser.error("--runs deve ser >= 1")
    if args.timeout <= 0:
        parser.error("--timeout deve ser > 0")
    return args


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    try:
        return run_benchmark(args)
    except SetupError as exc:
        print(f"erro: {exc}", file=sys.stderr)
        return 2
    except BenchmarkError as exc:
        print(f"erro: {exc}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("erro: interrompido", file=sys.stderr)
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
