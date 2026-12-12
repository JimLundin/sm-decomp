import argparse
import tarfile
import tempfile
from pathlib import Path
from typing import cast
lazy from collections.abc import Sequence

from markdown_it import MarkdownIt
from std.collections import FrozenList

from sm_tools.ci.core.codebase import (
    admitted_markdown,
    embedded_tree,
    frontier_markdown,
    progress_markdown,
    receipts_markdown,
    stretch_table,
    timeline_markdown,
)
from sm_tools.ci.core.trend import trend_markdown
from sm_tools.ci.shell.trend import main_history
from sm_tools.repository.core.data import RunnerReceipt
from sm_tools.repository.shell.inventory import inventory, output, pinned_scc
from sm_tools.repository.shell.progress import (
    read_admitted,
    read_by_tag,
    read_owned,
    read_progress,
)
from sm_tools.shell.repository_data import read
lazy from sm_tools.ci.core.trend import Point


class Arguments(argparse.Namespace):
    destination: Path = Path()
    receipts: Path | None = None


def read_receipts(folder: Path | None) -> FrozenList[RunnerReceipt]:
    if folder is None:
        return FrozenList()
    return FrozenList(
        read(path, RunnerReceipt) for path in sorted(folder.glob("*.toml"))
    )


def sections(
    source: Path, receipts: Path | None, trend: Sequence[Point]
) -> str:
    progress = read_progress(source)
    admitted = read_admitted(source)
    return "\n".join((
        frontier_markdown(progress, admitted),
        trend_markdown(trend),
        progress_markdown(progress),
        timeline_markdown(progress, admitted),
        stretch_table(progress, admitted),
        admitted_markdown(read_owned(source), read_by_tag(source)),
        receipts_markdown(read_receipts(receipts)),
    ))


def archived(
    root: Path, place: Path, revision: str
) -> tuple[Path, FrozenList[str]]:
    source = place / "source"
    source.mkdir()
    archive = place / "source.tar"
    _ = output(("git", "archive", "-o", str(archive), revision), root)
    with tarfile.open(archive) as tree:
        entries = tree.getmembers()
        members = (
            entry for entry in entries if entry.isfile() or entry.isdir()
        )
        tree.extractall(source, members=members, filter="data")
    return source.resolve(), FrozenList(
        sorted(
            entry.name for entry in entries if entry.isfile() or entry.issym()
        )
    )


DOCUMENT_HEADING = "# Replay progress and runner receipts\n\n"


def written(destination: Path, markdown: str, tree: str) -> None:
    try:
        renderer = MarkdownIt("commonmark", {"html": False}).enable("table")
        progress = cast("str", renderer.render(markdown))
    except (KeyError, ValueError) as error:
        message = f"codebase-report: the progress Markdown: {error}"
        raise SystemExit(message) from error
    template = (
        Path(__file__).with_name("report.html").read_text(encoding="utf-8")
    )
    page = template.replace("<!-- replay progress -->", progress).replace(
        "<!-- repository data -->", tree
    )
    destination.mkdir(parents=True, exist_ok=True)
    _ = (destination / "report.md").write_text(
        DOCUMENT_HEADING + markdown, encoding="utf-8", newline="\n"
    )
    _ = (destination / "index.html").write_text(
        page, encoding="utf-8", newline="\n"
    )


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Count the files at HEAD and render the codebase report."
    )
    _ = parser.add_argument("destination", type=Path)
    _ = parser.add_argument(
        "--receipts",
        type=Path,
        help="the folder of runner receipts from main's CI artifact",
    )
    arguments = parser.parse_args(argv, namespace=Arguments())
    destination = arguments.destination
    root = Path(
        output(("git", "rev-parse", "--show-toplevel"), Path.cwd()).strip()
    )
    revision = output(("git", "rev-parse", "HEAD"), root).strip()
    scc = pinned_scc(root)
    with tempfile.TemporaryDirectory() as place:
        source, paths = archived(root, Path(place), revision)
        repository = inventory(source, scc, paths, revision)
        markdown = sections(
            source, arguments.receipts, main_history(root, revision)
        )
    written(destination, markdown, embedded_tree(repository))
    return 0
