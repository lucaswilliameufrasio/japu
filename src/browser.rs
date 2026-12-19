use crate::Result;
use serde_json::Value;
use std::{env, fs, os::unix::fs::DirBuilderExt, path::PathBuf, process::Command};

// ELF64 little-endian: return PT_INTERP so relocated binaries (for example
// Homebrew's) can run without mounting the whole install prefix.
fn elf_interpreter(exe: &std::path::Path) -> Option<PathBuf> {
    let bytes = fs::read(exe).ok()?;
    if bytes.get(..6)? != b"\x7fELF\x02\x01" {
        return None;
    }
    let get = |range: std::ops::Range<usize>| bytes.get(range);
    let phoff = u64::from_le_bytes(get(32..40)?.try_into().ok()?) as usize;
    let phentsize = u16::from_le_bytes(get(54..56)?.try_into().ok()?) as usize;
    let phnum = u16::from_le_bytes(get(56..58)?.try_into().ok()?) as usize;
    if phentsize < 56 {
        return None;
    }
    for index in 0..phnum {
        let start = phoff.checked_add(index.checked_mul(phentsize)?)?;
        let header = get(start..start + phentsize)?;
        if u32::from_le_bytes(header[..4].try_into().ok()?) != 3 {
            continue;
        }
        let offset = u64::from_le_bytes(header[8..16].try_into().ok()?) as usize;
        let size = u64::from_le_bytes(header[32..40].try_into().ok()?) as usize;
        let data = get(offset..offset.checked_add(size)?)?;
        let end = data.iter().position(|b| *b == 0).unwrap_or(data.len());
        let path = PathBuf::from(std::str::from_utf8(&data[..end]).ok()?);
        return path.is_absolute().then_some(path);
    }
    None
}

// Run the entire sequence inside one namespace so the driver socket and
// temporary profile disappear together, including on abrupt termination.
pub fn isolate(browser: &str, args: &[&str]) -> Result<std::process::Output> {
    use std::process::Stdio;
    let exe = env::current_exe().map_err(|_| "Executável indisponível")?;
    if !cfg!(all(
        target_os = "linux",
        target_env = "gnu",
        any(target_arch = "x86_64", target_arch = "aarch64")
    )) {
        return Err("Requer Linux GNU x86-64 ou ARM64 com Bubblewrap");
    }
    let package = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    let relative = format!("@agent-browser/cli-linux-{package}-gnu/bin/agent-browser");
    let mut runtime = exe
        .parent()
        .and_then(|p| p.parent())
        .ok_or("Instalação incompleta")?
        .join("runtime/node_modules");
    if !runtime.join(&relative).is_file()
        && let Some(home) = env::var_os("HOME")
    {
        runtime = PathBuf::from(home).join(".local/share/japu/runtime/node_modules");
    }
    let engine = runtime.join(relative);
    if !engine.is_file() {
        return Err("Instale o motor local conforme README");
    }
    let mut child = Command::new("/usr/bin/bwrap");
    if let Some(interpreter) = elf_interpreter(&exe) {
        let system = ["/usr/", "/lib/", "/lib64/", "/bin/"]
            .iter()
            .any(|prefix| interpreter.starts_with(prefix));
        if !system && let Ok(source) = fs::canonicalize(&interpreter) {
            child.arg("--ro-bind").arg(source).arg(&interpreter);
        }
    }
    if args.contains(&"--axe") {
        let axe = runtime.join("axe-core/axe.min.js");
        if !axe.is_file() {
            return Err("axe-core ausente; instale o runtime do Japu");
        }
        child.arg("--ro-bind").arg(axe).arg("/app/axe.js");
    }
    if browser == "chrome" {
        child.args(["--ro-bind-try", "/opt/google/chrome", "/opt/google/chrome"]);
    }
    if browser == "brave" {
        for dir in ["/opt/brave-bin", "/opt/brave.com/brave"] {
            child.args(["--ro-bind-try", dir, dir]);
        }
    }
    if browser == "chromium"
        && !std::path::Path::new("/usr/bin/chromium").exists()
        && let Some(dir) = testing_browser()
    {
        child.arg("--ro-bind").arg(dir).arg("/app/chromium");
    }
    child
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", "/tmp")
        .args([
            "--die-with-parent",
            "--new-session",
            "--unshare-pid",
            "--unshare-ipc",
            "--unshare-uts",
            "--ro-bind",
            "/usr",
            "/usr",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
            "--chdir",
            "/tmp",
        ]);
    for dir in [
        "/lib",
        "/lib64",
        "/bin",
        "/etc/fonts",
        "/etc/hosts",
        "/etc/nsswitch.conf",
        "/etc/ld.so.cache",
        "/etc/localtime",
    ] {
        child.args(["--ro-bind-try", dir, dir]);
    }
    child
        .arg("--ro-bind")
        .arg(&exe)
        .arg("/app/japu")
        .arg("--ro-bind")
        .arg(engine)
        .arg("/app/agent-browser")
        .arg("/app/japu")
        .args(args)
        .stdin(Stdio::inherit());
    child
        .output()
        .map_err(|_| "Bubblewrap indisponível; execução cancelada")
}

// Only expose the selected Chrome for Testing distribution, never the cache root.
fn testing_browser() -> Option<PathBuf> {
    let cache = PathBuf::from(env::var_os("HOME")?).join(".cache/ms-playwright");
    let mut builds = vec![];
    for entry in fs::read_dir(cache).ok()?.flatten() {
        let name = entry.file_name();
        let Some(build) = name
            .to_str()
            .and_then(|n| n.strip_prefix("chromium-"))
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let dir = entry.path().join("chrome-linux64");
        if !entry.path().is_symlink() && !dir.is_symlink() && dir.join("chrome").is_file() {
            builds.push((build, dir));
        }
    }
    builds.into_iter().max().map(|(_, dir)| dir)
}

pub fn check(browser: &str) -> Result<&'static str> {
    let paths: &[&'static str] = match browser {
        "firefox" => &["/usr/bin/firefox"],
        "chrome" => &[
            "/opt/google/chrome/chrome",
            "/usr/bin/google-chrome-stable",
            "/usr/bin/google-chrome",
        ],
        "brave" => &[
            "/opt/brave-bin/brave",
            "/opt/brave.com/brave/brave",
            "/usr/bin/brave",
            "/usr/bin/brave-browser",
        ],
        "chromium" => &[
            "/usr/bin/chromium",
            "/usr/bin/chromium-browser",
            "/app/chromium/chrome",
        ],
        _ => return Err("Navegador inválido: firefox, brave, chrome ou chromium"),
    };
    let path = paths
        .iter()
        .copied()
        .find(|p| std::path::Path::new(p).is_file())
        .ok_or("Navegador não instalado")?;
    let version_output = Command::new(path)
        .arg("--version")
        .output()
        .map_err(|_| "Navegador indisponível")?;
    let version = String::from_utf8_lossy(&version_output.stdout);
    if !version_output.status.success() {
        return Err("Não foi possível consultar a versão do navegador");
    }
    if browser == "firefox"
        && !version.split_whitespace().any(|s| {
            s.split('.')
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .is_some_and(|v| v >= 150)
        })
    {
        return Err("Requer Firefox 150+");
    }
    let version = Command::new("/app/agent-browser")
        .arg("--version")
        .output()
        .map_err(|_| "Instale agent-browser 0.45.1 (README)")?;
    if !version.status.success()
        || String::from_utf8_lossy(&version.stdout).trim() != "agent-browser 0.45.1"
    {
        return Err("Requer agent-browser 0.45.1");
    }
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|_| "TCP local bloqueado pelo ambiente; navegador indisponível")?;
    let addr = listener
        .local_addr()
        .map_err(|_| "Endereço local indisponível")?;
    std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(1))
        .map_err(|_| "Conexão TCP local bloqueada pelo ambiente")?;
    Ok(path)
}

pub struct Browser {
    home: PathBuf,
    active: bool,
}

impl Browser {
    pub fn open(path: &str, url: &str, host: &str) -> Result<Self> {
        let home = env::temp_dir().join(format!("japu-{}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&home)
            .map_err(|_| "Não foi possível isolar a sessão")?;
        let browser = Self { home, active: true };
        browser.call(&[
            "--engine",
            if path == "/usr/bin/firefox" {
                "firefox"
            } else {
                "chrome"
            },
            "--executable-path",
            path,
            "--allowed-domains",
            host,
            "--idle-timeout",
            "45s",
            "open",
            url,
        ])?;
        Ok(browser)
    }

    pub fn call(&self, args: &[&str]) -> Result<Value> {
        self.command(args, None)
    }

    pub fn script(&self, script: &str) -> Result<Value> {
        self.command(&["eval", "--stdin"], Some(script))
    }

    fn command(&self, args: &[&str], script: Option<&str>) -> Result<Value> {
        use std::{io::Write, process::Stdio};
        let output = Command::new("timeout")
            .args(["-k", "2s", "30s"])
            .arg("/app/agent-browser")
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("HOME", &self.home)
            .env("AGENT_BROWSER_SOCKET_DIR", self.home.join("s"))
            .current_dir(&self.home)
            .args(["--json", "--session", "japu"])
            .args(args)
            .stdin(if script.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Falha ao executar agent-browser via timeout")?;
        let mut child = output;
        if let Some(source) = script {
            let sent = child
                .stdin
                .take()
                .ok_or("stdin indisponível")?
                .write_all(source.as_bytes());
            if sent.is_err() {
                let _ = child.wait();
                return Err("Falha ao enviar script");
            }
        }
        let output = child.wait_with_output().map_err(|_| "Motor indisponível")?;
        if !output.status.success() {
            return Err(match args[0] {
                "--engine" => "Falha ao abrir navegador ou acessar servidor local",
                "close" => "Falha ao encerrar sessão",
                "eval" => "Falha ao medir layout",
                _ => "Falha na coleta do navegador",
            });
        }
        let mut response: Value =
            serde_json::from_slice(&output.stdout).map_err(|_| "JSON inválido do agent-browser")?;
        if response["success"] != true || !response["data"].is_object() {
            return Err("Resposta incompleta do agent-browser");
        }
        Ok(response["data"].take())
    }

    pub fn close(mut self) -> Result<()> {
        if self.call(&["close"])?["closed"] != true {
            return Err("Encerramento não confirmado");
        }
        self.active = false;
        Ok(())
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if self.active {
            let _ = self.call(&["close"]);
        }
        if fs::remove_dir_all(&self.home).is_err() {
            eprintln!("japu: falha na limpeza do diretório temporário");
        }
    }
}
