use serde_json::Value;

pub fn selectors(layout: &Value) {
    let Some(issues) = layout["issues"].as_array() else {
        return;
    };
    for issue in issues.iter().take(6) {
        let Some(rule @ ("overflow" | "cortado" | "coberto" | "sem-nome" | "contraste")) =
            issue["rule"].as_str()
        else {
            continue;
        };
        let Some(path) = issue["path"].as_array() else {
            continue;
        };
        if path.len() > 16 {
            println!("  {rule}: profundidade >16");
            continue;
        }
        let mut selector = String::from("html");
        for index in path {
            if let Some(child) = index.as_u64() {
                selector.push_str(&format!(">:nth-child({child})"));
            }
        }
        if let Some(ratio) = issue["ratio"].as_f64() {
            println!("  {rule} {ratio:.2}:1 {selector}");
        } else {
            println!("  {rule} {selector}");
        }
    }
}

pub fn failed(request: &Value) -> bool {
    // Firefox cancels speculative favicon requests when HTML provides a data icon.
    if request["resourceType"] == "Image"
        && request["error"] == "NS_BINDING_ABORTED"
        && request["status"].is_null()
        && request["url"]
            .as_str()
            .is_some_and(|u| u.ends_with("/favicon.ico"))
    {
        return false;
    }
    // 101 Switching Protocols is a successful WebSocket handshake.
    !matches!(request["status"].as_u64(), Some(101 | 200..=399))
}

fn error_class(message: &str) -> &'static str {
    let message = message.strip_prefix("Uncaught ").unwrap_or(message);
    for class in [
        "TypeError",
        "ReferenceError",
        "SyntaxError",
        "RangeError",
        "URIError",
        "Error",
    ] {
        if message
            .strip_prefix(class)
            .is_some_and(|s| s.starts_with(':'))
        {
            return class;
        }
    }
    "erro"
}

pub fn details(failures: &[&Value], console: &[&Value], errors: &[Value]) {
    for request in failures.iter().take(3) {
        let method = request["method"]
            .as_str()
            .filter(|m| {
                matches!(
                    *m,
                    "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS"
                )
            })
            .unwrap_or("HTTP");
        let kind = request["resourceType"]
            .as_str()
            .filter(|k| {
                matches!(
                    *k,
                    "Document" | "Fetch" | "XHR" | "Script" | "Image" | "Stylesheet" | "Font"
                )
            })
            .unwrap_or("recurso");
        let status = request["status"]
            .as_u64()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "sem resposta".into());
        println!("  {method} {status} ({kind})");
    }
    for error in errors.iter().take(3) {
        let class = error_class(error["text"].as_str().unwrap_or_default());
        let pos = match (error["line"].as_u64(), error["column"].as_u64()) {
            (Some(line), Some(column)) => format!(" linha={line} coluna={column}"),
            _ => String::new(),
        };
        println!("  JS {class}{pos}");
    }
    for message in console.iter().take(2) {
        println!(
            "  console: {}",
            error_class(message["text"].as_str().unwrap_or_default())
        );
    }
}

#[test]
fn diagnostic_text_is_allowlisted() {
    assert_eq!(error_class("Uncaught TypeError: private data"), "TypeError");
    assert_eq!(error_class("secret"), "erro");
    assert!(failed(&serde_json::json!({"status": 500})));
    assert!(!failed(&serde_json::json!({"status": 204})));
    assert!(!failed(&serde_json::json!({"status": 101})));
    assert!(failed(&serde_json::json!({"status": 100})));
    assert!(failed(&serde_json::json!({"status": 404})));
}
