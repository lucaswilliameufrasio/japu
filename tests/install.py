"""Exercise the installer using an isolated home and a built release binary."""
import hashlib
import os
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory


with TemporaryDirectory() as home:
    root = Path(home)
    env = {**os.environ, "HOME": home, "XDG_DATA_HOME": home + "/.local/share",
           "CARGO_HOME": home + "/.cargo"}
    binary = Path(os.getenv("JAPU_BINARY", "target/release/japu"))
    checksum = hashlib.sha256(binary.read_bytes()).hexdigest()
    link = root / ".local/bin/japu"
    script = ["bash", "scripts/install.sh", "--binary", binary, "--binary-sha256"]
    link.parent.mkdir(parents=True)
    link.symlink_to(root / "another-program")
    assert run([*script, checksum], env=env).returncode != 0
    assert link.readlink() == root / "another-program"
    link.unlink()
    assert run([*script, "0" * 64], env=env).returncode != 0
    assert not link.is_symlink()
    for _ in range(2):
        run([*script, checksum], env=env, check=True)
        assert hashlib.sha256(link.read_bytes()).hexdigest() == checksum
    run([link, "doctor"], env=env, check=True)
    run(["python3", "tests/options.py"], env={**env, "JAPU": str(link)}, check=True)
