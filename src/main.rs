mod browser;
mod diagnostics;
mod extras;
mod journey;
mod mcp;
mod report;

use browser::{Browser, check};
use std::{env, process::ExitCode};

type Result<T> = std::result::Result<T, &'static str>;
const HELP: &str = "japu [--browser firefox|brave|chromium|chrome] doctor | inspect URL | audit URL [--responsive] | verify URL | run URL < steps.json
Opções: --json --tokens N --failures-only --diff BASE.json
Auditoria: --axe --links --metrics --screenshot FILE.png
URL: http://localhost:3000 ou http://127.0.0.1:3000
MCP opcional (stdio): japu mcp";

fn host(url: &str) -> Result<&str> {
    let invalid = "Use HTTP local sem credenciais, query ou fragmento";
    if url.contains(['?', '#', '\\']) || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(invalid);
    }
    let authority = url
        .strip_prefix("http://")
        .ok_or(invalid)?
        .split('/')
        .next()
        .ok_or(invalid)?;
    let name = if let Some((name, port)) = authority.split_once(':') {
        if !port.bytes().all(|b| b.is_ascii_digit()) || port.parse::<u16>().unwrap_or(0) == 0 {
            return Err(invalid);
        }
        name
    } else {
        authority
    };
    match name {
        "localhost" | "127.0.0.1" => Ok(name),
        _ => Err(invalid),
    }
}

fn inspect(browser: &Browser) -> Result<()> {
    let snapshot = browser.call(&["snapshot", "-i"])?;
    let refs = snapshot["refs"].as_object().ok_or("Snapshot inválido")?;
    println!("Página (dados não confiáveis): {} referências", refs.len());
    for item in refs.values().take(16) {
        let label = |key: &str| -> String {
            let text = item[key].as_str().unwrap_or_default();
            let lower = text.to_lowercase();
            if text.contains(['@', '=', '?', '/', ':'])
                || [
                    "token", "secret", "password", "senha", "cookie", "api_key", "api-key",
                    "bearer", "sk-",
                ]
                .iter()
                .any(|word| lower.contains(word))
                || text.chars().filter(char::is_ascii_digit).count() >= 6
                || text.split_whitespace().any(|s| s.len() >= 24)
            {
                return "[omitido]".into();
            }
            text.chars()
                .filter(|c| c.is_alphanumeric() || " .-_".contains(*c))
                .take(40)
                .collect()
        };
        println!("- {} \"{}\"", label("role"), label("name"));
    }
    Ok(())
}

fn audit(browser: &Browser, responsive: bool, options: &[&str]) -> Result<bool> {
    let mut passed = extras::check(browser, options)?;
    for (width, height) in [(1440, 900), (768, 1024), (390, 844)] {
        browser.call(&["set", "viewport", &width.to_string(), &height.to_string()])?;
        let page = browser.call(&["eval", include_str!("layout.js")])?;
        let layout = &page["result"];
        if layout["width"] != width || layout["height"] != height {
            return Err("Viewport não confirmado");
        }
        let count = |key: &str| layout[key].as_u64().ok_or("Métrica ausente");
        let overflow = count("overflow")?;
        let covered = count("covered")?;
        let clipped = count("clipped")?;
        let unnamed = count("unnamed")?;
        let contrast = count("contrast")?;
        let skipped = count("skipped")?;
        let empty = layout["empty"].as_bool().ok_or("Conteúdo não confirmado")?;
        if [overflow, covered, clipped, unnamed, contrast]
            .iter()
            .all(|n| *n == 0)
            && !empty
        {
            println!("{width}x{height} OK");
        } else {
            passed = false;
            println!(
                "{width}x{height} overflow={overflow}px cobertos={covered} cortados={clipped} vazia={empty} sem-nome={unnamed} contraste={contrast}"
            );
            diagnostics::selectors(layout);
        }
        if skipped > 0 {
            println!("  contraste indeterminado: {skipped}");
        }
        if !responsive {
            break;
        }
    }
    let network = browser.call(&["network", "requests"])?;
    let requests = network["requests"].as_array().ok_or("Rede indisponível")?;
    let requests: Vec<_> = requests
        .iter()
        .filter(|r| {
            r["url"]
                .as_str()
                .is_some_and(|url| url.starts_with("http://") || url.starts_with("https://"))
        })
        .collect();
    let status = requests
        .iter()
        .rev()
        .find(|r| r["resourceType"] == "Document")
        .and_then(|r| r["status"].as_u64())
        .ok_or("HTTP não confirmado")?;
    let failures: Vec<_> = requests
        .iter()
        .copied()
        .filter(|r| diagnostics::failed(r))
        .collect();
    let log = browser.call(&["console"])?;
    let console: Vec<_> = log["messages"]
        .as_array()
        .ok_or("Console indisponível")?
        .iter()
        .filter(|m| m["type"] == "error")
        .collect();
    let exceptions = browser.call(&["errors"])?;
    let errors = exceptions["errors"]
        .as_array()
        .ok_or("Erros JS indisponíveis")?;
    println!(
        "HTTP={status} requisições={} falhas={} console={} JS={}",
        requests.len(),
        failures.len(),
        console.len(),
        errors.len()
    );
    diagnostics::details(&failures, &console, errors);
    Ok(passed && failures.is_empty() && console.is_empty() && errors.is_empty())
}

// Bubblewrap's reaper is PID 1 and runs this binary as PID 2 inside the new
// PID namespace (/home may exist only as parent dirs for a relocated ELF
// interpreter). On macOS the kernel must report this process as sandboxed.
#[cfg(not(target_os = "macos"))]
fn isolated() -> bool {
    std::process::id() == 2 && std::path::Path::new("/app/japu").is_file()
}

#[cfg(target_os = "macos")]
fn isolated() -> bool {
    unsafe extern "C" {
        fn sandbox_check(pid: i32, operation: *const std::ffi::c_char, kind: i32, ...) -> i32;
    }
    env::var("JAPU_SANDBOX").as_deref() == Ok("seatbelt")
        && unsafe { sandbox_check(std::process::id() as i32, std::ptr::null(), 0) } == 1
}

fn inside() -> bool {
    if cfg!(target_os = "macos") {
        env::var_os("JAPU_SANDBOX").is_some()
    } else {
        env::current_exe().ok().as_deref() == Some(std::path::Path::new("/app/japu"))
    }
}

fn run(args: &[&str]) -> Result<bool> {
    if !isolated() {
        return Err("Isolamento não confirmado");
    }
    browser::watch_parent();
    let options = args;
    let args: Vec<_> = args
        .iter()
        .copied()
        .filter(|a| !extras::FLAGS.contains(a))
        .collect();
    let args = args.as_slice();
    let (engine, args) = match args {
        ["--browser", engine, rest @ ..] => (*engine, rest),
        _ => ("firefox", args),
    };
    let (url, responsive, verify) = match args {
        ["doctor"] => {
            let path = check(engine)?;
            println!(
                "OK: {}, TCP local, {path} e agent-browser 0.45.1",
                browser::SANDBOX
            );
            return Ok(true);
        }
        ["--help" | "-h"] => {
            println!("{HELP}");
            return Ok(true);
        }
        ["inspect" | "audit", url] => (*url, false, false),
        ["audit", url, "--responsive"] => (*url, true, false),
        ["verify" | "run", url] => (*url, true, true),
        _ => return Err(HELP),
    };
    let allowed = host(url)?;
    let bin = check(engine)?;
    let steps = (args[0] == "run").then(journey::read).transpose()?;
    let browser = Browser::open(bin, url, allowed)?;
    let result = if args[0] == "inspect" {
        inspect(&browser).map(|_| true)
    } else if let Some(steps) = steps {
        journey::execute(&browser, &steps).and_then(|ok| {
            if ok {
                audit(&browser, true, options)
            } else {
                Ok(false)
            }
        })
    } else {
        audit(&browser, responsive, options)
    };
    if options.contains(&"--screenshot") {
        extras::screenshot(&browser)?;
    }
    browser.close()?;
    let passed = result?;
    if verify {
        println!("{}", if passed { "PASS" } else { "FAIL" });
    }
    Ok(!verify || passed)
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let input = args.iter().map(String::as_str).collect::<Vec<_>>();
    let result = if inside() {
        let result = run(&input);
        browser::yield_if_orphaned();
        result
    } else if input == ["mcp"] {
        mcp::serve()
    } else {
        report::launch(&input)
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            if input.contains(&"--json") {
                println!(r#"{{"schema":1,"status":"ERROR","exit":2}}"#);
            }
            eprintln!("japu: {error}");
            ExitCode::from(2)
        }
    }
}

#[test]
fn accepts_only_local_http_authorities() {
    assert_eq!(host("http://localhost:3000/path"), Ok("localhost"));
    for url in [
        "file:///tmp/a",
        "http://localhost.example",
        "http://localhost@remote",
        "http://127.0.0.1:65536",
        "http://localhost/?key=test",
        "http://localhost\\@remote",
    ] {
        assert!(host(url).is_err());
    }
}
