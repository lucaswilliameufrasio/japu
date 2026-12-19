use crate::Result;
use serde_json::Value;
use std::{env, fs, os::unix::fs::DirBuilderExt, path::PathBuf, process::Command};

// Run the entire sequence inside one namespace so the driver socket and
// temporary profile disappear together, including on abrupt termination.
pub fn isolate() -> Result<()> {
    use std::os::unix::process::CommandExt;
    let exe = env::current_exe().map_err(|_| "Executável indisponível")?;
    if exe == std::path::Path::new("/app/japu") {
        // Bubblewrap's reaper owns PID 1. Never recursively relaunch on mismatch.
        if std::process::id() != 2 || std::path::Path::new("/home").exists() {
            return Err("Isolamento não confirmado");
        }
        return Ok(());
    }
    let engine = exe
        .parent()
        .and_then(|p| p.parent())
        .ok_or("Instalação incompleta")?
        .join("runtime/node_modules/@agent-browser/cli-linux-x64-gnu/bin/agent-browser");
    if !engine.is_file() {
        return Err("Instale o motor local conforme README");
    }
    let mut child = Command::new("/usr/bin/bwrap");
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
        .args(env::args_os().skip(1));
    let _ = child.exec();
    Err("Bubblewrap indisponível; execução cancelada")
}

pub fn check() -> Result<PathBuf> {
    let firefox = Command::new("firefox")
        .arg("--version")
        .output()
        .map_err(|_| "Firefox ausente")?;
    let version = String::from_utf8_lossy(&firefox.stdout);
    if !firefox.status.success()
        || !version.split_whitespace().any(|s| {
            s.split('.')
                .next()
                .and_then(|v| v.parse::<u32>().ok())
                .is_some_and(|v| v >= 150)
        })
    {
        return Err("Requer Firefox 150+");
    }
    let bin = PathBuf::from("/app/agent-browser");
    let version = Command::new(&bin)
        .arg("--version")
        .output()
        .map_err(|_| "Instale agent-browser 0.45.1 (README)")?;
    if !version.status.success()
        || String::from_utf8_lossy(&version.stdout).trim() != "agent-browser 0.45.1"
    {
        return Err("Requer agent-browser 0.45.1");
    }
    Ok(bin)
}

pub struct Browser {
    bin: PathBuf,
    home: PathBuf,
    active: bool,
}

impl Browser {
    pub fn open(bin: PathBuf, url: &str, host: &str) -> Result<Self> {
        let home = env::temp_dir().join(format!("japu-{}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&home)
            .map_err(|_| "Não foi possível isolar a sessão")?;
        let browser = Self {
            bin,
            home,
            active: true,
        };
        browser.call(&[
            "--engine",
            "firefox",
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
        let output = Command::new("timeout")
            .args(["-k", "2s", "30s"])
            .arg(&self.bin)
            .env_clear()
            .env("PATH", env::var_os("PATH").unwrap_or_default())
            .env("HOME", &self.home)
            .env("AGENT_BROWSER_SOCKET_DIR", self.home.join("s"))
            .current_dir(&self.home)
            .args(["--json", "--session", "japu"])
            .args(args)
            .output()
            .map_err(|_| "Falha ao executar agent-browser via timeout")?;
        if !output.status.success() {
            return Err(match args[0] {
                "--engine" => "Falha ao abrir Firefox ou acessar servidor local",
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
