from concurrent.futures import ThreadPoolExecutor, wait
from os import environ
from shutil import which
from typing import Final, final
lazy from collections.abc import Mapping
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record

from sm_tools.ci.shell import mtimes
from sm_tools.ci.shell.mtimes import built_from, restore, touch_all
from sm_tools.shell.process import run

BUILT: Final = 1_000_000_000
SOURCES: Final = FrozenList(("leaf.rs", "added.rs", "root.rs"))
EVERYTHING: Final = FrozenOrderedDict({
    "leaf.rs": True,
    "added.rs": True,
    "root.rs": True,
})
CHANGED: Final = FrozenOrderedDict({
    "leaf.rs": True,
    "added.rs": True,
    "root.rs": False,
})
BUILD_CONFIG: Final = FrozenList((
    "Cargo.toml",
    "crates/leaf/Cargo.toml",
    "Cargo.lock",
    ".cargo/config.toml",
    ".cargo/config",
    "crates/leaf/.cargo/config.toml",
    "rust-toolchain.toml",
    "rust-toolchain",
    "crates/leaf/build.rs",
    "clippy.toml",
    "crates/leaf/.clippy.toml",
))
IDENTITY: Final = FrozenOrderedDict({
    "GIT_AUTHOR_NAME": "mtimes-check",
    "GIT_AUTHOR_EMAIL": "mtimes-check@localhost",
    "GIT_COMMITTER_NAME": "mtimes-check",
    "GIT_COMMITTER_EMAIL": "mtimes-check@localhost",
})
CARGO_SETTINGS: Final = FrozenList((
    "CARGO",
    "CARGO_TARGET_DIR",
    "CARGO_BUILD_TARGET_DIR",
    "CARGO_INCREMENTAL",
    "CARGO_BUILD_RUSTFLAGS",
    "CARGO_ENCODED_RUSTFLAGS",
    "RUSTFLAGS",
))
HANG_LIMIT: Final = 10


def identified() -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict({**environ, **IDENTITY})


def without_cargo_settings() -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (name, value)
        for name, value in identified().items()
        if name not in CARGO_SETTINGS
    )


def ran(root: Path, *command: str) -> str:
    done = run(command, cwd=root, environment=identified())
    assert done.status == 0, done.output()
    return done.stdout.decode()


def git(root: Path, *arguments: str) -> str:
    return ran(root, "git", *arguments).strip()


def write(root: Path, files: Mapping[str, str]) -> None:
    for name, text in files.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        _ = (root / name).write_text(text + "\n")


@final
@record
class Origin:
    scratch: Path
    built: str

    @property
    def path(self) -> Path:
        return self.scratch / "origin"

    def commit(self, files: Mapping[str, str], message: str) -> None:
        write(self.path, files)
        _ = git(self.path, "add", "-A")
        _ = git(self.path, "commit", "-q", "-m", message)

    def checkout(self, *clone: str, name: str = "checkout") -> Path:
        path = self.scratch / name
        _ = git(
            self.scratch, "clone", "-q", *clone, self.path.as_uri(), str(path)
        )
        return path


def restored(
    root: Path, record_text: str | None
) -> FrozenOrderedDict[str, bool]:
    (root / "target").mkdir(exist_ok=True)
    if record_text is not None:
        _ = (root / "target/.built-from").write_text(record_text + "\n")
    assert restore(root) == 0
    return FrozenOrderedDict(
        (name, (root / name).stat().st_mtime > BUILT) for name in SOURCES
    )


@pytest.fixture
def origin(tmp_path: Path) -> Origin:
    path = tmp_path / "origin"
    path.mkdir()
    _ = git(path, "init", "-q", "-b", "main", ".")
    _ = git(path, "config", "commit.gpgsign", "false")
    write(
        path,
        FrozenOrderedDict({
            ".gitignore": "target/",
            "leaf.rs": "leaf",
            "root.rs": "root",
            "deleted.rs": "gone",
        }),
    )
    _ = git(path, "add", "-A")
    _ = git(path, "commit", "-q", "-m", "built")
    made = Origin(scratch=tmp_path, built=git(path, "rev-parse", "HEAD"))
    (path / "deleted.rs").unlink()
    made.commit(
        FrozenOrderedDict({"leaf.rs": "planted", "added.rs": "added"}),
        "changed",
    )
    return made


def test_a_build_recorded_at_its_commit_rebuilds_only_the_changed_sources(
    origin: Origin,
) -> None:
    checkout = origin.checkout()
    _ = git(checkout, "checkout", "-q", origin.built)
    assert mtimes.record(checkout) == 0
    _ = git(checkout, "checkout", "-q", "main")
    assert restored(checkout, None) == CHANGED


def test_a_shallow_checkout_fetches_the_recorded_commit(origin: Origin) -> None:
    checkout = origin.checkout("--depth=1")
    assert restored(checkout, origin.built) == CHANGED


def test_a_build_without_a_record_rebuilds_everything(origin: Origin) -> None:
    assert restored(origin.checkout(), None) == EVERYTHING


def test_a_build_from_an_unknown_commit_rebuilds_everything(
    origin: Origin,
) -> None:
    assert restored(origin.checkout(), "0" * 40) == EVERYTHING


def test_a_changed_build_configuration_file_rebuilds_everything(
    origin: Origin,
) -> None:
    for index, config in enumerate(BUILD_CONFIG):
        origin.commit(
            FrozenOrderedDict({config: f"changed {index}"}),
            f"configure {config}",
        )
        checkout = origin.checkout(name=f"config-{index}")
        assert restored(checkout, origin.built) == EVERYTHING, config


def test_a_fetch_that_hangs_gives_up_and_rebuilds_everything(
    origin: Origin,
) -> None:
    checkout = origin.checkout("--depth=1")
    _ = git(checkout, "config", "protocol.ext.allow", "always")
    _ = git(checkout, "remote", "set-url", "origin", "ext::sleep 30")
    (checkout / "target").mkdir()
    _ = (checkout / "target/.built-from").write_text(origin.built + "\n")
    with ThreadPoolExecutor(1) as pool:
        found = pool.submit(built_from, checkout, 0.5)
        done, _ = wait((found,), timeout=HANG_LIMIT)
        assert found in done
        assert found.result() is None


def second_word(line: str) -> str:
    _, word, *_ = line.split()
    return word


def compiled(root: Path) -> FrozenOrderedSet[str]:
    built = run(
        ("cargo", "build", "--offline", "--workspace"),
        cwd=root,
        environment=without_cargo_settings(),
    )
    assert built.status == 0, built.output()
    return FrozenOrderedSet(
        second_word(line)
        for line in built.stderr.decode().splitlines()
        if line.strip().startswith("Compiling")
    )


def test_cargo_rebuilds_only_the_crate_whose_source_changed(
    tmp_path: Path,
) -> None:
    write(
        tmp_path,
        FrozenOrderedDict({
            ".gitignore": "target/",
            "Cargo.toml": (
                '[workspace]\nmembers = ["kept", "edited"]\nresolver = "2"'
            ),
            "kept/Cargo.toml": '[package]\nname = "kept"\nedition = "2021"',
            "kept/src/lib.rs": "pub fn kept() {}",
            "edited/Cargo.toml": '[package]\nname = "edited"\nedition = "2021"',
            "edited/src/lib.rs": "pub fn edited() {}",
        }),
    )
    _ = git(tmp_path, "init", "-q", "-b", "main", ".")
    _ = git(tmp_path, "config", "commit.gpgsign", "false")
    _ = git(tmp_path, "add", "-A")
    _ = git(tmp_path, "commit", "-q", "-m", "built")
    if which("cargo") is None:
        pytest.skip("cargo is not installed")
    first = compiled(tmp_path)
    assert sorted(first) == ["edited", "kept"]
    assert mtimes.record(tmp_path) == 0
    _ = (tmp_path / "edited/src/lib.rs").write_text(
        "pub fn edited() -> u8 { 1 }\n"
    )
    _ = git(tmp_path, "commit", "-q", "-am", "edited")
    touch_all(tmp_path)
    assert restore(tmp_path) == 0
    assert sorted(compiled(tmp_path)) == ["edited"]
