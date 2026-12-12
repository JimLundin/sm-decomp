import re
from dataclasses import replace
from itertools import chain
from pathlib import Path
from re import MULTILINE
from typing import Final, final
lazy from collections.abc import Sequence

from checks.base.exceptions import COMMENT
from msgspec import DecodeError
from msgspec.toml import decode
from standards_rust.rules.policy import source_issues
from standards_rust.rules.sources import rust_source
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from checks.base.comments import Source

from sm_tools.repository.core import rust
from sm_tools.shell.repository_data import crate_domains

CLEAN: Final = Path("crates/clean")
DOMAINS: Final = Path("docs/architecture/domains.toml")
EXCEPTIONS: Final = Path("exceptions.toml")
ENTRY: Final = re.compile(r"^### ([A-Za-z0-9]+)\s*$", MULTILINE)
MARKER: Final = re.compile(r"// Spec: ([A-Za-z0-9]+)\.")
NO_MARKER: Final = "comment exception requires a mirror marker at the start of a visible function"


def spec_entries(spec: Path) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(ENTRY.findall(spec.read_text(encoding="utf-8")))


def permitted_marker_lines(
    path: Path, *, source: Source
) -> FrozenOrderedSet[int]:
    if not path.is_relative_to(CLEAN):
        return FrozenOrderedSet()
    crate, *_ = path.relative_to(CLEAN).parts
    specs = FrozenList(
        spec
        for domain in crate_domains(DOMAINS, crate=crate)
        if (spec := Path("docs/behaviours") / f"{domain}.md").is_file()
    )
    if not specs:
        return FrozenOrderedSet()
    entries = FrozenOrderedSet(
        chain.from_iterable(spec_entries(spec) for spec in specs)
    )
    syntax = rust.parse(source.text.encode())
    lines = FrozenOrderedDict(enumerate(source.text.splitlines(), start=1))
    return FrozenOrderedSet(
        line
        for line in rust.visible_opening_comment_lines(syntax)
        if (found := MARKER.fullmatch(lines.get(line, "").strip()))
        and found[1] in entries
    )


def comment_lines(file: str, *, source: Source) -> FrozenList[str]:
    return FrozenList(
        f"{issue.location}: {issue.message}"
        for issue in source_issues(FrozenOrderedDict(((file, source),)))
        if issue.rule == COMMENT
    )


def marker_issues(file: str) -> FrozenList[str]:
    source = rust_source(Path(file).read_text(encoding="utf-8"))
    allowed = permitted_marker_lines(Path(file), source=source)
    if not allowed:
        return FrozenList((
            f"{file}: {NO_MARKER}",
            *comment_lines(file, source=source),
        ))
    ordinary = replace(
        source,
        comments=FrozenList(
            comment
            for comment in source.comments
            if comment.line not in allowed
        ),
    )
    return comment_lines(file, source=ordinary)


@final
@record
class ExceptionEntry:
    path: str
    rule: str


@final
@record
class ExceptionsFile:
    exception: Sequence[ExceptionEntry] = FrozenList()


def excepted_files() -> FrozenList[str]:
    try:
        entries = decode(EXCEPTIONS.read_bytes(), type=ExceptionsFile).exception
    except DecodeError as error:
        message = f"{EXCEPTIONS}: {error}"
        raise SystemExit(message) from error
    return FrozenList(entry.path for entry in entries if excepted_source(entry))


def excepted_source(entry: ExceptionEntry) -> bool:
    return (
        entry.rule == COMMENT
        and entry.path.endswith(".rs")
        and Path(entry.path).is_file()
    )


def main() -> int:
    if issues := FrozenList(
        issue for file in excepted_files() for issue in marker_issues(file)
    ):
        for issue in issues:
            print(issue)
        print(f"Found {len(issues)} issues")
        return 1
    print("All checks passed")
    return 0
