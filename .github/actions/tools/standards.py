import os
import subprocess
import tomllib
from pathlib import Path

REPOSITORY = "https://github.com/orchestra-dev/standards.git"


def pinned() -> str:
    with Path("tools/pyproject.toml").open("rb") as file:
        project = tomllib.load(file)
    return project["tool"]["uv"]["sources"]["checks"]["rev"]


def git(*arguments: str) -> None:
    subprocess.run(("git", *arguments), check=True)


def main() -> None:
    full = Path(os.environ["RUNNER_TEMP"]) / "standards"
    git("init", "-q", str(full))
    git("-C", str(full), "fetch", "-q", "--depth", "1", REPOSITORY, pinned())
    git("-C", str(full), "checkout", "-q", "FETCH_HEAD")
    python = (full / ".python-version").read_text(encoding="utf-8").strip()
    with Path(os.environ["GITHUB_ENV"]).open("a", encoding="utf-8") as env:
        env.write(f"STANDARDS={full}\nPYTHON={python}\n")


main()
