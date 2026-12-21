use crate::Result;
use serde_json::Value;
use std::{
    env, fs,
    os::unix::{fs::DirBuilderExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

pub const SANDBOX: &str = if cfg!(target_os = "macos") {
    "Seatbelt"
} else {
    "Bubblewrap"
};

// Inside the sandbox: fixed mounts on Linux, canonical paths handed over by
// the parent on macOS (Seatbelt filters paths instead of remounting them).
fn inner(linux: &str, variable: &str) -> PathBuf {
    if cfg!(target_os = "macos") {
        env::var_os(variable).map(PathBuf::from).unwrap_or_default()
    } else {
        PathBuf::from(linux)
    }
}

// macOS has no --die-with-parent: if the launcher disappears (Ctrl-C, MCP
// timeout, SIGKILL), stop the browser tree and delete the private session.
pub fn watch_parent() {
    if !cfg!(target_os = "macos") {
        return;
    }
    unsafe extern "C" {
        fn getppid() -> i32;
    }
    let parent = unsafe { getppid() };
    let work = env::var_os("HOME")
        .map(PathBuf::from)
        .and_then(|h| h.parent().map(Path::to_path_buf))
        .filter(|w| {
            w.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("japu-"))
        });
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(250));
            if unsafe { getppid() } == parent {
                continue;
            }
            if let Some(work) = &work {
                let _ = Command::new("/usr/bin/pkill")
                    .args(["-9", "-f"])
                    .arg(work)
                    .status();
                let _ = fs::remove_dir_all(work);
            }
            unsafe { kill(0, 9) };
        }
    });
}

pub fn engine_path() -> PathBuf {
    inner("/app/agent-browser", "JAPU_ENGINE")
}

pub fn axe_path() -> PathBuf {
    inner("/app/axe.js", "JAPU_AXE")
}

fn package() -> Result<&'static str> {
    Ok(match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") if cfg!(target_env = "gnu") => "cli-linux-x64-gnu",
        ("linux", "aarch64") if cfg!(target_env = "gnu") => "cli-linux-arm64-gnu",
        ("macos", "aarch64") => "cli-darwin-arm64",
        ("macos", "x86_64") => "cli-darwin-x64",
        _ => return Err("Requer Linux GNU (x86-64/ARM64) com Bubblewrap ou macOS"),
    })
}

fn runtime(exe: &Path) -> Result<(PathBuf, PathBuf)> {
    let relative = format!("@agent-browser/{}/bin/agent-browser", package()?);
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
    Ok((runtime, engine))
}

// Wait with a deadline and stop the whole process group on expiry; replaces
// GNU timeout, which macOS does not ship.
fn finish(mut child: std::process::Child, limit: Duration) -> Result<std::process::Output> {
    use std::io::Read;
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = drain(child.stdout.take().map(|p| Box::new(p) as _));
    let err = drain(child.stderr.take().map(|p| Box::new(p) as _));
    let group = -(child.id() as i32);
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                unsafe { kill(group, 15) };
                std::thread::sleep(Duration::from_secs(2));
                unsafe { kill(group, 9) };
                let _ = child.wait();
                return Err("Tempo esgotado no motor do navegador");
            }
        }
    };
    Ok(std::process::Output {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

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

pub fn isolate(browser: &str, args: &[&str]) -> Result<std::process::Output> {
    let exe = env::current_exe().map_err(|_| "Executável indisponível")?;
    let (runtime, engine) = runtime(&exe)?;
    let axe = runtime.join("axe-core/axe.min.js");
    if args.contains(&"--axe") && !axe.is_file() {
        return Err("axe-core ausente; instale o runtime do Japu");
    }
    if cfg!(target_os = "macos") {
        seatbelt(&exe, &engine, &axe, args)
    } else {
        bubblewrap(browser, &exe, &engine, &axe, args)
    }
}

// Cocoa apps (Firefox included) resolve the account directory, not $HOME.
#[cfg(target_os = "macos")]
fn account_home() -> Option<PathBuf> {
    use std::{ffi::CStr, os::raw::c_char};
    #[repr(C)]
    struct Passwd {
        name: *const c_char,
        password: *const c_char,
        uid: u32,
        gid: u32,
        change: i64,
        class: *const c_char,
        gecos: *const c_char,
        dir: *const c_char,
    }
    unsafe extern "C" {
        fn getuid() -> u32;
        fn getpwuid(uid: u32) -> *const Passwd;
    }
    let entry = unsafe { getpwuid(getuid()) };
    if entry.is_null() || unsafe { (*entry).dir.is_null() } {
        return None;
    }
    let dir = unsafe { CStr::from_ptr((*entry).dir) };
    Some(PathBuf::from(dir.to_str().ok()?))
}

#[cfg(not(target_os = "macos"))]
fn account_home() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

// macOS: one Seatbelt profile covers the driver, the browser and every child.
// Personal files, other users, Keychain, pasteboard, DNS and non-loopback
// network are denied; the session lives in a private temporary tree.
fn seatbelt(exe: &Path, engine: &Path, axe: &Path, args: &[&str]) -> Result<std::process::Output> {
    let canonical = |p: &Path| fs::canonicalize(p).map_err(|_| "Caminho do runtime indisponível");
    let quote = |p: &Path| -> Result<String> {
        let text = p.to_str().ok_or("Caminho não UTF-8")?;
        if text.contains(['"', '\\', '\n']) {
            return Err("Caminho com caractere não suportado pelo Seatbelt");
        }
        Ok(format!("\"{text}\""))
    };
    let home = canonical(&account_home().ok_or("Pasta da conta indisponível")?)?;
    let variable = env::var_os("HOME")
        .and_then(|h| fs::canonicalize(h).ok())
        .unwrap_or_else(|| home.clone());
    let base = canonical(&env::temp_dir())?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    let work = base.join(format!("japu-{}-{stamp}", std::process::id()));
    let private = |dir: &Path| {
        fs::DirBuilder::new()
            .mode(0o700)
            .create(dir)
            .map_err(|_| "Não foi possível isolar a sessão")
    };
    private(&work)?;
    let result = (|| {
        private(&work.join("h"))?;
        private(&work.join("t"))?;
        let (exe, engine) = (canonical(exe)?, canonical(engine)?);
        let axe = canonical(axe).ok();
        let readable = [Some(&exe), Some(&engine), axe.as_ref()]
            .into_iter()
            .flatten()
            .map(|p| quote(p).map(|q| format!("(literal {q})")))
            .collect::<Result<Vec<_>>>()?
            .join(" ");
        let metadata = [
            "",
            "/Library",
            "/Library/Application Support",
            "/Library/Caches",
        ]
        .iter()
        .map(|s| {
            quote(&PathBuf::from(format!("{}{s}", home.display())))
                .map(|q| format!("(literal {q})"))
        })
        .collect::<Result<Vec<_>>>()?
        .join(" ");
        let w = quote(&work)?;
        let profile = format!(
            "(version 1)\n(allow default)\n\
             (deny network-outbound)\n\
             (allow network-outbound (remote ip \"localhost:*\"))\n\
             (allow network-outbound (remote unix-socket (subpath {w})))\n\
             (deny mach-lookup (global-name \"com.apple.SecurityServer\") (global-name \"com.apple.securityd.xpc\") (global-name \"com.apple.pasteboard.1\"))\n\
             (deny file-read* file-write* (subpath \"/Users\") (subpath \"/Volumes\") (subpath {home}) (subpath {variable}))\n\
             (allow file-read-metadata {metadata})\n\
             (allow file-read* {readable})\n\
             (allow file-read* file-write* (subpath {w}))\n",
            home = quote(&home)?,
            variable = quote(&variable)?,
        );
        let mut child = Command::new("/usr/bin/sandbox-exec");
        child
            .arg("-p")
            .arg(profile)
            .arg(&exe)
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", work.join("h"))
            .env("TMPDIR", format!("{}/", work.join("t").display()))
            .env("JAPU_SANDBOX", "seatbelt")
            .env("JAPU_ENGINE", &engine)
            .env("JAPU_AXE", axe.unwrap_or_default())
            .current_dir(&work)
            .process_group(0)
            .stdin(Stdio::inherit())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let child = child
            .spawn()
            .map_err(|_| "Seatbelt indisponível; execução cancelada")?;
        finish(child, Duration::from_secs(600))
    })();
    // Browsers may detach from the group; their command lines carry the
    // private tree, so stop them before deleting it.
    let _ = Command::new("/usr/bin/pkill")
        .args(["-9", "-f"])
        .arg(&work)
        .status();
    if fs::remove_dir_all(&work).is_err() {
        eprintln!("japu: falha na limpeza do diretório temporário");
    }
    result
}

// Linux: run the entire sequence inside one namespace so the driver socket
// and temporary profile disappear together, including on abrupt termination.
fn bubblewrap(
    browser: &str,
    exe: &Path,
    engine: &Path,
    axe: &Path,
    args: &[&str],
) -> Result<std::process::Output> {
    let mut child = Command::new("/usr/bin/bwrap");
    if let Some(interpreter) = elf_interpreter(exe) {
        let system = ["/usr/", "/lib/", "/lib64/", "/bin/"]
            .iter()
            .any(|prefix| interpreter.starts_with(prefix));
        if !system && let Ok(source) = fs::canonicalize(&interpreter) {
            child.arg("--ro-bind").arg(source).arg(&interpreter);
        }
    }
    if args.contains(&"--axe") {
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
        .arg(exe)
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
        _ if cfg!(target_os = "macos") => match browser {
            "firefox" => &["/Applications/Firefox.app/Contents/MacOS/firefox"],
            "chrome" => &["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"],
            "brave" => &["/Applications/Brave Browser.app/Contents/MacOS/Brave Browser"],
            "chromium" => &["/Applications/Chromium.app/Contents/MacOS/Chromium"],
            _ => return Err("Navegador inválido: firefox, brave, chrome ou chromium"),
        },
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
    let version = Command::new(engine_path())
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
        let firefox = path.ends_with("/firefox");
        let mut args = vec![
            "--engine",
            if firefox { "firefox" } else { "chrome" },
            "--executable-path",
            path,
            "--allowed-domains",
            host,
            "--idle-timeout",
            "45s",
        ];
        // Chromium's own Seatbelt cannot nest inside Japu's; the outer profile
        // remains the boundary. Firefox gets the equivalent via environment.
        if cfg!(target_os = "macos") && !firefox {
            args.extend(["--args", "--no-sandbox,--use-mock-keychain"]);
        }
        args.extend(["open", url]);
        browser.call(&args)?;
        Ok(browser)
    }

    pub fn call(&self, args: &[&str]) -> Result<Value> {
        self.command(args, None)
    }

    pub fn script(&self, script: &str) -> Result<Value> {
        self.command(&["eval", "--stdin"], Some(script))
    }

    fn command(&self, args: &[&str], script: Option<&str>) -> Result<Value> {
        use std::io::Write;
        let mut command = Command::new(engine_path());
        command
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("HOME", &self.home);
        if cfg!(target_os = "macos") {
            command.env("TMPDIR", env::temp_dir());
            for process in ["CONTENT", "GMP", "RDD", "SOCKET_PROCESS", "GPU", "UTILITY"] {
                command.env(format!("MOZ_DISABLE_{process}_SANDBOX"), "1");
            }
        }
        let output = command
            .process_group(0)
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
            .map_err(|_| "Falha ao executar agent-browser")?;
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
        let output = finish(child, Duration::from_secs(30))?;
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
