import stat
from pathlib import Path
lazy from collections.abc import Callable, Iterator

import msgspec
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.cleanroom.core import rules
from sm_tools.cleanroom.core.lexicon import Lexicon, parse_lexicon
from sm_tools.cleanroom.core.scan import Finding as ScanFinding
from sm_tools.cleanroom.core.scan import must_decode, scan, utf8
from sm_tools.repository.core import cargo_manifest
from sm_tools.repository.core.cargo_deny import DenyRow, deny_rows
from sm_tools.shell.repository_data import RepositoryDataError, model_crates

LEXICON = Path("tools/cleanroom/scan_lexicon")
PLAN = Path("docs/architecture/domains.toml")


class UnreadableError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def read_bytes(path: Path) -> bytes:
    try:
        return path.read_bytes()
    except OSError as error:
        message = f"{path}: {error}"
        raise UnreadableError(message) from error


def read(path: Path) -> str:
    text = utf8(read_bytes(path))
    if text is None:
        message = f"{path}: not UTF-8"
        raise UnreadableError(message)
    return text


def decoded[Record](
    path: Path, decode: Callable[[str], Record], text: str
) -> Record:
    try:
        return decode(text)
    except msgspec.MsgspecError as error:
        message = f"{path}: {error}"
        raise UnreadableError(message) from error


def manifest(path: Path) -> cargo_manifest.Manifest:
    return decoded(path, cargo_manifest.manifest, read(path))


def workspace(path: Path) -> cargo_manifest.WorkspaceTable:
    text = read(path) if path.is_file() else ""
    return decoded(path, cargo_manifest.workspace, text)


def deny(path: Path) -> FrozenList[DenyRow]:
    return FrozenList(decoded(path, deny_rows, read(path)))


def load_policy(trusted: Path) -> rules.Policy:
    try:
        crates = model_crates(trusted / PLAN)
    except RepositoryDataError as error:
        raise UnreadableError(str(error)) from error
    found = rules.policy(
        workspace(trusted / "Cargo.toml"),
        read(trusted / rules.ALLOWED_DEPS),
        crates,
    )
    if isinstance(found, str):
        raise UnreadableError(found)
    return found


def tree(directory: Path) -> FrozenList[tuple[str, Path]]:
    found = (
        path
        for path in directory.rglob("*")
        if path.is_file() and not path.is_symlink()
    )
    ordered = sorted(found, key=lambda path: path.relative_to(directory).parts)
    return FrozenList(
        (path.relative_to(directory).as_posix(), path) for path in ordered
    )


def crate(directory: Path) -> rules.Crate:
    files = FrozenOrderedDict(tree(directory))
    toml = files.get("Cargo.toml")
    return rules.Crate(
        directory.name,
        manifest(toml) if toml is not None else None,
        FrozenList(
            (path, read(file))
            for path, file in files.items()
            if rules.source_path(path)
        ),
    )


def clean_crates(root: Path) -> FrozenList[Path]:
    clean = root / rules.CLEAN
    entries = sorted(clean.iterdir()) if clean.is_dir() else ()
    return FrozenList(entry for entry in entries if entry.is_dir())


def check(root: Path, policy: rules.Policy) -> FrozenList[rules.Finding]:
    return rules.check(
        FrozenList(crate(directory) for directory in clean_crates(root)),
        workspace(root / "Cargo.toml"),
        policy,
    )


def load_lexicon(directory: Path) -> Lexicon:
    found = parse_lexicon(
        read(directory / "salt"),
        read(directory / "addresses"),
        read(directory / "routes"),
    )
    if isinstance(found, str):
        raise UnreadableError(found)
    return found


def files(path: Path) -> Iterator[Path]:
    if stat.S_ISDIR(path.stat().st_mode):
        for child in sorted(path.iterdir()):
            yield from files(child)
    else:
        yield path


def scan_text(path: Path, *, explicit: bool) -> str | None:
    text = utf8(read_bytes(path))
    if text is None and must_decode(path.suffix, explicit=explicit):
        message = f"{path}: not UTF-8"
        raise UnreadableError(message)
    return text


def listed(path: Path) -> FrozenList[Path]:
    try:
        return FrozenList(files(path))
    except OSError as error:
        message = f"{path}: {error}"
        raise UnreadableError(message) from error


def scan_path(lexicon: Lexicon, path: Path) -> Iterator[ScanFinding]:
    for file in listed(path):
        text = scan_text(file, explicit=file == path)
        yield from scan(lexicon, str(file), text) if text is not None else ()
