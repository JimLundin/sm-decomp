import re
from dataclasses import replace
from pathlib import Path

import tree_sitter_rust
from checks.core.comment_rule import comment_issues, file_issues
from checks.core.comments import Source, sources
from checks.core.exceptions import COMMENT, Exceptions, Issue, load, validate
from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from tree_sitter import Language, Node, Parser

from sm_tools.shell.process import checked

CLEAN = Path("crates/clean")
RUST = Language(tree_sitter_rust.language())
ENTRY = re.compile(r"^### ([A-Za-z0-9]+)\s*$", re.MULTILINE)
MARKER = re.compile(r"// Spec: ([A-Za-z0-9]+)\.")
FIXTURES = FrozenOrderedSet((
    "tools/cleanroom/rule_fixtures/**/*.rs",
    "tools/cleanroom/scan_fixtures/*.rs",
))


def opening_markers(node: Node) -> FrozenList[Node]:
    if node.type == "function_item" and any(
        child.type == "visibility_modifier" for child in node.named_children
    ):
        body = node.child_by_field_name("body")
        if body is not None and body.named_children:
            first = body.named_children[0]
            if first.type == "line_comment":
                return FrozenList((first,))
    return FrozenList(
        marker
        for child in node.named_children
        for marker in opening_markers(child)
    )


def permitted_marker_lines(path: Path, source: Source) -> FrozenOrderedSet[int]:
    if not path.is_relative_to(CLEAN):
        return FrozenOrderedSet()
    domain = path.relative_to(CLEAN).parts[0].replace("_", "-")
    spec = Path("docs/behaviours") / f"{domain}.md"
    if not spec.is_file():
        return FrozenOrderedSet()
    entries = FrozenOrderedSet(ENTRY.findall(spec.read_text(encoding="utf-8")))
    tree = Parser(RUST).parse(source.text.encode())
    lines = FrozenList(source.text.splitlines())
    return FrozenOrderedSet(
        node.start_point.row + 1
        for node in opening_markers(tree.root_node)
        if (found := MARKER.fullmatch(lines[node.start_point.row].strip()))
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
    config = Path("exceptions.toml")
    loaded = load(
        config.read_text(encoding="utf-8") if config.is_file() else None
    )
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
        *validate("rust", exceptions, files, FrozenOrderedSet()),
        *(
            Issue(
                entry.path,
                "a Rust comment exception must name one checked Rust file",
            )
            for entry in markers.entries
            if entry.path not in parsed
        ),
        *comment_issues("rust", parsed, exceptions),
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
