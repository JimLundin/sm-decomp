import tarfile
from argparse import ArgumentParser
from dataclasses import asdict
from json import dumps
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Final, final

from markdown_it import MarkdownIt
from markdown_it.renderer import RendererHTML
from markdown_it.tree import SyntaxTreeNode
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Err
lazy from std.collections import OrderedSequence, ReadableSequence

from sm_tools.ci.core.codebase import (
    admitted_markdown,
    embedded_tree,
    frontier_markdown,
    held_alone,
    percent,
    receipts_markdown,
    stretch_table,
    timeline_markdown,
)
from sm_tools.ci.core.trend import trend_markdown
from sm_tools.ci.shell.report_charts import ReportRenderer
from sm_tools.ci.shell.trend import main_history
from sm_tools.repository.core.progress import by_tag, owned
from sm_tools.repository.shell.inventory import inventory, pinned_scc
from sm_tools.repository.shell.progress import (
    read_admitted,
    read_movie,
    read_progress,
)
from sm_tools.shell.decoding import command_text
from sm_tools.shell.process import output
from sm_tools.shell.repository_data import read_receipt
lazy from sm_tools.ci.core.trend import Point
lazy from sm_tools.repository.core.data import RunnerReceipt


@final
class Arguments:
    destination: Path = Path()
    receipts: Path | None = None


def read_receipts(folder: Path | None) -> OrderedSequence[RunnerReceipt]:
    if folder is None:
        return FrozenList()
    return FrozenList(
        read_receipt(path) for path in sorted(folder.glob("*.toml"))
    )


@final
@record
class Dashboard:
    markdown: str
    replay: str
    trend: str
    receipts: str


def sections(
    source: Path, receipts: Path | None, *, trend: ReadableSequence[Point]
) -> Dashboard:
    progress = read_progress(source)
    admitted = read_admitted(source)
    movie = read_movie(source, progress.movie)
    held, alone = held_alone(progress, admitted=admitted)
    frames = movie.get("frames")
    replay = dumps(
        FrozenOrderedDict.of({
            "progress": asdict(progress),
            "movieFrames": frames,
            "category": movie.get("category"),
            "moviePercent": percent(progress.consecutive_frames, total=frames),
            "milestoneHeld": held,
            "milestoneAlone": alone,
            "inputs": FrozenList(map(asdict, admitted)),
        }),
        separators=(",", ":"),
        default=dict,
    ).replace("<", "\\u003c")
    history = trend_markdown(trend)
    runs = receipts_markdown(read_receipts(receipts))
    markdown = "\n".join((
        frontier_markdown(
            progress,
            admitted=admitted,
            movie_frames=frames,
            category=movie.get("category"),
        ),
        history,
        timeline_markdown(progress, admitted=admitted),
        stretch_table(progress, admitted=admitted),
        admitted_markdown(owned(admitted), tags=by_tag(admitted)),
        runs,
    ))
    return Dashboard(
        markdown=markdown, replay=replay, trend=history, receipts=runs
    )


def archived(
    root: Path, place: Path, *, revision: str
) -> tuple[Path, FrozenList[str]]:
    source = place / "source"
    source.mkdir()
    archive = place / "source.tar"
    archived = output("git", "archive", "-o", str(archive), revision, cwd=root)
    _ = command_text(archived, "git", root=root)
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


DOCUMENT_HEADING: Final = "# Replay progress and runner receipts\n\n"


def label_columns(table: SyntaxTreeNode) -> None:
    header, *rows = (node for node in table.walk() if node.type == "tr")
    captions = FrozenOrderedDict(
        enumerate(
            node.content for node in header.walk() if node.type == "inline"
        )
    )
    for row in rows:
        for column, cell in enumerate(row.children):
            if cell.nester_tokens is None:
                continue
            cell.nester_tokens.opening.attrSet(
                "data-label", captions.get(column, "")
            )


def rendered(markdown: str) -> str:
    renderer = MarkdownIt(
        "commonmark",
        FrozenOrderedDict.of({"html": False}),
        renderer_cls=ReportRenderer,
    ).enable("table")
    html = renderer.renderer
    if not isinstance(html, RendererHTML):
        message = "Markdown renderer is not configured for HTML"
        raise TypeError(message)
    environment = dict[str, object]()
    tokens = renderer.parse(markdown, environment)
    for table in SyntaxTreeNode(tokens).children:
        if table.type == "table":
            label_columns(table)
    return html.render(tokens, renderer.options, environment)


def written(destination: Path, report: Dashboard, *, tree: str) -> None:
    template = (
        Path(__file__).with_name("report.html").read_text(encoding="utf-8")
    )
    page = (
        template
        .replace("<!-- trend -->", rendered(report.trend))
        .replace("<!-- receipts -->", rendered(report.receipts))
        .replace("<!-- replay data -->", report.replay)
        .replace("<!-- repository data -->", tree)
    )
    destination.mkdir(parents=True, exist_ok=True)
    _ = (destination / "report.md").write_text(
        DOCUMENT_HEADING + report.markdown, encoding="utf-8", newline="\n"
    )
    _ = (destination / "index.html").write_text(
        page, encoding="utf-8", newline="\n"
    )


def main(argv: ReadableSequence[str] | None = None) -> int:
    parser = ArgumentParser(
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
    cwd = Path.cwd()
    toplevel = output("git", "rev-parse", "--show-toplevel", cwd=cwd)
    root = Path(command_text(toplevel, "git", root=cwd).strip())
    head = output("git", "rev-parse", "HEAD", cwd=root)
    revision = command_text(head, "git", root=root).strip()
    scc = pinned_scc(root)
    with TemporaryDirectory() as place:
        source, paths = archived(root, Path(place), revision=revision)
        repository = inventory(source, scc=scc, paths=paths, revision=revision)
        report = sections(
            source, arguments.receipts, trend=main_history(root, revision)
        )
    tree = embedded_tree(repository)
    if isinstance(tree, Err):
        raise SystemExit(tree.error)
    written(destination, report, tree=tree.value)
    return 0
