import os
import sys
from pathlib import Path
from subprocess import CalledProcessError
from typing import Final, final

from checks.base.exceptions import parse_entry
from checks.runtime.schemas import decode_exceptions
from std.collections import FrozenList, FrozenOrderedDict
from std.decode import decoded_toml
from std.record import record
from std.result import Err

from sm_tools.ci.core import design as core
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
    text = (root / core.LEDGER).read_bytes()
    return decoded(decoded_toml(text, Ledger), core.LEDGER, refusal=SystemExit)


def excepted(origin: str, text: str | None) -> FrozenList[str]:
    if text is None:
        return FrozenList()
    tables = decoded(decode_exceptions(text), origin, refusal=SystemExit).tables

    def label(index: int) -> str:
        entry = parse_entry(index, entry=tables[index])
        if isinstance(entry, Err):
            message = f"{origin}: {entry.error.message}"
            raise SystemExit(message)
        return f"{entry.value.rule} {entry.value.path}"

    return FrozenList(label(index) for index in range(len(tables)))


def working_tree(root: Path) -> core.Tree:
    return core.Tree(
        files=rust_sources(root, core.SCANNED),
        excepted=FrozenOrderedDict(
            (
                path,
                excepted(
                    path,
                    (root / path).read_text(encoding="utf-8")
                    if (root / path).is_file()
                    else None,
                ),
            )
            for path in core.EXCEPTION_FILES
        ),
    )


def tree_at(root: Path, commit: str) -> core.Tree:
    return core.Tree(
        files=changes.files_at(root, commit=commit, folders=core.SCANNED),
        excepted=FrozenOrderedDict(
            (
                path,
                excepted(
                    f"{commit}:{path}",
                    blob.decode()
                    if (blob := changes.file_at(root, commit, path=path))
                    is not None
                    else None,
                ),
            )
            for path in core.EXCEPTION_FILES
        ),
    )


def printed(text: str) -> int:
    _ = sys.stdout.write(text)
    if summary := os.environ.get(SUMMARY):
        with Path(summary).open("a", encoding="utf-8") as file:
            _ = file.write(text)
    return 0


def check(root: Path, commit: str) -> int:
    held = ledger(root)
    head = core.measured(working_tree(root), held.names.words)
    base = core.measured(tree_at(root, commit), held.names.words)
    found = core.changes(base, head)
    return printed(
        core.report(found, head, thresholds=held.thresholds, base=commit)
    )


def absolute(root: Path) -> int:
    held = ledger(root)
    now = core.measured(working_tree(root), held.names.words)
    return printed(core.absolute(now, held.thresholds))


def run() -> int:
    toplevel = output("git", "rev-parse", "--show-toplevel", check=True)
    root = Path(toplevel.stdout.decode().strip())
    match sys.argv[1:]:
        case []:
            return absolute(root)
        case [base] if not base.startswith("-"):
            return check(root, changes.merge_base(root, base))
        case _:
            _ = sys.stderr.write(core.USAGE)
            return 2


def main() -> int:
    try:
        return run()
    except (CalledProcessError, OSError, ValueError) as error:
        _ = sys.stderr.write(f"design: {error}\n")
        return 2
