import re
import sys
from dataclasses import replace
from pathlib import Path, PurePosixPath
from re import MULTILINE
from typing import Final
lazy from collections.abc import Iterator

from checks.base.comments import ParseStatus
from checks.base.exceptions import COMMENT, EXCEPTIONS, Issue
from checks.base.items import UNNAMED
from checks.base.stale import Finding, stale_exceptions
from checks.base.values import any_match, matches
from checks.languages.judging import exceptions_at
from checks.rules.repository.comment_rule import file_issues
from standards_rust.rules.policy import failure, kept
from standards_rust.rules.sources import (
    ATTRIBUTES,
    attribute_of,
    named_children,
    node_text,
    predicates,
    rust_source,
)
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from tree_sitter import Node
lazy from checks.base.comments import Source
lazy from checks.base.exceptions import ExceptionEntry, Exceptions
lazy from std.collections import OrderedMapping, OrderedSequence, OrderedSet

from sm_tools.core.repository import rust
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.io import file_task, read_text
from sm_tools.shell.application.repository.behaviours import spec_paths
from sm_tools.shell.application.repository_data import crate_domains
from sm_tools.shell.interfaces.git import git

CLEAN: Final = Path("crates/clean")
DOMAINS: Final = Path("docs/architecture/domains.toml")
ENTRY: Final = re.compile(r"^### ([A-Za-z0-9]+)\s*$", MULTILINE)
MARKER: Final = re.compile(r"// Spec: ([A-Za-z0-9]+)\.")
MARKER_FILES: Final = FrozenOrderedSet[str]((
    "crates/clean/actors/src/bosses/ridley/tail/flight.rs",
    "crates/clean/hud/src/status_bar.rs",
    "crates/clean/session/src/progress/inventory.rs",
    "crates/clean/player/src/movement/change.rs",
    "crates/clean/player/src/movement/step.rs",
    "crates/clean/camera/src/lib.rs",
))
RULE_FIXTURES: Final = "tools/tests/data/cleanroom/rule_fixtures/**/*.rs"
FIXTURES: Final = (
    RULE_FIXTURES,
    "tools/tests/data/cleanroom/scan_fixtures/*.rs",
)
EXCESSIVE_BOOLS: Final = "clippy::struct_excessive_bools"
BOOL_FIXTURES: Final = (
    "tools/tests/data/cleanroom/rule_fixtures/clean/crates/clean/demo/src/lib.rs",
    "tools/tests/data/cleanroom/rule_fixtures/lints-key__missing/crates/clean/demo/src/lib.rs",
)


def permitted_marker_lines(path: Path, source: Source) -> OrderedSet[int]:
    if not path.is_relative_to(CLEAN):
        return FrozenOrderedSet()
    crate, *_ = path.relative_to(CLEAN).parts
    pages = spec_paths(Path())
    specs = FrozenList(
        spec
        for domain in crate_domains(DOMAINS, crate=crate)
        if (spec := pages.get(domain)) is not None
    )
    if not specs:
        return FrozenOrderedSet()
    entries = FrozenOrderedSet(
        entry[1]
        for spec in specs
        for entry in ENTRY.finditer(spec.read_text(encoding="utf-8"))
    )
    syntax = rust.parse(source.text.encode())
    source_lines = source.text.splitlines()
    lines = FrozenOrderedDict(enumerate(source_lines, start=1))
    return FrozenOrderedSet(
        line
        for line in rust.visible_opening_comment_lines(syntax)
        if (found := MARKER.fullmatch(lines.get(line, "").strip()))
        and found[1] in entries
    )


def source_issues(
    source_name: str,
    *,
    source: Source,
    marker_files: OrderedSet[str],
) -> Iterator[Issue]:
    markers = (
        permitted_marker_lines(Path(source_name), source)
        if source_name in marker_files
        else FrozenOrderedSet()
    )
    if source_name in marker_files and not markers:
        yield Issue(
            location=source_name,
            message="comment exception requires a mirror marker at the start of a visible function",
        )
    ordinary = replace(
        source,
        comments=FrozenList(
            comment
            for comment in source.comments
            if comment.line not in markers
        ),
    )
    yield from file_issues(
        source_name,
        source=ordinary,
        kept=kept(ordinary),
        failures=FrozenOrderedDict(
            (comment, failure(comment)) for comment in ordinary.comments
        ),
    )


def fixture_count_issues(found: OrderedSequence[Finding]) -> Iterator[Issue]:
    fixture_paths = FrozenList(
        finding.path.as_posix()
        for finding in found
        if finding.path.full_match(RULE_FIXTURES)
    )
    for file in FrozenOrderedSet((*BOOL_FIXTURES, *fixture_paths)):
        wanted = int(file in BOOL_FIXTURES)
        count = fixture_paths.count(file)
        if count != wanted:
            yield Issue(
                location=file,
                message=f"expected {wanted} `#[expect({EXCESSIVE_BOOLS})]` declarations, found {count}",
            )


def expects_bools(arguments: Node) -> bool:
    return any(
        "".join(
            node_text(token).removeprefix("r#")
            for token in group
            if not token.is_extra
        )
        == EXCESSIVE_BOOLS
        for group in predicates(arguments)
    )


def guarded_bools(arguments: Node) -> bool:
    return any(
        guarded_group(group)
        for tree in named_children(arguments)
        if tree.type == "token_tree"
        for group in predicates(tree)
    )


def guarded_group(group: OrderedSequence[Node]) -> bool:
    match FrozenList(token for token in group if not token.is_extra):
        case [keyword, nested]:
            return (
                node_text(keyword).removeprefix("r#") == "expect"
                and nested.type == "token_tree"
                and expects_bools(nested)
            )
        case _:
            return False


def lint_attribute(source_name: str, node: Node) -> Finding | Issue | None:
    match attribute_of(node).named_children:
        case [name, arguments] if arguments.type == "token_tree":
            keyword = node_text(name).removeprefix("r#")
        case _:
            return None
    if keyword == "expect" and expects_bools(arguments):
        return Finding(
            path=PurePosixPath(source_name), rule=EXCESSIVE_BOOLS, item=UNNAMED
        )
    if keyword == "cfg_attr" and guarded_bools(arguments):
        return Issue(
            location=f"{source_name}:{node.start_point.row + 1}",
            message=f"`{EXCESSIVE_BOOLS}` needs a direct `#[expect]` declaration",
        )
    return None


def lint_attributes(file: str, source: Source) -> Iterator[Finding | Issue]:
    match source.parse_status, source.syntax:
        case ParseStatus.COMPLETE, Node() as root:
            pass
        case _:
            yield Issue(
                location=file, message="cannot parse Rust lint declarations"
            )
            return
    for node in named_children(root):
        if node.type in ATTRIBUTES and (found := lint_attribute(file, node)):
            yield found


def lint_entry_issues(entry: ExceptionEntry) -> Iterator[Issue]:
    path = str(entry.path)
    if entry.count is None:
        yield Issue(
            location=path, message=f"{entry.rule} exception needs a count"
        )
    if any(mark in path for mark in "*?["):
        yield Issue(
            location=path,
            message=f"{entry.rule} exception needs an exact path",
        )


def lint_count_issues(
    sources: OrderedMapping[str, Source],
    *,
    exceptions: Exceptions,
) -> Iterator[Issue]:
    entries = FrozenList(
        entry for entry in exceptions.entries if entry.rule == EXCESSIVE_BOOLS
    )
    declarations = FrozenList(
        declaration
        for file, source in sources.items()
        if Path(file).is_relative_to(CLEAN)
        or matches(PurePosixPath(file), glob=RULE_FIXTURES)
        for declaration in lint_attributes(file, source)
    )
    found = FrozenList(
        result for result in declarations if isinstance(result, Finding)
    )
    yield from (result for result in declarations if isinstance(result, Issue))
    for entry in entries:
        yield from lint_entry_issues(entry)
    source_findings = FrozenList(
        finding
        for finding in found
        if not finding.path.full_match(RULE_FIXTURES)
    )
    for finding in source_findings:
        if not any(
            entry.covers(finding.rule, path=finding.path, item=finding.item)
            for entry in entries
        ):
            yield Issue(
                location=finding.path.as_posix(),
                message=f"`#[expect({finding.rule})]` needs a counted exception",
            )
    yield from stale_exceptions(entries, found=source_findings)
    if any(
        matches(PurePosixPath(file), glob=RULE_FIXTURES) for file in sources
    ):
        yield from fixture_count_issues(found)


def read_sources(listing: str) -> OrderedMapping[str, Source]:
    return FrozenOrderedDict(
        (file, rust_source(read_text(path)))
        for file in FrozenOrderedSet(listing.split("\0"))
        if (path := Path(file)).is_file()
    )


def main(
    *,
    markers: OrderedSet[str] | None = None,
    fixtures: OrderedSequence[str] | None = None,
) -> int:
    marker_files = markers if markers is not None else MARKER_FILES
    fixture_globs = fixtures if fixtures is not None else FIXTURES
    listed = git(
        ".",
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
        "*.rs",
    )
    listed.check_returncode()
    sources = file_task(read_sources, listed.stdout)
    settings = exceptions_at(Path())
    exceptions = decoded(settings, str(EXCEPTIONS), refusal=SystemExit)
    if issues := FrozenList((
        *exceptions.problems,
        *lint_count_issues(sources, exceptions=exceptions),
        *(
            Issue(
                location=str(EXCEPTIONS),
                message=f"{entry.path}: Rust comment exceptions belong in the rust-comments checker",
            )
            for entry in exceptions.entries
            if entry.rule == COMMENT
        ),
        *(
            Issue(
                location=pattern,
                message="comment exception matches no checked Rust file",
            )
            for pattern in (*marker_files, *fixture_globs)
            if not any(
                matches(PurePosixPath(file), glob=pattern) for file in sources
            )
        ),
        *(
            issue
            for file, source in sources.items()
            if not any_match(PurePosixPath(file), globs=fixture_globs)
            for issue in source_issues(
                file,
                source=source,
                marker_files=marker_files,
            )
        ),
    )):
        for issue in issues:
            _ = sys.stdout.write(f"{issue.location}: {issue.message}\n")
        _ = sys.stdout.write(f"Found {len(issues)} issues\n")
        return 1
    _ = sys.stdout.write("All checks passed\n")
    return 0
