<img src="assets/japu.svg" width="96" alt="">

# Japu

**Japu is a terminal tool that opens your local application in a real browser
and reports interface problems as text.** It is for frontend developers and
for coding agents that need to check a change before shipping it.

Imagine you changed a form. The project builds and the page responds with HTTP
200. But the save button ends up off-screen on mobile. With the local server
running, run:

```sh
japu verify http://localhost:3000
```

This is the real output of Japu 0.3.2 on this repository's example form, which
has that defect (`cortado` means clipped, `requisições` means requests):

```text
1440x900 OK
768x1024 OK
390x844 overflow=110px cobertos=0 cortados=2 vazia=false sem-nome=0 contraste=0
  overflow html>:nth-child(2)>:nth-child(1)>:nth-child(2)
  cortado html>:nth-child(2)>:nth-child(1)>:nth-child(2)>:nth-child(2)
  cortado html>:nth-child(2)>:nth-child(1)>:nth-child(2)>:nth-child(3)
HTTP=200 requisições=1 falhas=0 console=0 JS=0
FAIL
```

Japu measures the page at three sizes. Here the phone screen was 110 px short,
and the selectors point to the form, the field and the button. To also check whether the
form works, use `run` to fill fields, click, and verify the confirmation
message.

**[Try the example form](docs/primeiros-passos.md)** ·
[Installation](docs/install.md) · [Commands](#commands) ·
[Diagnostics](#diagnostics) · [Benchmark](benchmarks/README.md) ·
[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [MIT License](LICENSE)

## Why use Japu?

- **When changing CSS**, find covered or clipped controls, low-contrast text,
  and pages with horizontal scrolling. The report includes CSS selectors to
  locate the elements in the browser.
- **When changing behavior**, replay a sequence of actions with fake data. The
  page may show the expected confirmation and still fail because of a request
  with an error or a JavaScript exception.
- **When working with an agent**, share a short terminal summary. For these
  checks, no screenshots, extensions, or always-on browser tool server (MCP)
  are required.

Each navigation command opens an isolated session in Firefox, Brave, Chromium,
or Google Chrome and closes it when finished. Japu uses
[agent-browser](https://agent-browser.dev/) via WebDriver BiDi or CDP.

## Why “Japu”?

The [japu (*Psarocolius decumanus*)](https://www.wikiaves.com.br/wiki/japu)
is a Brazilian bird with a distinctive call. The association with the tool is
auditory: just as you can recognize the bird by its call without seeing it,
you can identify a page failure from what Japu writes in the terminal.

## Installation

On GNU/Linux x86-64 or ARM64, use one of the browsers below, Bubblewrap at
`/usr/bin`, and permission for user and process namespaces. On macOS arm64 or
x86-64, isolation uses Seatbelt (`sandbox-exec`) and browsers live in
`/Applications`. Japu works without an MCP server, profile, or harness marker.

To install the published binary and its runtime without compiling or changing
system packages:

```sh
curl -fsSL https://github.com/lucaswilliameufrasio/japu/releases/download/v0.3.2/install.sh -o japu-install.sh
bash japu-install.sh
```

The installer selects `japu-linux-x86_64`, `japu-linux-aarch64`,
or `japu-macos-aarch64`, verifies the published SHA-256
checksums, installs into `~/.local/share/japu`, copies the platform runtime
next to it, and links `~/.local/bin/japu`. Read the
[installation, Cargo, and Homebrew guide](docs/install.md) before running it and
for requirements and limits. To build from source:

```sh
git clone https://github.com/lucaswilliameufrasio/japu.git
cd japu
arch=$(node -p process.arch)
npm install --ignore-scripts --no-save --no-package-lock --no-fund --prefix ./target/runtime "@agent-browser/cli-linux-${arch}-gnu@0.45.1" axe-core@4.14.1
cargo build --release --locked
export PATH="$PWD/target/release:$PATH"
japu doctor
```

On macOS, use `@agent-browser/cli-darwin-arm64` instead of `cli-linux-${arch}-gnu`. With Firefox installed, look for
`OK: Bubblewrap, TCP local, /usr/bin/firefox e agent-browser 0.45.1` on Linux
or `OK: Seatbelt, TCP local, /Applications/Firefox.app/Contents/MacOS/firefox e agent-browser 0.45.1` on macOS. For another browser, use `japu --browser brave doctor`,
`japu --browser chromium doctor`, or `japu --browser chrome doctor`, keeping the
option before the command.

The `export` applies to the current terminal. `cargo clean` also deletes the
local engine. To use `japu` in other terminals, create a symbolic link to
`target/release/japu` after `cargo build --release --locked`. Keep
`target/runtime` next to `target/release`.

- `firefox` (default): `/usr/bin/firefox`, version 150+.
- `brave`: installation at `/opt/brave-bin`, `/opt/brave.com/brave`, or `/usr/bin`.
- `chromium`: `/usr/bin/chromium` or `/usr/bin/chromium-browser`. If missing,
  uses the newest Chrome for Testing version already available in Playwright's
  default cache. Only that distribution's folder is mounted read-only.
- `chrome`: Google Chrome at `/opt/google/chrome/chrome` or a system launcher in
  `/usr/bin`.

On macOS, the paths are under `/Applications` (see [macOS](docs/macos.md)):

- `firefox` (default): `/Applications/Firefox.app/Contents/MacOS/firefox`.
- `chrome`: `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome`.
- `brave`: `/Applications/Brave Browser.app/Contents/MacOS/Brave Browser`.
- `chromium`: `/Applications/Chromium.app/Contents/MacOS/Chromium`.

`doctor` reports the selected executable and tests opening a TCP connection on
loopback. If the harness sandbox denies sockets, the check exits with code 2.
Run it in an environment that permits local testing. For macOS and the Safari block,
see [docs/macos.md](docs/macos.md).

## Commands

| Command | Result |
|---|---|
| `doctor` | Checks isolation, versions, and local TCP without navigating. |
| `inspect URL` | Up to 16 references with abbreviated role and name. |
| `audit URL` | Measures at 1440×900. With `--responsive`, also resizes to 768×1024 and 390×844. |
| `verify URL` | Responsive audit with `PASS` (0) or `FAIL` (1). |
| `run URL` | Reads steps from standard input, runs the journey once, and applies `verify` to the final state. |

Example for a page with a `#name` field, a `#submit` button, and a `#result`
output:

```sh
japu run http://localhost:3000 <<'JSON'
[["fill","#name","Ana"],["click","#submit"],["expect","#result","Olá, Ana"]]
JSON
```

Up to 20 steps and 16 KiB per input. Use unique CSS selectors and fake data:
values may appear in the engine process arguments. The last step must be
`expect` (a visible text fragment within up to 3 s). If the expectation fails,
the exit code is 1. `click` and `fill` can change data in the application.

## What does a `PASS` prove?

In `verify`, none of the automatic checks detected a failure during the
session. In `run`, the text expectations were also met. The interaction happens
once; only the final state is resized. A confirmation on screen by itself does
not prove that the server saved the data.

Japu errors return 2. Isolation itself (Bubblewrap on Linux, Seatbelt on
macOS) may fail before Japu starts; check for `PASS` or `FAIL` in `verify` and
`run`. `audit` is informational. `verify`
fails horizontal overflow, controls partially outside the width, a center
covered by another element (except `inert` controls, such as those behind a
modal), an apparently empty page, unlabeled controls,
insufficient contrast, JS errors, error messages in the console, and HTTP
requests without a 2xx/3xx status. These are heuristics over the main document
after load, fonts, and two frames per size. Network and errors are aggregated
across the session. In-flight requests may count as failures; late content may
not be observed. It does not replace journey tests, visual review, or a WCAG
audit.

## Diagnostics

See [advanced options](docs/opcoes.md) (in Portuguese) for before/after
comparison, token budgets, structured output, axe-core, link checks, lab
metrics, and on-demand screenshots. Typical local usage:

```sh
japu verify http://localhost:3000 --json > before.json
japu verify http://localhost:3000 --diff before.json --failures-only
japu verify http://localhost:3000 --axe --links --metrics
```

For harnesses without terminal access there is an opt-in
[MCP stdio mode](docs/mcp.md) (`japu mcp`, in Portuguese) exposing `doctor`,
`verify` and `run`. Prefer the CLI when a shell is available: MCP tool
schemas take context in every session.

The report includes up to six structural CSS selectors per screen size. The
overflow selector is a candidate for investigation. Identifiers, classes, and
DOM text stay out of the selectors. HTTP failures include method, status, and
category. JS exceptions include class and position when available. Arbitrary
messages and URLs are not reproduced.

For contrast, Japu uses 4.5:1 for regular text and 3:1 for large text
(24 px or 18.667 px bold). The measurement walks ancestor styles until it
finds a solid background color. Gradients, partial transparency, and unknown
backgrounds may produce `contraste indeterminado`, which is a warning.
Overlaps, pseudo-elements, images, keyboard navigation, and screen readers
require complementary validation. Name checking considers common labels and
attributes and does not implement the full W3C algorithm.

## Scope

- Japu respects terminal permissions and does not manage profiles. Each call
  creates a Bubblewrap environment with isolated processes, `/tmp` in memory,
  a clean environment, and system files mounted read-only. On macOS, isolation
  uses Seatbelt, with the differences described in [docs/macos.md](docs/macos.md).
  The browser does not receive the home folder, the project, or the user's
  sockets. If isolation fails, there is no fallback execution outside it.
- HTTP on `localhost` or `127.0.0.1`, without query, fragment, or credentials.
  The network is shared with the host to reach the local server. The browser's
  domain list restricts the host, not the port; it does not replace a
  firewall. Use local test applications; dependencies on other hosts may fail.
- Each call uses a unique directory and socket and closes the browser at the
  end. 30 s limit per engine command and expiration after 45 s of inactivity.
- Diagnostic output omits URLs, headers, and raw messages. Accessible names in
  `inspect` are page data, potentially sensitive and untrusted. Use `audit` or
  `verify` if you only want metrics.

## Local validation

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo test --locked
python3 tests/firefox.py
python3 tests/firefox.py brave
python3 tests/firefox.py chromium
python3 tests/options.py
python3 tests/install.py
cargo build --release --locked && python3 tests/mcp.py
python3 tests/isolation.py
```

The integration test starts a local HTTP server on a random port and requires
the same environment as `doctor`. It checks inspection, passing and failing
with deliberate errors, without depending on an external application. It also
tests simulated variables from four harnesses with no MCP in PATH. This does
not verify each application's permissions in a native session.
