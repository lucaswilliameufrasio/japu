use crate::{Browser, Result};
use std::io::Write;

pub const FLAGS: [&str; 4] = ["--axe", "--links", "--metrics", "--screenshot"];

pub fn check(browser: &Browser, options: &[&str]) -> Result<bool> {
    let mut passed = true;
    if options.contains(&"--metrics") {
        let data = browser.call(&["eval", include_str!("metrics.js")])?;
        let mut line = String::from("metrics");
        for key in ["ttfb_ms", "load_ms", "fcp_ms", "lcp_ms", "cls", "inp_ms"] {
            let value = data["result"][key]
                .as_f64()
                .filter(|n| *n >= 0.)
                .map(|n| format!("{n:.3}"))
                .unwrap_or_else(|| "n/a".into());
            line.push_str(&format!(" {key}={value}"));
        }
        println!("{line}");
    }
    if options.contains(&"--links") {
        let data = browser.call(&["eval", include_str!("links.js")])?;
        let links = &data["result"];
        let skipped = links["skipped"].as_u64().ok_or("Links indisponíveis")?;
        let results = links["results"].as_array().ok_or("Links ausentes")?;
        let broken: Vec<_> = results
            .iter()
            .filter(|r| {
                r["status"]
                    .as_u64()
                    .is_none_or(|n| !(200..400).contains(&n))
            })
            .collect();
        println!(
            "links={} falhas={} ignorados={skipped}",
            results.len(),
            broken.len()
        );
        for r in broken.iter().take(6) {
            println!(
                "  link a[href] #{} HTTP={}",
                r["index"].as_u64().unwrap_or_default(),
                r["status"].as_u64().unwrap_or_default()
            );
        }
        passed = broken.is_empty();
    }
    if options.contains(&"--axe") {
        let source = std::fs::read_to_string(crate::browser::axe_path())
            .map_err(|_| "axe-core indisponível")?;
        let script = format!(
            "(async()=>{{\n{source}\nreturn (await window.axe.run(document,{{resultTypes:['violations']}})).violations.map(v=>[v.id,v.nodes.length])}})()"
        );
        let data = browser.script(&script)?;
        let violations = data["result"].as_array().ok_or("axe-core sem resultado")?;
        println!("axe violações={}", violations.len());
        for issue in violations.iter().take(10) {
            let rule = issue[0]
                .as_str()
                .filter(|s| {
                    s.len() <= 60
                        && s.bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                })
                .unwrap_or("regra");
            println!(
                "  axe {rule} elementos={}",
                issue[1].as_u64().unwrap_or_default()
            );
        }
        passed &= violations.is_empty();
    }
    Ok(passed)
}

// The parent owns the destination. No host output directory is mounted.
pub fn screenshot(browser: &Browser) -> Result<()> {
    // Session-private: on macOS /tmp is shared with every account.
    let file = browser.home().join("shot.png");
    let path = file.to_str().ok_or("Caminho não UTF-8")?;
    browser.call(&["screenshot", path])?;
    let png = std::fs::read(&file).map_err(|_| "Captura indisponível")?;
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("PNG inválido");
    }
    let mut out = std::io::stdout().lock();
    write!(out, "\0PNG:{}:", png.len())
        .and_then(|_| out.write_all(&png))
        .map_err(|_| "Erro ao emitir PNG")
}
