from os import environ
from typing import Final, final
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSet

from sm_tools.shell.interfaces.lane.worktree import date_since, date_sources

BUILT: Final = 1_000_000_000
SOURCES: Final = FrozenList("leaf.rs", "added.rs", "root.rs")
EVERYTHING: Final = FrozenOrderedDict.of({
    "leaf.rs": True,
    "added.rs": True,
    "root.rs": True,
})
CHANGED: Final = FrozenOrderedDict.of({
    "leaf.rs": True,
    "added.rs": True,
    "root.rs": False,
})
BUILD_CONFIG: Final = FrozenList(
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
)
IDENTITY: Final = FrozenOrderedDict.of({
    "GIT_AUTHOR_NAME": "seed-dating-check",
    "GIT_AUTHOR_EMAIL": "seed-dating-check@localhost",
    "GIT_COMMITTER_NAME": "seed-dating-check",
    "GIT_COMMITTER_EMAIL": "seed-dating-check@localhost",
})
TOOLCHAIN: Final[FrozenOrderedDict[str, str]] = FrozenOrderedDict.of_pairs(
    (name, value)
    for name in (
        "PATH",
        "HOME",
        "RUSTUP_HOME",
        "RUSTUP_TOOLCHAIN",
        "CARGO_HOME",
    )
    if (value := environ.get(name))
)


def git_fixture(root: Path, *arguments: str) -> str:
    done = run("git", "-C", str(root), *arguments, env=TOOLCHAIN | IDENTITY)
    done.check_returncode()
    return done.stdout.strip()


def write(root: Path, files: OrderedMapping[str, str]) -> None:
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

    def commit(self, files: OrderedMapping[str, str], message: str) -> None:
        write(self.path, files)
        _ = git_fixture(self.path, "add", "-A")
        _ = git_fixture(self.path, "commit", "-q", "-m", message)

    def checkout(self, *clone: str, name: str = "checkout") -> Path:
        path = self.scratch / name
        _ = git_fixture(
            self.scratch, "clone", "-q", *clone, self.path.as_uri(), str(path)
        )
        return path

    def dated(self, root: Path) -> OrderedMapping[str, bool]:
        _ = date_since(root, self.built)
        return FrozenOrderedDict.of_pairs(
            (name, (root / name).stat().st_mtime > BUILT) for name in SOURCES
        )


@pytest.fixture
def origin(tmp_path: Path) -> Origin:
    path = tmp_path / "origin"
    path.mkdir()
    _ = git_fixture(path, "init", "-q", "-b", "main", ".")
    _ = git_fixture(path, "config", "commit.gpgsign", "false")
    write(
        path,
        FrozenOrderedDict.of({
            ".gitignore": "target/",
            "leaf.rs": "leaf",
            "root.rs": "root",
            "deleted.rs": "gone",
        }),
    )
    _ = git_fixture(path, "add", "-A")
    _ = git_fixture(path, "commit", "-q", "-m", "built")
    made = Origin(
        scratch=tmp_path, built=git_fixture(path, "rev-parse", "HEAD")
    )
    (path / "deleted.rs").unlink()
    made.commit(
        FrozenOrderedDict.of({"leaf.rs": "planted", "added.rs": "added"}),
        "changed",
    )
    return made


def test_a_seed_only_dates_unchanged_sources(origin: Origin) -> None:
    assert origin.dated(origin.checkout()) == CHANGED


def test_a_changed_build_configuration_file_rebuilds_everything(
    origin: Origin,
) -> None:
    for index, config in enumerate(BUILD_CONFIG):
        origin.commit(
            FrozenOrderedDict.of({config: f"changed {index}"}),
            f"configure {config}",
        )
        checkout = origin.checkout(name=f"config-{index}")
        assert origin.dated(checkout) == EVERYTHING, config


def second_word(line: str) -> str:
    _, word, *_ = line.split()
    return word


def compiled(root: Path) -> OrderedSet[str]:
    built = run(
        "cargo",
        "build",
        "--offline",
        "--workspace",
        cwd=str(root),
        env=TOOLCHAIN,
    )
    assert built.returncode == 0, built.stderr
    return FrozenOrderedSet.of(
        second_word(line)
        for line in built.stderr.splitlines()
        if line.strip().startswith("Compiling")
    )


def test_cargo_rebuilds_only_the_crate_whose_source_changed(
    tmp_path: Path,
) -> None:
    write(
        tmp_path,
        FrozenOrderedDict.of({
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
    _ = git_fixture(tmp_path, "init", "-q", "-b", "main", ".")
    _ = git_fixture(tmp_path, "config", "commit.gpgsign", "false")
    _ = git_fixture(tmp_path, "add", "-A")
    _ = git_fixture(tmp_path, "commit", "-q", "-m", "built")
    built = compiled(tmp_path)
    assert FrozenList.of(sorted(built)) == ("edited", "kept")
    seed = git_fixture(tmp_path, "rev-parse", "HEAD")
    _ = (tmp_path / "edited/src/lib.rs").write_text(
        "pub fn edited() -> u8 { 1 }\n"
    )
    _ = git_fixture(tmp_path, "commit", "-q", "-am", "edited")
    date_sources(tmp_path, ("kept/src/lib.rs", "edited/src/lib.rs"))
    _ = date_since(tmp_path, seed)
    rebuilt = compiled(tmp_path)
    assert FrozenList.of(sorted(rebuilt)) == ("edited",)
