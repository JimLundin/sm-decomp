from pathlib import Path
from stat import S_ISDIR
from typing import Final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence
from std.result import Err, catching

from sm_tools.core.cleanroom import rules
from sm_tools.core.cleanroom.lexicon import Lexicon, parse_lexicon
from sm_tools.core.cleanroom.scan import Finding, must_decode, scan, utf8
from sm_tools.core.repository.data import RepositoryDataError
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.io import (
    directory_entries,
    file_task,
    is_directory,
    is_file,
    matching_files,
)
from sm_tools.shell.application.repository import cargo_manifest
from sm_tools.shell.application.repository_data import model_crates
lazy from sm_tools.core.repository.cargo_manifest import (
    Manifest,
    WorkspaceTable,
)

LEXICON: Final = Path("tools/cleanroom/scan_lexicon")
PLAN: Final = Path("docs/architecture/domains.toml")


class UnreadableError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


def read_bytes(path: Path) -> bytes:
    match found := catching(OSError)(path.read_bytes)():
        case Err():
            message = f"{path}: {found.error}"
            raise UnreadableError(message) from found.error
        case _:
            return found.value


def read(path: Path) -> str:
    text = utf8(read_bytes(path))
    if text is None:
        message = f"{path}: not UTF-8"
        raise UnreadableError(message)
    return text


def manifest(path: Path) -> Manifest:
    found = cargo_manifest.manifest(read(path))
    return decoded(found, str(path), refusal=UnreadableError)


def workspace(path: Path) -> WorkspaceTable:
    text = read(path) if is_file(path) else ""
    return decoded(
        cargo_manifest.workspace(text), str(path), refusal=UnreadableError
    )


def load_policy(trusted: Path) -> rules.Policy:
    crates = catching(RepositoryDataError)(model_crates)(trusted / PLAN)
    match crates:
        case Err():
            raise UnreadableError(str(crates.error)) from crates.error
        case _:
            pass
    match found := rules.policy(
        file_task(workspace, trusted / "Cargo.toml"),
        allowed=file_task(read, trusted / rules.ALLOWED_DEPS),
        model_crates=crates.value,
    ):
        case str():
            raise UnreadableError(found)
        case _:
            return found


def tree(directory: Path) -> Iterator[tuple[str, Path]]:
    found = (
        path
        for path in matching_files(directory, "**/*")
        if path.is_file() and not path.is_symlink()
    )
    ordered = sorted(found)
    return ((path.relative_to(directory).as_posix(), path) for path in ordered)


def crate(directory: Path) -> rules.Crate:
    files = FrozenOrderedDict(source=tree(directory))
    toml = files.get("Cargo.toml")
    return rules.Crate(
        name=directory.name,
        manifest=manifest(toml) if toml is not None else None,
        sources=FrozenList.of(
            (path, read(file))
            for path, file in files.items()
            if rules.source_path(path)
        ),
    )


def clean_crates(root: Path) -> Iterator[Path]:
    clean = root / rules.CLEAN
    entries = sorted(directory_entries(clean)) if is_directory(clean) else ()
    return (entry for entry in entries if entry.is_dir())


def check(root: Path, policy: rules.Policy) -> OrderedSequence[rules.Finding]:
    findings = rules.check(
        (crate(directory) for directory in clean_crates(root)),
        workspace=workspace(root / "Cargo.toml"),
        policy=policy,
    )
    return FrozenList.of(findings)


def load_lexicon(directory: Path) -> Lexicon:
    match found := parse_lexicon(
        read(directory / "salt"),
        addresses=read(directory / "addresses"),
        routes=read(directory / "routes"),
    ):
        case str():
            raise UnreadableError(found)
        case _:
            return found


def files(path: Path) -> Iterator[Path]:
    if S_ISDIR(file_task(path.stat).st_mode):
        for child in sorted(directory_entries(path)):
            yield from files(child)
    else:
        yield path


def scan_text(path: Path, *, explicit: bool) -> str | None:
    text = utf8(read_bytes(path))
    if text is None and must_decode(path.suffix, explicit=explicit):
        message = f"{path}: not UTF-8"
        raise UnreadableError(message)
    return text


@catching(OSError)
def collected_files(path: Path) -> FrozenList[Path]:
    return FrozenList.of(files(path))


def listed(path: Path) -> FrozenList[Path]:
    match found := collected_files(path):
        case Err():
            message = f"{path}: {found.error}"
            raise UnreadableError(message) from found.error
        case _:
            return found.value


def scan_path(lexicon: Lexicon, path: Path) -> Iterator[Finding]:
    for file in listed(path):
        text = scan_text(file, explicit=file == path)
        yield from (
            scan(lexicon, source_name=str(file), src=text)
            if text is not None
            else ()
        )
