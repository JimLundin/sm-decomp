from dataclasses import dataclass
from html import escape
from pathlib import PurePosixPath
lazy from collections.abc import Iterator, Sequence

from ordered import FrozenList


@dataclass(frozen=True, slots=True)
class FileLines:
    path: str
    language: str
    lines: int
    code: int
    comments: int
    blanks: int


@dataclass(frozen=True, slots=True)
class Group:
    name: str
    files: Sequence[FileLines]

    @property
    def lines(self) -> int:
        return sum(f.lines for f in self.files)


def groups(entries: Sequence[tuple[str, FileLines]]) -> FrozenList[Group]:
    members: dict[str, list[FileLines]] = {}
    for name, file in entries:
        members.setdefault(name, []).append(file)
    made = (Group(name, tuple(files)) for name, files in members.items())
    return FrozenList(
        sorted(made, key=lambda group: (-group.lines, group.name))
    )


def share(lines: int, total: int) -> float:
    return lines / total if total else 0.0


def cells(columns: Sequence[int], values: Sequence[str], y: int) -> str:
    return "".join(
        f'<text x="{x}" y="{y}">{escape(value)}</text>'
        for x, value in zip(columns, values, strict=True)
    )


def dashboard(files: Sequence[FileLines], revision: str) -> str:
    rows = groups(tuple((f.language, f) for f in files))
    total = Group("Total", files)
    height = 106 + 30 * len(rows)
    headings = ("Files", "Lines", "Code", "Comments", "Blanks", "Share")
    columns = (236, 341, 443, 554, 647, 742)
    body: list[str] = []
    for index, row in enumerate((*rows, total)):
        y = 80 + 30 * index
        fraction = share(row.lines, total.lines)
        numbers = (
            len(row.files),
            row.lines,
            sum(f.code for f in row.files),
            sum(f.comments for f in row.files),
            sum(f.blanks for f in row.files),
        )
        values = (*(f"{n:,}" for n in numbers), f"{fraction:.1%}")
        weight = "bold" if index == len(rows) else "normal"
        body.append(f"""<g font-weight="{weight}">
<text x="20" y="{y}">{escape(row.name)}</text>
<g text-anchor="end">{cells(columns, values, y)}</g>
<rect x="758" y="{y - 10}" width="{fraction * 122:.2f}" height="9" rx="2" fill="#21877b"/>
</g>""")
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="900" height="{height}" viewBox="0 0 900 {height}" role="img">
<title>Lines by language</title>
<rect width="900" height="{height}" rx="8" fill="#f6f8fa"/>
<g font-family="system-ui, sans-serif" font-size="15" fill="#1f2937">
<text x="20" y="24" font-size="13">Commit {escape(revision[:12])}</text>
<g font-weight="bold"><text x="20" y="52">Language / format</text><g text-anchor="end">{cells(columns, headings, 52)}</g></g>
{"".join(body)}
</g></svg>
"""


def quantity(count: int, noun: str) -> str:
    return f"{count:,} {noun}{'' if count == 1 else 's'}"


def branches(
    files: Sequence[FileLines], depth: int, total: int
) -> Iterator[str]:
    children = tuple((PurePosixPath(f.path).parts[depth], f) for f in files)
    for group in groups(children):
        label = f"<code>{escape(group.name)}</code> · {quantity(group.lines, 'line')}"
        if len(PurePosixPath(group.files[0].path).parts) == depth + 1:
            yield f"<li>{label}</li>"
        else:
            yield (
                f"<li><details><summary>{label} · {share(group.lines, total):.1%}"
                f" · {quantity(len(group.files), 'file')}</summary><ul>"
            )
            yield from branches(group.files, depth + 1, total)
            yield "</ul></details></li>"


def code_map(files: Sequence[FileLines], revision: str) -> str:
    total = sum(f.lines for f in files)
    return "\n".join((
        "# Code map",
        "",
        f"Commit `{revision}` contains {total:,} counted lines in {len(files):,} files.",
        "Expand a directory to see its children, largest first. Each share is of the repository total.",
        "",
        "[Per-file counts (CSV)](files.csv)",
        "",
        "<ul>",
        *branches(files, 0, total),
        "</ul>\n",
    ))
