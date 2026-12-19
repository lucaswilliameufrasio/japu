mod browser;
mod journey;

use browser::{Browser, check};
use std::{env, process::ExitCode};

type Result<T> = std::result::Result<T, &'static str>;
const HELP: &str = "japu doctor | inspect URL | audit URL [--responsive] | verify URL | run URL < steps.json\nURL: http://localhost:3000 ou http://127.0.0.1:3000";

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

fn audit(browser: &Browser, responsive: bool) -> Result<bool> {
    let mut passed = true;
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
        let empty = layout["empty"].as_bool().ok_or("Conteúdo não confirmado")?;
        if overflow == 0 && covered == 0 && clipped == 0 && !empty {
            println!("{width}x{height} OK");
        } else {
            passed = false;
            println!(
                "{width}x{height} overflow={overflow}px cobertos={covered} cortados={clipped} vazia={empty}"
            );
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
    let failures = requests
        .iter()
        // Firefox cancels speculative favicon requests when HTML provides a data icon.
        .filter(|r| {
            !(r["resourceType"] == "Image"
                && r["error"] == "NS_BINDING_ABORTED"
                && r["status"].is_null()
                && r["url"]
                    .as_str()
                    .is_some_and(|url| url.ends_with("/favicon.ico")))
        })
        .filter(|r| !matches!(r["status"].as_u64(), Some(200..=399)))
        .count();
    let console = browser.call(&["console"])?["messages"]
        .as_array()
        .ok_or("Console indisponível")?
        .iter()
        .filter(|m| m["type"] == "error")
        .count();
    let errors = browser.call(&["errors"])?["errors"]
        .as_array()
        .ok_or("Erros JS indisponíveis")?
        .len();
    println!(
        "HTTP={status} requisições={} falhas={failures} console={console} JS={errors}",
        requests.len()
    );
    Ok(passed && failures + console + errors == 0)
}

fn run(args: &[&str]) -> Result<bool> {
    if !matches!(args, ["--help" | "-h"]) {
        browser::isolate()?;
    }
    let (url, responsive, verify) = match args {
        ["doctor"] => {
            check()?;
            println!("OK: Bubblewrap, Firefox e agent-browser 0.45.1");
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
    let bin = check()?;
    let steps = (args[0] == "run").then(journey::read).transpose()?;
    let browser = Browser::open(bin, url, allowed)?;
    let result = if args[0] == "inspect" {
        inspect(&browser).map(|_| true)
    } else if let Some(steps) = steps {
        journey::execute(&browser, &steps)
            .and_then(|ok| if ok { audit(&browser, true) } else { Ok(false) })
    } else {
        audit(&browser, responsive)
    };
    browser.close()?;
    let passed = result?;
    if verify {
        println!("{}", if passed { "PASS" } else { "FAIL" });
    }
    Ok(!verify || passed)
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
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
