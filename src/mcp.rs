//! Opt-in MCP stdio server: newline-delimited JSON-RPC 2.0. Each tool call
//! re-runs this executable as a normal CLI child, so the sandbox path and
//! output sanitization stay identical to shell usage.
use crate::Result;
use serde_json::{Value, json};
use std::{
    io::{BufRead, Read, Write},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
const BROWSERS: [&str; 4] = ["firefox", "brave", "chromium", "chrome"];
const CHECKS: [&str; 3] = ["axe", "links", "metrics"];
type Exec<'a> = &'a dyn Fn(&[String], Option<String>) -> (i32, String);
const TIMEOUT: Duration = Duration::from_secs(180);
const INSTRUCTIONS: &str = "Local frontend QA in an isolated browser. Only http://localhost or http://127.0.0.1 URLs. PASS is required; FAIL is a finding. Use synthetic data in steps.";

fn tools() -> Value {
    let browser = json!({"enum": BROWSERS});
    let url = json!({"type": "string"});
    let checks = json!({"type": "array", "items": {"enum": CHECKS}});
    let failures = json!({"type": "boolean"});
    let schema = |props: Value, required: &[&str]| {
        let mut schema =
            json!({"type": "object", "properties": props, "additionalProperties": false});
        if !required.is_empty() {
            schema["required"] = json!(required);
        }
        schema
    };
    json!([
        {"name": "doctor", "description": "Check sandbox, browser and local TCP.",
         "inputSchema": schema(json!({"browser": browser}), &[])},
        {"name": "verify", "description": "Layout, a11y, console, JS, HTTP checks. PASS or FAIL. links sends HEAD requests.",
         "inputSchema": schema(json!({"url": url, "browser": browser, "checks": checks, "failures_only": failures}), &["url"])},
        {"name": "run", "description": "Steps, then verify: [click,css] [fill,css,text] [expect,css,text]; end with expect.",
         "inputSchema": schema(json!({"url": url, "steps": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}}, "browser": browser, "checks": checks, "failures_only": failures}), &["url", "steps"])},
    ])
}

/// Translate tool arguments into CLI arguments and optional stdin.
fn command(name: &str, args: &Value) -> std::result::Result<(Vec<String>, Option<String>), String> {
    let args = match args {
        Value::Null => &json!({}),
        Value::Object(_) => args,
        _ => return Err("arguments must be an object".into()),
    };
    let allowed: &[&str] = match name {
        "doctor" => &["browser"],
        "verify" => &["url", "browser", "checks", "failures_only"],
        _ => &["url", "steps", "browser", "checks", "failures_only"],
    };
    if let Some(key) = args
        .as_object()
        .into_iter()
        .flat_map(|o| o.keys())
        .find(|k| !allowed.contains(&k.as_str()))
    {
        return Err(format!("unknown argument: {key}"));
    }
    let mut cli = vec![];
    match &args["browser"] {
        Value::Null => (),
        Value::String(b) if BROWSERS.contains(&b.as_str()) => {
            cli.extend(["--browser".into(), b.clone()]);
        }
        _ => return Err(format!("browser must be one of {}", BROWSERS.join("|"))),
    }
    cli.push(name.into());
    if name == "doctor" {
        return Ok((cli, None));
    }
    let url = args["url"].as_str().ok_or("url must be a string")?;
    crate::host(url).map_err(str::to_string)?;
    cli.push(url.into());
    let stdin = if name == "run" {
        let steps = args["steps"]
            .as_array()
            .filter(|s| {
                s.iter().all(|step| {
                    step.as_array()
                        .is_some_and(|parts| parts.iter().all(Value::is_string))
                })
            })
            .ok_or("steps must be an array of arrays of strings")?;
        Some(Value::from(steps.clone()).to_string())
    } else {
        None
    };
    match &args["checks"] {
        Value::Null => (),
        Value::Array(items) => {
            for item in items {
                match item.as_str() {
                    Some(c) if CHECKS.contains(&c) => {
                        let flag = format!("--{c}");
                        if !cli.contains(&flag) {
                            cli.push(flag);
                        }
                    }
                    _ => return Err(format!("checks items must be {}", CHECKS.join("|"))),
                }
            }
        }
        _ => return Err("checks must be an array".into()),
    }
    match &args["failures_only"] {
        Value::Null | Value::Bool(false) => (),
        Value::Bool(true) => cli.push("--failures-only".into()),
        _ => return Err("failures_only must be a boolean".into()),
    }
    Ok((cli, stdin))
}

fn execute(args: &[String], stdin: Option<String>) -> (i32, String) {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(_) => return (2, "japu: executável indisponível".into()),
    };
    let mut child = match Command::new(exe)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return (2, "japu: falha ao iniciar".into()),
    };
    if let Some(mut pipe) = child.stdin.take() {
        // A write error means the child exited early; its output explains why.
        let _ = pipe.write_all(stdin.unwrap_or_default().as_bytes());
    }
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(pipe) = pipe {
                let _ = pipe.take(1024 * 1024).read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as _));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as _));
    let start = Instant::now();
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(2),
            Ok(None) if start.elapsed() < TIMEOUT => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break -1;
            }
        }
    };
    let mut text = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    text.push_str(&String::from_utf8_lossy(&err.join().unwrap_or_default()));
    if code == -1 {
        text.push_str("\njapu: tempo esgotado (180 s)");
    }
    (code, text.trim().to_string())
}

fn result(code: i32, text: String) -> Value {
    let obvious = code == 1 && text.lines().last() == Some("FAIL");
    let text = match code {
        0 => text,
        _ if obvious => text,
        _ => format!("ERROR exit={code}\n{text}").trim().to_string(),
    };
    json!({"content": [{"type": "text", "text": text}], "isError": code != 0})
}

fn call(params: &Value, exec: Exec) -> Value {
    let name = params["name"].as_str().unwrap_or_default();
    if !["doctor", "verify", "run"].contains(&name) {
        return json!({"error": {"code": -32602, "message": format!("Unknown tool: {name}")}});
    }
    let value = match command(name, &params["arguments"]) {
        Ok((args, stdin)) => {
            let (code, text) = exec(&args, stdin);
            result(code, text)
        }
        Err(message) => result(2, message),
    };
    json!({"result": value})
}

fn handle(line: &str, exec: Exec) -> Option<Value> {
    let error = |id: &Value, code: i32, message: &str| {
        Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}))
    };
    let message: Value = match serde_json::from_str(line) {
        Ok(message) => message,
        Err(_) => return error(&Value::Null, -32700, "Parse error"),
    };
    let Some(object) = message.as_object() else {
        return error(&Value::Null, -32600, "Invalid Request");
    };
    let id = object.get("id")?.clone(); // notifications and stray responses get no reply
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        if object.contains_key("result") || object.contains_key("error") {
            return None;
        }
        return error(&id, -32600, "Invalid Request");
    };
    let params = object.get("params").cloned().unwrap_or(Value::Null);
    let body = match method {
        "initialize" => {
            let version = params["protocolVersion"]
                .as_str()
                .filter(|v| VERSIONS.contains(v))
                .unwrap_or(VERSIONS[0]);
            json!({"result": {
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "japu", "version": env!("CARGO_PKG_VERSION")},
                "instructions": INSTRUCTIONS,
            }})
        }
        "ping" => json!({"result": {}}),
        "tools/list" => json!({"result": {"tools": tools()}}),
        "tools/call" if params.is_object() => call(&params, exec),
        "tools/call" => return error(&id, -32602, "Invalid params"),
        _ => return error(&id, -32601, "Method not found"),
    };
    let mut reply = json!({"jsonrpc": "2.0", "id": id});
    if let (Some(reply), Value::Object(body)) = (reply.as_object_mut(), body) {
        reply.extend(body);
    }
    Some(reply)
}

pub fn serve() -> Result<bool> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line.map_err(|_| "Falha ao ler stdin")?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = handle(&line, &execute) {
            writeln!(stdout, "{reply}")
                .and_then(|_| stdout.flush())
                .map_err(|_| "Falha ao escrever stdout")?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn never(_: &[String], _: Option<String>) -> (i32, String) {
        panic!("must not launch a child")
    }

    fn ask(line: &str) -> Value {
        handle(line, &never).expect("reply")
    }

    #[test]
    fn initialize_negotiates_version() {
        let r = ask(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
        );
        assert_eq!(r["id"], 1);
        assert_eq!(r["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(r["result"]["serverInfo"]["name"], "japu");
        assert!(r["result"]["capabilities"]["tools"].is_object());
        let r = ask(
            r#"{"jsonrpc":"2.0","id":"a","method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
        );
        assert_eq!(r["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(r["id"], "a");
    }

    #[test]
    fn notifications_and_errors() {
        assert!(
            handle(
                r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
                &never
            )
            .is_none()
        );
        assert!(handle(r#"{"jsonrpc":"2.0","method":"unknown"}"#, &never).is_none());
        assert_eq!(
            ask(r#"{"jsonrpc":"2.0","id":2,"method":"x"}"#)["error"]["code"],
            -32601
        );
        assert_eq!(ask("{bad")["error"]["code"], -32700);
        assert_eq!(ask("[]")["error"]["code"], -32600);
        assert_eq!(
            ask(r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#)["result"],
            json!({})
        );
        let r = ask(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nope"}}"#);
        assert_eq!(r["error"]["code"], -32602);
    }

    #[test]
    fn tools_list_is_small() {
        let line = ask(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#).to_string();
        assert!(line.len() < 1200, "{} bytes", line.len());
        let value: Value = serde_json::from_str(&line).unwrap();
        let tools = value["result"]["tools"].as_array().unwrap();
        let names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["doctor", "verify", "run"]);
        for tool in tools {
            assert_eq!(tool["inputSchema"]["additionalProperties"], false);
        }
    }

    #[test]
    fn bad_arguments_are_tool_errors() {
        for args in [
            r#"{"url":1}"#,
            r#"{"url":"http://example.org"}"#,
            r#"{"url":"http://localhost","browser":"safari"}"#,
            r#"{"url":"http://localhost","checks":["screenshot"]}"#,
            r#"{"url":"http://localhost","steps":[["click",1]]}"#,
            r#"{"url":"http://localhost","steps":"x"}"#,
            r#"{"url":"http://localhost","steps":[],"extra":true}"#,
            r#"{"url":"http://localhost","steps":[],"failures_only":"yes"}"#,
        ] {
            let line = format!(
                r#"{{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{{"name":"run","arguments":{args}}}}}"#
            );
            let r = ask(&line);
            assert_eq!(r["result"]["isError"], true, "{args}");
            assert!(
                r["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .starts_with("ERROR")
            );
        }
    }

    #[test]
    fn builds_cli_arguments() {
        let seen = RefCell::new(None);
        let exec = |args: &[String], stdin: Option<String>| {
            *seen.borrow_mut() = Some((args.to_vec(), stdin));
            (1, "1 fill\nFAIL".into())
        };
        let r = handle(
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"run","arguments":{"url":"http://127.0.0.1:8765/","browser":"brave","checks":["axe","axe"],"failures_only":true,"steps":[["expect","p","ok"]]}}}"#,
            &exec,
        )
        .unwrap();
        let (args, stdin) = seen.borrow_mut().take().unwrap();
        assert_eq!(
            args,
            [
                "--browser",
                "brave",
                "run",
                "http://127.0.0.1:8765/",
                "--axe",
                "--failures-only"
            ]
        );
        assert_eq!(stdin.as_deref(), Some(r#"[["expect","p","ok"]]"#));
        assert_eq!(r["result"]["isError"], true);
        assert_eq!(r["result"]["content"][0]["text"], "1 fill\nFAIL");
    }
}
