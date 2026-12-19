use crate::{Browser, Result};
use std::io::{self, Read};

type Steps = Vec<Vec<String>>;

pub fn read() -> Result<Steps> {
    let mut data = Vec::new();
    io::stdin()
        .take(16385)
        .read_to_end(&mut data)
        .map_err(|_| "Falha ao ler jornada")?;
    parse(&data)
}

fn parse(data: &[u8]) -> Result<Steps> {
    let invalid = "Use até 20 passos JSON: click, fill e expect (obrigatório no fim)";
    let steps: Steps = serde_json::from_slice(data).map_err(|_| invalid)?;
    if data.len() > 16384
        || steps.len() > 20
        || steps.last().and_then(|s| s.first()).map(String::as_str) != Some("expect")
    {
        return Err(invalid);
    }
    for step in &steps {
        if step.iter().any(|s| {
            s.trim().is_empty()
                || s.starts_with('-')
                || s.len() > 512
                || s.chars().any(char::is_control)
        }) {
            return Err(invalid);
        }
        match step.as_slice() {
            [op, _] if op == "click" => (),
            [op, _, _] if op == "fill" || op == "expect" => (),
            _ => return Err(invalid),
        }
    }
    Ok(steps)
}

pub fn execute(browser: &Browser, steps: &Steps) -> Result<bool> {
    for (index, step) in steps.iter().enumerate() {
        let selector = step[1].as_str();
        println!("{} {}", index + 1, step[0]);
        match step[0].as_str() {
            "click" => {
                browser.call(&["click", selector])?;
            }
            "fill" => {
                browser.call(&["fill", selector, &step[2]])?;
            }
            "expect" => {
                let script = format!(
                    "(() => {{ const el=document.querySelector({}); return !!el && el.getClientRects().length>0 && el.checkVisibility({{visibilityProperty:true,opacityProperty:true}}) && el.innerText.includes({}); }})()",
                    serde_json::json!(selector),
                    serde_json::json!(step[2])
                );
                let start = std::time::Instant::now();
                loop {
                    if browser.call(&["eval", &script])?["result"]
                        .as_bool()
                        .ok_or("Resultado inválido")?
                    {
                        break;
                    }
                    if start.elapsed().as_secs() >= 3 {
                        return Ok(false);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
            _ => return Err("Operação inválida"),
        }
    }
    Ok(true)
}

#[test]
fn validate_before_interaction() {
    for input in [
        r#"[]"#,
        r#"[["click","#,
        r#"[["click","button"]]"#,
        r#"[["eval","body"],["expect","p","ok"]]"#,
        r#"[["expect","--help","ok"]]"#,
    ] {
        assert!(parse(input.as_bytes()).is_err());
    }
    assert!(parse(br#"[["click","button"],["expect","p","ok"]]"#).is_ok());
}
