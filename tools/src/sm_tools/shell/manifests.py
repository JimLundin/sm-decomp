import os
from pathlib import Path

lazy from ordered import FrozenList

from sm_tools.core import manifests
from sm_tools.shell import process


class ManifestError(ValueError):
    pass


def checkout(root: Path) -> Path | None:
    installed_from = Path(__file__).resolve().parents[4]
    return next(
        (
            candidate
            for candidate in (root, installed_from)
            if (candidate / "crates/tools/Cargo.toml").is_file()
        ),
        None,
    )


def read(root: Path, kind: str, path: Path) -> bytes:
    done = process.run(
        (
            os.environ.get("CARGO", "cargo"),
            "run",
            "--locked",
            "-q",
            "--profile",
            "verify",
            "-p",
            "tools",
            "--bin",
            "tools",
            "--",
            "manifest",
            kind,
            str((root / path).resolve()),
        ),
        cwd=checkout(root),
    )
    if done.status:
        raise ManifestError(done.output().strip())
    return done.stdout


def baseline(root: Path, path: Path) -> FrozenList[manifests.BaselineCase]:
    return manifests.baseline(read(root, "baseline", path))


def index(root: Path, path: Path) -> FrozenList[manifests.IndexCase]:
    return manifests.index(read(root, "index", path))


def domains(root: Path, path: Path) -> FrozenList[str]:
    return manifests.domains(read(root, "domains", path))


def lock(root: Path, path: Path) -> FrozenList[manifests.LockRow]:
    return manifests.lock(read(root, "lock", path))
