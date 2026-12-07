import re
from dataclasses import replace
from pathlib import Path

from checks.base.catalog import validate
from checks.base.comments import Source, sources
from checks.base.exceptions import COMMENT, Exceptions, Issue
from checks.gates.shared import exceptions_at
from checks.rules.repository.comment_rule import comment_issues, file_issues
from ordered.types import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from standards_rust.rules.catalog import RUST_RULES

from sm_tools.repository.core import rust
from sm_tools.shell.process import checked
from sm_tools.shell.repository_data import crate_domains

CLEAN = Path("crates/clean")
DOMAINS = Path("docs/architecture/domains.toml")
ENTRY = re.compile(r"^### ([A-Za-z0-9]+)\s*$", re.MULTILINE)
MARKER = re.compile(r"// Spec: ([A-Za-z0-9]+)\.")
FIXTURES = FrozenOrderedSet((
    "tools/cleanroom/rule_fixtures/**/*.rs",
    "tools/cleanroom/scan_fixtures/*.rs",
))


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
        entries |= FrozenOrderedSet(
            ENTRY.findall(spec.read_text(encoding="utf-8"))
        )
    syntax = rust.parse(source.text.encode())
    lines = FrozenOrderedDict(enumerate(source.text.splitlines(), start=1))
    return FrozenOrderedSet(
        line
        for line in rust.visible_opening_comment_lines(syntax)
        if (found := MARKER.fullmatch(lines.get(line, "").strip()))
        and found[1] in entries
    )


def marker_issues(file: str, source: Source) -> FrozenList[Issue]:
    allowed = permitted_marker_lines(Path(file), source)
    if not allowed:
        return FrozenList((
            Issue(
                file,
                "comment exception requires a mirror marker at the start of a visible function",
            ),
            *file_issues("rust", file, source),
        ))
    ordinary = replace(
        source,
        comments=FrozenList(
            comment
            for comment in source.comments
            if comment.line not in allowed
        ),
    )
    return FrozenList(file_issues("rust", file, ordinary))


def main() -> int:
    files = FrozenList(
        name
        for name in checked((
            "git",
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            "*.rs",
        ))
        .decode()
        .split("\0")
        if name and Path(name).is_file()
    )
    loaded = exceptions_at(".")
    exceptions = Exceptions(
        FrozenList(entry for entry in loaded.entries if entry.rule == COMMENT),
        loaded.problems,
    )
    texts = FrozenOrderedDict(
        (name, Path(name).read_text(encoding="utf-8")) for name in files
    )
    parsed = sources("rust", texts)
    markers = Exceptions(
        FrozenList(
            entry for entry in exceptions.entries if entry.path not in FIXTURES
        ),
        FrozenList(),
    )
    issues = (
        *validate(RUST_RULES, exceptions, files, FrozenOrderedSet()),
        *(
            Issue(
                entry.path,
                "a Rust comment exception must name one checked Rust file",
            )
            for entry in markers.entries
            if entry.path not in parsed
        ),
        *comment_issues(
            "rust",
            FrozenOrderedDict(
                (file, source)
                for file, source in parsed.items()
                if not exceptions.covers(COMMENT, file)
            ),
        ),
        *(
            issue
            for file, source in parsed.items()
            if markers.covers(COMMENT, file)
            for issue in marker_issues(file, source)
        ),
    )
    if issues:
        for issue in issues:
            print(f"{issue.path}: {issue.message}")
        print(f"Found {len(issues)} issues")
        return 1
    print("All checks passed")
    return 0
