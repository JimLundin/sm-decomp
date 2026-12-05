import argparse
import tarfile
import tempfile
from pathlib import Path
from typing import cast
lazy from collections.abc import Sequence

from markdown_it import MarkdownIt
from ordered import FrozenList

from sm_tools.ci.core.codebase import admitted_markdown, embedded_tree
from sm_tools.repository.shell.inventory import inventory, output, pinned_scc
from sm_tools.repository.shell.progress import read_by_tag, read_owned


class Arguments(argparse.Namespace):
    destination: Path = Path()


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


def main(argv: Sequence[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Count the files at HEAD and render the codebase report."
    )
    _ = parser.add_argument("destination", type=Path)
    destination = parser.parse_args(argv, namespace=Arguments()).destination
    root = Path(
        output(("git", "rev-parse", "--show-toplevel"), Path.cwd()).strip()
    )
    revision = output(("git", "rev-parse", "HEAD"), root).strip()
    scc = pinned_scc(root)
    with tempfile.TemporaryDirectory() as place:
        source, paths = archived(root, Path(place), revision)
        repository = inventory(source, scc, paths, revision)
        markdown = output(
            (
                "cargo",
                "run",
                "--quiet",
                "--locked",
                "--manifest-path",
                str(root / "Cargo.toml"),
                "-p",
                "tools",
                "--bin",
                "tools",
                "--",
                "report",
            ),
            source,
        )
        admitted = admitted_markdown(read_owned(source), read_by_tag(source))
    renderer = MarkdownIt("commonmark", {"html": False}).enable("table")
    progress = cast("str", renderer.render(f"{markdown}\n{admitted}"))
    template = (
        Path(__file__).with_name("report.html").read_text(encoding="utf-8")
    )
    page = template.replace("<!-- replay progress -->", progress).replace(
        "<!-- repository data -->", embedded_tree(repository)
    )
    destination.mkdir(parents=True, exist_ok=True)
    _ = (destination / "index.html").write_text(
        page, encoding="utf-8", newline="\n"
    )
    return 0
