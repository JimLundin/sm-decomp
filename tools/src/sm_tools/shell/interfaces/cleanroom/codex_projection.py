from glob import translate
from pathlib import Path
from re import fullmatch
from stat import S_ISDIR, S_ISREG
from typing import Final, final
lazy from collections.abc import Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSequence,
    OrderedSet,
)
from std.record import record

from sm_tools.core.cleanroom.confine import Role
from sm_tools.shell.application.io import (
    file_task,
    is_directory,
    is_file,
    matching_files,
    resolved,
    temporary_directory,
    write_text,
)
from sm_tools.shell.application.process import output

WORKSPACE: Final = Path("/workspace")
CLEAN: Final = Path("crates/clean")
GIT: Final = "/usr/bin/git"
GIT_ENV: Final = FrozenOrderedDict[str, str](
    ("PATH", "/usr/bin:/bin"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
)


@final
@record
class Projection:
    read: FrozenList[Path]
    write: FrozenList[Path]


def verify_lane(worktree: Path, branch: str, *, base: str) -> str:
    marker = worktree / ".git"
    if (
        not is_file(marker)
        or file_task(marker.is_symlink)
        or not branch.startswith("lane/")
    ):
        message = "use an existing linked lane worktree"
        raise ValueError(message)
    found = output(
        GIT,
        "rev-parse",
        "--show-toplevel",
        "--symbolic-full-name",
        "HEAD",
        cwd=worktree,
        env=GIT_ENV,
    )
    expected = output(
        GIT,
        "rev-parse",
        "--verify",
        "--end-of-options",
        f"{base}^{{commit}}",
        cwd=worktree,
        env=GIT_ENV,
    )
    actual = output(GIT, "rev-parse", "HEAD", cwd=worktree, env=GIT_ENV)
    if (
        found.returncode
        or expected.returncode
        or actual.returncode
        or FrozenList.of(found.stdout.decode().splitlines())
        != (str(worktree), f"refs/heads/{branch}")
        or actual.stdout != expected.stdout
    ):
        message = "lane worktree does not match PATH, BRANCH and BASE"
        raise ValueError(message)
    compare = output(
        GIT,
        "--no-optional-locks",
        "diff",
        "--quiet",
        "--no-ext-diff",
        "HEAD",
        "--",
        cwd=worktree,
        env=GIT_ENV,
    )
    staged = output(
        GIT,
        "--no-optional-locks",
        "diff",
        "--cached",
        "--quiet",
        "--no-ext-diff",
        "HEAD",
        "--",
        cwd=worktree,
        env=GIT_ENV,
    )
    if compare.returncode or staged.returncode:
        message = "the linked lane must match BASE without tracked edits"
        raise ValueError(message)
    return expected.stdout.decode().strip()


def selected_paths(
    worktree: Path,
    *,
    deny: OrderedSequence[str],
    allow: OrderedSequence[str],
) -> OrderedSet[Path]:
    indexed = output(
        GIT, "ls-files", "--cached", "-z", cwd=worktree, env=GIT_ENV
    )
    if indexed.returncode:
        message = "cannot read the clean-room lane index"
        raise ValueError(message)
    with temporary_directory(prefix="sm-cleanroom-ignore-") as folder:
        if output(
            GIT, "init", "-q", "--template=", cwd=folder, env=GIT_ENV
        ).returncode:
            message = "cannot initialize clean-room path matcher"
            raise ValueError(message)
        write_text(
            folder / ".gitignore",
            "".join(f"/{pattern}\n" for pattern in deny),
        )
        rules = output(
            GIT,
            "-c",
            "core.excludesFile=/dev/null",
            "check-ignore",
            "--no-index",
            "-z",
            "--stdin",
            cwd=folder,
            stdin=indexed.stdout,
            env=GIT_ENV,
        )
        if rules.returncode not in {0, 1}:
            message = "cannot evaluate confined path rules"
            raise ValueError(message)
    hidden = FrozenOrderedSet.of(rules.stdout.split(b"\0"))
    patterns = FrozenList.of(
        translate(pattern, recursive=True, include_hidden=True)
        for pattern in allow
    )
    visible = (
        entry.decode("utf-8")
        for entry in indexed.stdout.split(b"\0")
        if entry and entry not in hidden
    )
    return FrozenOrderedSet.of(
        Path(name)
        for name in visible
        if any(fullmatch(pattern, name) for pattern in patterns)
    )


def safe_file(worktree: Path, path: Path) -> bool:
    source = worktree / path
    stat = file_task(source.lstat)
    return (
        S_ISREG(stat.st_mode)
        and stat.st_nlink == 1
        and resolved(source, strict=True) == source
    )


def write_paths(
    worktree: Path,
    role: Role,
    *,
    crates: OrderedSequence[str],
    visible: OrderedSet[Path],
) -> Iterator[Path]:
    if role is Role.REVIEWER and crates:
        message = "Codex reviewers do not accept --write-crate"
        raise ValueError(message)
    if role is Role.IMPLEMENTER and not crates:
        message = "Codex implementers require --write-crate crates/clean/NAME"
        raise ValueError(message)
    for name in FrozenOrderedSet.of(crates):
        crate = Path(name)
        manifest = crate / "Cargo.toml"
        if (
            name != crate.as_posix()
            or crate.parent != CLEAN
            or manifest not in visible
            or not fullmatch(r"[a-z][a-z0-9_-]*", crate.name)
        ):
            message = f"expected an existing clean crate: {name}"
            raise ValueError(message)
        yield manifest
        yield from owned_directories(worktree, crate, visible=visible)


def owned_directories(
    worktree: Path,
    crate: Path,
    *,
    visible: OrderedSet[Path],
) -> Iterator[Path]:
    for directory in (crate / "src", crate / "tests"):
        source = worktree / directory
        if not file_task(source.exists):
            continue
        if not is_directory(source) or resolved(source, strict=True) != source:
            message = f"cannot project linked directory: {directory}"
            raise ValueError(message)
        verify_directory(worktree, source, visible=visible)
        yield directory


def verify_directory(
    worktree: Path,
    source: Path,
    *,
    visible: OrderedSet[Path],
) -> None:
    for entry in matching_files(source, "**/*"):
        relative = entry.relative_to(worktree)
        if S_ISDIR(file_task(entry.lstat).st_mode) and not file_task(
            entry.is_mount
        ):
            continue
        if relative not in visible or not safe_file(worktree, relative):
            message = f"unauthorized entry in writable directory: {relative}"
            raise ValueError(message)


def project(
    worktree: Path,
    role: Role,
    *,
    deny: OrderedSequence[str],
    allow: OrderedSequence[str],
    crates: OrderedSequence[str],
) -> Projection:
    visible = selected_paths(worktree, deny=deny, allow=allow)
    for path in visible:
        if not safe_file(worktree, path):
            message = f"cannot project linked or nonregular path: {path}"
            raise ValueError(message)
    write = FrozenList.of(
        write_paths(worktree, role, crates=crates, visible=visible)
    )
    return Projection(
        read=FrozenList.of(
            path
            for path in visible
            if not any(path.is_relative_to(item) for item in write)
        ),
        write=write,
    )
