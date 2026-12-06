from sm_tools.shell.process import run

BUILD = ("cargo", "build", "--locked", "-q", "--release", "-p", "app")
REPORT = (
    "cargo",
    "run",
    "--locked",
    "-q",
    "-p",
    "tools",
    "--bin",
    "tools",
    "--",
    "engine-size",
    "target/release/super-metroid",
    "scenarios/engine-size.toml",
)


def report() -> int:
    done = run(REPORT, capture_stderr=False)
    print(done.stdout.decode("utf-8", errors="replace"), end="")
    return done.status


def main() -> int:
    return run(BUILD, capture_stderr=False).status or report()
