import re
from dataclasses import replace
from pathlib import Path
lazy from collections.abc import Iterator

from checks.base.exceptions import COMMENT, EXCEPTIONS, Issue
from checks.base.values import any_match, matches
from checks.languages.judging import exceptions_at
from checks.rules.repository.comment_rule import file_issues
from standards_rust.rules.policy import failure, kept
from standards_rust.rules.sources import rust_source
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from checks.base.comments import Source

from sm_tools.repository.core import rust
from sm_tools.shell.git import git
from sm_tools.shell.repository_data import crate_domains

CLEAN = Path("crates/clean")
DOMAINS = Path("docs/architecture/domains.toml")
ENTRY = re.compile(r"^### ([A-Za-z0-9]+)\s*$", re.MULTILINE)
MARKER = re.compile(r"// Spec: ([A-Za-z0-9]+)\.")
MARKER_FILES = FrozenOrderedSet(
    (
        "crates/clean/actors/src/ceres/flight_tail.rs",
        "crates/clean/hud/src/status_bar.rs",
        "crates/clean/session/src/progress/inventory.rs",
        "crates/clean/player/src/movement/change.rs",
        "crates/clean/player/src/movement/step.rs",
        "crates/clean/camera/src/lib.rs",
    )
)
FIXTURES = (
    "tools/cleanroom/rule_fixtures/**/*.rs",
    "tools/cleanroom/scan_fixtures/*.rs",
)


def permitted_marker_lines(path: Path, source: Source) -> FrozenOrderedSet[int]:
    if not path.is_relative_to(CLEAN):
        return FrozenOrderedSet()
    crate, *_ = path.relative_to(CLEAN).parts
    specs = FrozenList(
        spec
        for domain in crate_domains(DOMAINS, crate)
        if (spec := Path("docs/behaviours") / f"{domain}.md").is_file()
    )
    if not specs:
        return FrozenOrderedSet()
    entries = FrozenOrderedSet[str]()
    for spec in specs:
        entries |= FrozenOrderedSet(ENTRY.findall(spec.read_text(encoding="utf-8")))
    syntax = rust.parse(source.text.encode())
    lines = FrozenOrderedDict(enumerate(source.text.splitlines(), start=1))
    return FrozenOrderedSet(
        line
        for line in rust.visible_opening_comment_lines(syntax)
        if (found := MARKER.fullmatch(lines.get(line, "").strip()))
        and found[1] in entries
    )


def source_issues(file: str, *, source: Source) -> Iterator[Issue]:
    markers = (
        permitted_marker_lines(Path(file), source)
        if file in MARKER_FILES
        else FrozenOrderedSet()
    )
    if file in MARKER_FILES and not markers:
        yield Issue(
            location=file,
            message="comment exception requires a mirror marker at the start of a visible function",
        )
    ordinary = replace(
        source,
        comments=FrozenList(
            comment for comment in source.comments if comment.line not in markers
        ),
    )
    yield from file_issues(
        file,
        source=ordinary,
        kept=kept(ordinary),
        failures=FrozenOrderedDict(
            (comment, failure(comment)) for comment in ordinary.comments
        ),
    )


def main() -> int:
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
    files = FrozenOrderedSet(
        name for name in listed.stdout.split("\0") if name and Path(name).is_file()
    )
    exceptions = exceptions_at(".")
    issues = FrozenList(
        (
            *exceptions.problems,
            *(
                Issue(
                    location=EXCEPTIONS,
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
                for pattern in (*MARKER_FILES, *FIXTURES)
                if not any(matches(file, glob=pattern) for file in files)
            ),
            *(
                issue
                for file in files
                if not any_match(file, globs=FIXTURES)
                for issue in source_issues(
                    file,
                    source=rust_source(Path(file).read_text(encoding="utf-8")),
                )
            ),
        )
    )
    if issues:
        for issue in issues:
            print(f"{issue.location}: {issue.message}")
        print(f"Found {len(issues)} issues")
        return 1
    print("All checks passed")
    return 0
