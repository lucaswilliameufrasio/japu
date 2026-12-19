use crate::{HELP, Result, browser, extras};
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
};

fn baseline(path: &str) -> Result<Vec<String>> {
    let file = fs::File::open(path).map_err(|_| "Base indisponível")?;
    let data: Value =
        serde_json::from_reader(file.take(1024 * 1024)).map_err(|_| "Base JSON inválida")?;
    if data["schema"] != 1 || data["truncated"] != false || data["filtered"] != false {
        return Err("Use uma base --json completa");
    }
    if !matches!(data["status"].as_str(), Some("PASS" | "FAIL"))
        || data["lines"].as_array().is_none_or(|a| a.len() > 128)
    {
        return Err("Use o JSON de verify ou run");
    }
    serde_json::from_value(data["lines"].clone()).map_err(|_| "Base sem linhas")
}

fn extract(bytes: &[u8], path: Option<&str>) -> Result<String> {
    let mut text = bytes.to_vec();
    if let Some(path) = path {
        let offset = bytes
            .iter()
            .position(|b| *b == 0)
            .ok_or("Captura ausente")?;
        let payload = bytes[offset..]
            .strip_prefix(b"\0PNG:")
            .ok_or("Captura inválida")?;
        let end = payload
            .iter()
            .position(|b| *b == b':')
            .ok_or("Tamanho ausente")?;
        let size = std::str::from_utf8(&payload[..end])
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or("Tamanho inválido")?;
        let start = bytes.len() - payload.len() + end + 1;
        let png = bytes[start..].get(..size).ok_or("PNG incompleto")?;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .map_err(|_| "Escolha um novo arquivo PNG gravável")?;
        file.write_all(png).map_err(|_| "Falha ao salvar PNG")?;
        text.drain(offset..start + size);
    }
    String::from_utf8(text).map_err(|_| "Relatório inválido")
}

fn positive(line: &str) -> bool {
    line.ends_with(" OK")
        || line.starts_with("metrics ")
        || line == "axe violações=0"
        || (line.starts_with("links=") && line.contains(" falhas=0 "))
        || line.ends_with(" falhas=0 console=0 JS=0")
        || matches!(line.split_once(' '),Some((n,"click"|"fill"|"expect")) if n.parse::<usize>().is_ok())
}

fn render(
    lines: &[String],
    status: &str,
    code: i32,
    structured: bool,
    filtered: bool,
    budget: usize,
) -> String {
    // For byte-level BPE tokenizers one UTF-8 byte is a conservative upper bound.
    for count in (0..=lines.len()).rev() {
        let truncated = count < lines.len();
        let mut out = if structured {
            json!({"schema":1,"status":status,"exit":code,"lines":&lines[..count],"truncated":truncated,"filtered":filtered}).to_string()
        } else {
            let mut parts = lines[..count].to_vec();
            if truncated {
                parts.push("…".into());
            }
            if !status.is_empty() {
                parts.push(status.into());
            }
            parts.join("\n")
        };
        out.push('\n');
        if out.len() <= budget {
            return out;
        }
    }
    unreachable!("minimum budget fits the status")
}

pub fn launch(args: &[&str]) -> Result<bool> {
    if matches!(args, ["--help" | "-h"]) {
        println!("{HELP}");
        return Ok(true);
    }
    if matches!(args, ["--version"]) {
        println!("japu {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    let mut structured = false;
    let mut failures = false;
    let mut budget = usize::MAX;
    let mut old = None;
    let mut screenshot = None;
    let mut child = vec![];
    let mut iter = args.iter().copied();
    while let Some(arg) = iter.next() {
        match arg {
            "--json" => structured = true,
            "--failures-only" => failures = true,
            "--tokens" => {
                budget = iter
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|n| *n >= 128)
                    .ok_or("--tokens requer pelo menos 128")?
            }
            "--diff" => old = Some(baseline(iter.next().ok_or("Base ausente")?)?),
            "--screenshot" => {
                screenshot = Some(
                    iter.next()
                        .filter(|v| v.ends_with(".png"))
                        .ok_or("Informe um novo arquivo .png")?,
                );
                child.push(arg);
            }
            _ => child.push(arg),
        }
    }
    let engine = match child.as_slice() {
        ["--browser", name, ..] => *name,
        _ => "firefox",
    };
    let gate = child.iter().any(|v| matches!(*v, "verify" | "run"));
    if !gate
        && (failures
            || old.is_some()
            || child.iter().any(|v| extras::FLAGS.contains(v)) && !child.contains(&"audit"))
    {
        return Err("Opções incompatíveis com o comando");
    }
    let output = browser::isolate(engine, &child)?;
    std::io::stderr()
        .write_all(&output.stderr)
        .map_err(|_| "Falha em stderr")?;
    let code = output.status.code().unwrap_or(2);
    if code > 1 || (!gate && code != 0) {
        return Err("Não foi possível concluir a execução");
    }
    let text = extract(&output.stdout, screenshot)?;
    let mut rows: Vec<_> = text.lines().collect();
    let status = if gate {
        let expected = if code == 0 { "PASS" } else { "FAIL" };
        if rows.pop() != Some(expected) {
            return Err("Resultado não confirmado");
        }
        expected
    } else {
        ""
    };
    let mut lines = vec![];
    for row in &rows {
        if failures && positive(row) {
            continue;
        }
        if let Some(before) = &old {
            if !before.iter().any(|l| l == row) {
                lines.push(format!("+ {row}"));
            }
        } else {
            lines.push(row.to_string());
        }
    }
    if let Some(before) = &old {
        for line in before {
            if !(rows.contains(&line.as_str()) || failures && positive(line)) {
                lines.push(format!("- {}", line.escape_debug()));
            }
        }
    }
    print!(
        "{}",
        render(
            &lines,
            status,
            code,
            structured,
            failures || old.is_some(),
            budget
        )
    );
    Ok(code == 0)
}

#[test]
fn preserves_verdict_in_small_json() {
    let out = render(&["x".repeat(900)], "FAIL", 1, true, false, 128);
    assert!(out.len() <= 128);
    let value: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(value["status"], "FAIL");
    assert_eq!(value["truncated"], true);
}
