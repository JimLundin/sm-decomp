from pathlib import Path
from stat import S_ISDIR
from typing import Final
lazy from collections.abc import Callable, Iterator

import msgspec
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.cleanroom.core import rules
from sm_tools.cleanroom.core.lexicon import Lexicon, parse_lexicon
from sm_tools.cleanroom.core.scan import Finding, must_decode, scan, utf8
from sm_tools.repository.core import cargo_manifest
from sm_tools.repository.core.cargo_deny import DenyRow, deny_rows
from sm_tools.shell.repository_data import RepositoryDataError, model_crates

LEXICON: Final = Path("tools/cleanroom/scan_lexicon")
PLAN: Final = Path("docs/architecture/domains.toml")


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
    path: Path, *, decode: Callable[[str], Record], text: str
) -> Record:
    try:
        return decode(text)
    except msgspec.MsgspecError as error:
        message = f"{path}: {error}"
        raise UnreadableError(message) from error


def manifest(path: Path) -> cargo_manifest.Manifest:
    return decoded(path, decode=cargo_manifest.manifest, text=read(path))


def workspace(path: Path) -> cargo_manifest.WorkspaceTable:
    text = read(path) if path.is_file() else ""
    return decoded(path, decode=cargo_manifest.workspace, text=text)


def deny(path: Path) -> FrozenList[DenyRow]:
    return FrozenList(decoded(path, decode=deny_rows, text=read(path)))


def load_policy(trusted: Path) -> rules.Policy:
    try:
        crates = model_crates(trusted / PLAN)
    except RepositoryDataError as error:
        raise UnreadableError(str(error)) from error
    found = rules.policy(
        workspace(trusted / "Cargo.toml"),
        allowed=read(trusted / rules.ALLOWED_DEPS),
        model_crates=crates,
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
        name=directory.name,
        manifest=manifest(toml) if toml is not None else None,
        sources=FrozenList(
            (path, read(file))
            for path, file in files.items()
            if rules.source_path(path)
        ),
    )


def clean_crates(root: Path) -> FrozenList[Path]:
    clean = root / rules.CLEAN
    entries = sorted(clean.iterdir()) if clean.is_dir() else ()
    return FrozenList(entry for entry in entries if entry.is_dir())


def check(root: Path, *, policy: rules.Policy) -> FrozenList[rules.Finding]:
    return rules.check(
        FrozenList(crate(directory) for directory in clean_crates(root)),
        workspace=workspace(root / "Cargo.toml"),
        policy=policy,
    )


def load_lexicon(directory: Path) -> Lexicon:
    found = parse_lexicon(
        read(directory / "salt"),
        addresses=read(directory / "addresses"),
        routes=read(directory / "routes"),
    )
    if isinstance(found, str):
        raise UnreadableError(found)
    return found


def files(path: Path) -> Iterator[Path]:
    if S_ISDIR(path.stat().st_mode):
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


def scan_path(lexicon: Lexicon, *, path: Path) -> Iterator[Finding]:
    for file in listed(path):
        text = scan_text(file, explicit=file == path)
        yield from (
            scan(lexicon, path=str(file), src=text) if text is not None else ()
        )
