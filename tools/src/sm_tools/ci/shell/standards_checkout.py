import sys
from os import environ
from pathlib import Path
from shutil import which
from subprocess import run
from tomllib import load
from typing import Final

USAGE: Final = """usage: standards_checkout.py

Checks out the standards revision tools/pyproject.toml pins into RUNNER_TEMP/standards and
appends the standards' tool pins (tools.env) and STANDARDS to GITHUB_ENV. CI's tools action
runs it on the runner's own python3 before uv is installed, so it uses the standard library
only."""

REPOSITORY: Final = "https://github.com/orchestra-dev/standards"


def pinned(pyproject: Path) -> str:
    with pyproject.open("rb") as file:
        project = load(file)
    match project:
        case {"tool": {"uv": {"sources": {"checks": {"rev": str(revision)}}}}}:
            return revision
        case _:
            message = f"{pyproject} pins no standards revision for checks"
            raise SystemExit(message)


def variable(name: str) -> str:
    match environ.get(name):
        case str(value):
            return value
        case _:
            message = f"standards_checkout.py: {name} is not set"
            raise SystemExit(message)


def git(*arguments: str) -> None:
    _ = run((which("git") or "git", *arguments), check=True)


def pins(tools_env: str) -> str:
    return "".join(
        f"{line}\n"
        for line in tools_env.splitlines()
        if not line.startswith("#")
    )


def checked_out(full: Path, *, revision: str) -> None:
    git("init", "-q", str(full))
    git("-C", str(full), "fetch", "-q", "--depth", "1", REPOSITORY, revision)
    git("-C", str(full), "checkout", "-q", "FETCH_HEAD")


def main() -> int:
    if sys.argv[1:]:
        _ = sys.stderr.write(f"{USAGE}\n")
        return 2
    full = Path(variable("RUNNER_TEMP")) / "standards"
    checked_out(full, revision=pinned(Path("tools/pyproject.toml")))
    kept = pins((full / "tools.env").read_text(encoding="utf-8"))
    with Path(variable("GITHUB_ENV")).open("a", encoding="utf-8") as env:
        _ = env.write(f"{kept}STANDARDS={full}\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
