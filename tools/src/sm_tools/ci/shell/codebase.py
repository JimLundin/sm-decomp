import argparse
import csv
import io
import tarfile
import tempfile
from pathlib import Path
lazy from collections.abc import Sequence

from ordered import FrozenList, FrozenOrderedSet

from sm_tools.ci.core.codebase import FileLines, code_map, dashboard
from sm_tools.ci.shell.volume import output, pinned_scc, scc_files


def dataset(files: Sequence[FileLines], revision: str) -> str:
    buffer = io.StringIO()
    writer = csv.writer(buffer, lineterminator="\n")
    writer.writerows((
        ("revision", "path", "language", "lines", "code", "comments", "blanks"),
    ))
    writer.writerows(
        (revision, f.path, f.language, f.lines, f.code, f.comments, f.blanks)
        for f in sorted(files, key=lambda f: f.path)
    )
    return buffer.getvalue()


def other_text(path: Path, source: Path) -> FileLines | None:
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        return None
    if "\0" in text:
        return None
    lines = text.splitlines()
    blanks = sum(not line.strip() for line in lines)
    return FileLines(
        path.relative_to(source).as_posix(),
        "Other text",
        len(lines),
        len(lines) - blanks,
        0,
        blanks,
    )


def inventory(source: Path, scc: str) -> FrozenList[FileLines]:
    counted = scc_files(
        scc,
        source,
        (
            "--no-config",
            "--count-unsupported",
            "--count-ignore",
            "--no-gitignore",
            ".",
        ),
    )
    known = FrozenOrderedSet(source / f.path for f in counted)
    others = (
        row
        for path in source.rglob("*")
        if path not in known
        and not path.is_symlink()
        and path.is_file()
        and (row := other_text(path, source)) is not None
    )
    return FrozenList((*counted, *others))


class Arguments(argparse.Namespace):
    destination: Path = Path()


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
        source = Path(place) / "source"
        source.mkdir()
        archive = Path(place) / "source.tar"
        _ = output(("git", "archive", "-o", str(archive), revision), root)
        with tarfile.open(archive) as tree:
            members = (
                entry for entry in tree if entry.isfile() or entry.isdir()
            )
            tree.extractall(source, members=members, filter="data")
        files = inventory(source, scc)
    destination.mkdir(parents=True, exist_ok=True)
    for name, content in (
        ("files.csv", dataset(files, revision)),
        ("languages.svg", dashboard(files, revision)),
        ("README.md", code_map(files, revision)),
    ):
        _ = (destination / name).write_text(
            content, encoding="utf-8", newline="\n"
        )
    return 0
