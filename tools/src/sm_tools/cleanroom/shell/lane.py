import os
import shlex
import shutil
import stat
from dataclasses import dataclass
from enum import Enum, auto
from pathlib import Path
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.cleanroom.core.admission import (
    GitSnapshot,
    breaches,
    first_breach,
)
from sm_tools.cleanroom.core.lanes import (
    ISOLATED_CONFIG,
    NO_ATTRIBUTES,
    Refusal,
    home_refusal,
    host_environment,
    isolated_environment,
    name_refusal,
)
from sm_tools.shell.process import Finished, run

EXPORTS = "/cleanroom"


class CleanroomError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def refuse(found: Refusal | None) -> None:
    if found is not None:
        raise CleanroomError(found.text)


def accepted[Value](found: Value | Refusal) -> Value:
    if isinstance(found, Refusal):
        raise CleanroomError(found.text)
    return found


def finished(
    command: Sequence[str],
    *,
    cwd: Path | None = None,
    environment: Mapping[str, str] | None = None,
    stdin: bytes = b"",
) -> Finished:
    try:
        return run(command, cwd=cwd, environment=environment, stdin=stdin)
    except OSError as error:
        message = f"{shlex.join(command)}: {error}"
        raise CleanroomError(message) from error


def checked(done: Finished, command: Sequence[str]) -> bytes:
    if done.status:
        said = done.stderr.decode("utf-8", errors="replace").strip()
        message = f"{shlex.join(command)} failed: {said}"
        raise CleanroomError(message)
    return done.stdout


def output(
    command: Sequence[str],
    *,
    cwd: Path | None = None,
    environment: Mapping[str, str] | None = None,
    stdin: bytes = b"",
) -> str:
    done = finished(command, cwd=cwd, environment=environment, stdin=stdin)
    return checked(done, command).decode("utf-8")


@dataclass(frozen=True, slots=True)
class Git:
    prefix: FrozenList[str]
    environment: Mapping[str, str]

    def command(self, *args: str) -> FrozenList[str]:
        return FrozenList((*self.prefix, *args))

    def __call__(self, *args: str, stdin: bytes = b"") -> str:
        return output(
            self.command(*args), environment=self.environment, stdin=stdin
        )

    def raw(self, *args: str, stdin: bytes = b"") -> Finished:
        return finished(
            self.command(*args), environment=self.environment, stdin=stdin
        )

    def bytes(self, *args: str) -> bytes:
        command = self.command(*args)
        done = finished(command, environment=self.environment)
        return checked(done, command)


def host_git(
    directory: Path, *, environment: Mapping[str, str] = os.environ
) -> Git:
    return Git(
        FrozenList(("git", *NO_ATTRIBUTES, "-C", str(directory))),
        host_environment(environment),
    )


def git(directory: Path) -> Git:
    return Git(
        FrozenList(("git", *ISOLATED_CONFIG, "-C", str(directory))),
        isolated_environment(os.environ),
    )


def repository() -> Path:
    return Path(host_git(Path())("rev-parse", "--show-toplevel").strip())


def resolved(path: Path, what: str) -> Path:
    try:
        return path.resolve(strict=True)
    except OSError as error:
        message = f"{what} {path}: {error}"
        raise CleanroomError(message) from error


def exports_root() -> Path:
    root = resolved(
        Path(os.environ.get("CLEANROOM_ROOT", EXPORTS)), "the exports' root"
    )
    home = os.environ.get("HOME")
    known = str(Path(home).resolve()) if home else None
    refuse(home_refusal(str(root), known))
    return root


def metadata(path: Path) -> os.stat_result:
    try:
        return path.lstat()
    except OSError as error:
        message = f"{path}: {error}"
        raise CleanroomError(message) from error


def inode(path: Path) -> str:
    found = metadata(path)
    return f"{found.st_dev} {found.st_ino}\n"


@dataclass(frozen=True, slots=True)
class Lane:
    export: Path
    dir: Path

    @classmethod
    def of(cls, name: str) -> Lane:
        refuse(name_refusal(name))
        root = exports_root()
        return cls(root / name, root / f"{name}.lane")

    @property
    def brief(self) -> Path:
        return self.dir / "brief.md"

    @property
    def export_root(self) -> Path:
        return self.dir / "export-root"

    @property
    def baseline(self) -> Path:
        return self.dir / "baseline.git"

    @property
    def git_inode(self) -> Path:
        return self.dir / "git-inode"

    @property
    def git_config(self) -> Path:
        return self.dir / "git-config"

    def record_git(self) -> None:
        exported = self.export / ".git"
        _ = self.git_inode.write_text(inode(exported), encoding="utf-8")
        _ = shutil.copyfile(exported / "config", self.git_config)


def read_text(path: Path) -> str:
    try:
        return path.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        message = f"{path}: {error}"
        raise CleanroomError(message) from error


def write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    _ = path.write_text(text, encoding="utf-8")


def read_bytes(path: Path) -> bytes:
    try:
        return path.read_bytes()
    except OSError as error:
        message = f"{path}: {error}"
        raise CleanroomError(message) from error


def held_bytes(path: Path) -> bytes | None:
    try:
        return path.read_bytes()
    except OSError:
        return None


class Kind(Enum):
    FOLDER = auto()
    FILE = auto()
    OTHER = auto()


def kind_of(entry: os.DirEntry[str]) -> Kind:
    if entry.is_dir(follow_symlinks=False):
        return Kind.FOLDER
    return Kind.FILE if entry.is_file(follow_symlinks=False) else Kind.OTHER


def walked(top: Path) -> Iterator[tuple[Path, Kind]]:
    for entry in sorted(os.scandir(top), key=lambda found: found.name):
        kind = kind_of(entry)
        yield Path(entry.path), kind
        yield from walked(Path(entry.path)) if kind is Kind.FOLDER else ()


def empty_folder(path: Path) -> bool:
    try:
        return stat.S_ISDIR(path.lstat().st_mode) and not any(path.iterdir())
    except OSError:
        return False


def snapshot(lane: Lane, src: Path) -> GitSnapshot:
    pointers = (
        src / "objects/info/alternates",
        src / "objects/info/http-alternates",
    )
    return GitSnapshot(
        str(src),
        held_bytes(src / "config") == read_bytes(lane.git_config),
        FrozenOrderedDict(
            (folder, empty_folder(src / folder)) for folder in ("info", "hooks")
        ),
        FrozenList(sorted(path.name for path in src.iterdir())),
        FrozenList(
            str(path) for path, kind in walked(src) if kind is Kind.OTHER
        ),
        FrozenList(str(path) for path in pointers if os.path.lexists(path)),
        FrozenList(
            str(path)
            for path, _ in walked(lane.export)
            if path.name == ".git" and not path.is_relative_to(src)
        ),
    )


def git_breaches(lane: Lane) -> FrozenList[str]:
    src = lane.export / ".git"
    found = metadata(src)
    early = first_breach(
        str(src),
        is_dir=stat.S_ISDIR(found.st_mode),
        recorded=read_bytes(lane.git_inode).decode("utf-8", errors="replace"),
        actual=f"{found.st_dev} {found.st_ino}\n",
    )
    return early or breaches(snapshot(lane, src))
