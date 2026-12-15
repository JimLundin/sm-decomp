import os
import sys
from itertools import starmap
from pathlib import Path, PurePosixPath
from subprocess import CalledProcessError
from typing import Final, final

from checks.base.exceptions import parse_entry
from checks.runtime.schemas import decode_exceptions
from std.collections import FrozenList, FrozenOrderedDict
from std.decode import decoded_toml
from std.record import record
from std.result import Err, catching
from tree_sitter import Parser
lazy from checks.base.exceptions import ExceptionTable
lazy from std.collections import ReadableSequence

from sm_tools.ci.core import design
from sm_tools.repository.core.rust import RUST
from sm_tools.shell import changes
from sm_tools.shell.decoding import decoded
from sm_tools.shell.process import output
from sm_tools.shell.sources import rust_sources

SUMMARY: Final = "GITHUB_STEP_SUMMARY"


@final
@record
class Names:
    words: FrozenList[str]


@final
@record
class Ledger:
    thresholds: FrozenOrderedDict[str, int]
    names: Names


def ledger(root: Path) -> Ledger:
    text = (root / design.LEDGER).read_bytes()
    return decoded(
        decoded_toml(text, Ledger), design.LEDGER, refusal=SystemExit
    )


def excepted(origin: str, text: str | None) -> FrozenList[str]:
    if text is None:
        return FrozenList()
    tables = decoded(decode_exceptions(text), origin, refusal=SystemExit).tables

    def label(index: int, table: ExceptionTable | None) -> str:
        entry = parse_entry(index, entry=table)
        if isinstance(entry, Err):
            message = f"{origin}: {entry.error.message}"
            raise SystemExit(message)
        return f"{entry.value.rule} {entry.value.path}"

    return FrozenList(starmap(label, enumerate(tables)))


def working_tree(root: Path) -> design.Tree:
    return design.Tree(
        files=FrozenOrderedDict(
            (PurePosixPath(path), text)
            for path, text in rust_sources(root, design.SCANNED).items()
        ),
        excepted=FrozenOrderedDict(
            (
                PurePosixPath(path),
                excepted(
                    path,
                    (root / path).read_text(encoding="utf-8")
                    if (root / path).is_file()
                    else None,
                ),
            )
            for path in design.EXCEPTION_FILES
        ),
    )


def tree_at(root: Path, commit: str) -> design.Tree:
    return design.Tree(
        files=FrozenOrderedDict(
            (PurePosixPath(path), text)
            for path, text in changes.files_at(
                root, commit=commit, folders=design.SCANNED
            ).items()
        ),
        excepted=FrozenOrderedDict(
            (
                PurePosixPath(path),
                excepted(
                    f"{commit}:{path}",
                    blob.decode()
                    if (blob := changes.file_at(root, commit, path=path))
                    is not None
                    else None,
                ),
            )
            for path in design.EXCEPTION_FILES
        ),
    )


def measure(tree: design.Tree, names: Names) -> design.Measured:
    parser = Parser(RUST)
    for path, text in tree.files.items():
        if parser.parse(text.encode()).root_node.has_error:
            message = f"invalid Rust syntax in {path}"
            raise ValueError(message)
    return design.measured(tree, names.words)


def rendered(root: Path, base: str | None) -> str:
    held = ledger(root)
    head = measure(working_tree(root), held.names)
    if base is None:
        return design.absolute(head, held.thresholds)
    commit = changes.merge_base(root, base)
    before = measure(tree_at(root, commit), held.names)
    return design.report(
        design.changes(before, head),
        head,
        thresholds=held.thresholds,
        base=commit,
    )


@catching(CalledProcessError, OSError, ValueError)
def report(root: Path, base: str | None) -> str:
    return rendered(root, base)


def run(
    root: Path, arguments: ReadableSequence[str], *, summary: Path | None = None
) -> int:
    match arguments:
        case []:
            base = None
        case [revision] if not revision.startswith("-"):
            base = revision
        case _:
            _ = sys.stderr.write(design.USAGE)
            return 2
    text = report(root, base)
    if isinstance(text, Err):
        _ = sys.stderr.write(f"design: {text.error}\n")
        return 2
    _ = sys.stdout.write(text.value)
    if summary is not None:
        with summary.open("a", encoding="utf-8") as file:
            _ = file.write(text.value)
    return 0


def main() -> int:
    toplevel = output("git", "rev-parse", "--show-toplevel", check=True)
    root = Path(toplevel.stdout.decode().strip())
    summary = os.environ.get(SUMMARY)
    return run(root, sys.argv[1:], summary=Path(summary) if summary else None)
