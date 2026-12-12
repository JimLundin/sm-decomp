from dataclasses import dataclass
from itertools import islice
from pathlib import PurePosixPath
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from std.collections import OrderedCollection

from sm_tools.cleanroom.core.export import CLEAN, PLAN, VECTOR_FILE
from sm_tools.cleanroom.core.lanes import REFUSED, Refusal
from sm_tools.cleanroom.core.lexicon import lines
from sm_tools.cleanroom.core.rules import normal
from sm_tools.repository.core.cargo_manifest import Manifest, dependency
lazy from sm_tools.repository.core.cargo_deny import DenyRow

DENY = "deny.toml"
LOCK = "Cargo.lock"
OWNERS = "tools/cleanroom/adjusted_rule_owners"
READ_BY_CLEAN_CRATES = "MODEL decision 43: clean crates read the model's types"
WRAPPERS = "wrappers = ["
SHARED_ROWS = ("types", "vector_file")
LINKS = FrozenOrderedSet(("120000", "160000"))
PLAIN_MODES = FrozenOrderedSet(("100644", "100755"))
GIT_ENTRIES = FrozenOrderedSet((
    "objects",
    "refs",
    "HEAD",
    "index",
    "logs",
    "COMMIT_EDITMSG",
    "ORIG_HEAD",
    "config",
    "info",
    "hooks",
))
ERROR_LINES = 20
PARAMETER = "parameter"
SWITCH = "- switch:"
MARKED = FrozenOrderedDict({
    ".gitattributes": "is an attributes file",
    ".cargo": "is cargo configuration",
})


@dataclass(frozen=True, slots=True, order=True)
class Edge:
    dependent: str
    target: str

    def text(self) -> str:
        return (
            f'{DENY}: the "{self.target}" row\'s wrappers lack '
            f'"{self.dependent}", which depends on it'
        )


def hidden_part(parts: Sequence[str]) -> str | None:
    marked = next((why for part, why in MARKED.items() if part in parts), None)
    hidden = any(part.startswith(".") or not part for part in parts)
    return marked or ("is hidden" if hidden else None)


def kind_refusal(rest: str) -> str | None:
    _, _, last = rest.rpartition("/")
    if last == "build.rs":
        return "is a build script"
    match rest.split("/"):
        case ["Cargo.toml"]:
            return None
        case ["src" | "tests", *_, file] if PurePosixPath(file).suffix == ".rs":
            return None
        case _:
            return "is not the manifest or a Rust source under src/ or tests/"


def refused(path: str, crates: Sequence[str]) -> str | None:
    inside = path.removeprefix(f"{CLEAN}/")
    krate, separator, rest = inside.partition("/")
    if inside == path:
        return "is outside the clean crates"
    if not separator:
        return "is not in a clean crate"
    if krate not in crates:
        return "is in no existing clean crate: a round adds no crate"
    return hidden_part(rest.split("/")) or kind_refusal(rest)


def raw_mode(line: str) -> tuple[str, str]:
    meta, _, path = line.partition("\t")
    modes = meta.split()[1:2]
    return next(iter(modes), ""), path


def change_refusals(
    title: str, raw: Sequence[str], crates: Sequence[str]
) -> Iterator[str]:
    for line in raw:
        mode, path = raw_mode(line)
        why = refused(path, crates)
        if why is not None:
            yield f"refused {title}: {path} {why}"
        if mode in LINKS:
            yield f"refused {title}: {path} is a symlink or submodule"


@dataclass(frozen=True, slots=True)
class Commit:
    short: str
    subject: str
    raw: Sequence[str]
    role: str


def commit_refusals(
    commits: Sequence[Commit], crates: Sequence[str]
) -> FrozenList[str]:
    return FrozenList(
        line
        for commit in commits
        for line in (
            *change_refusals(
                f"{commit.short} {commit.subject.strip()}", commit.raw, crates
            ),
            *(
                ()
                if commit.role.strip() == "implementer"
                else (
                    f"refused {commit.short} {commit.subject.strip()}: no 'Role: implementer' trailer",
                )
            ),
        )
    )


def refusal(out: str, why: str) -> Refusal:
    return Refusal(f"{out}{why}{REFUSED}")


def heading_entry(line: str) -> str | None:
    words = line.removeprefix("### ").split()
    return next(iter(words), None)


def parameter_switch(line: str) -> bool:
    rest = line.removeprefix(SWITCH).lstrip().lstrip("*")
    return (
        line.startswith(SWITCH) and rest[: len(PARAMETER)].lower() == PARAMETER
    )


def entries_in(spec: str) -> Iterator[str]:
    entry = None
    for line in lines(spec):
        if line.startswith("### "):
            entry = heading_entry(line)
        elif entry is not None and parameter_switch(line):
            yield entry
            entry = None


def parameter_entries(spec: str) -> FrozenList[str]:
    return FrozenList(entries_in(spec))


def clean_target(krate: str, path: str) -> str | None:
    target = None if path.startswith("/") else normal(f"{CLEAN}/{krate}/{path}")
    if target is None:
        return None
    found = PurePosixPath(target)
    clean = str(found.parent) == CLEAN and found.name != krate
    return found.name if clean or target == VECTOR_FILE else None


def path_dependencies(manifest: Manifest) -> Iterator[str]:
    for dependencies, _ in manifest.scopes():
        for raw in dependencies.values():
            path = dependency(raw).table.path
            if path is not None:
                yield path


def edges(manifests: Mapping[str, Manifest]) -> FrozenOrderedSet[Edge]:
    found = (
        Edge(krate, target)
        for krate, manifest in manifests.items()
        for path in path_dependencies(manifest)
        if (target := clean_target(krate, path)) is not None
    )
    return FrozenOrderedSet(sorted(FrozenOrderedSet(found)))


def missing_rows(
    rows: Sequence[DenyRow], wanted: FrozenOrderedSet[Edge]
) -> FrozenList[Edge] | Refusal:
    held = FrozenOrderedDict((row.name, row.wrappers) for row in rows)
    unknown = next((edge for edge in wanted if edge.target not in held), None)
    if unknown is not None:
        return Refusal(f"{DENY} has no row for {unknown.target}")
    return FrozenList(
        edge
        for edge in wanted
        if edge.dependent not in held.get(edge.target, ())
    )


@dataclass(frozen=True, slots=True)
class Row:
    head: str
    names: FrozenList[str]
    tail: str


def row(line: str) -> Row | None:
    head, separator, rest = line.partition(WRAPPERS)
    listed, closing, tail = rest.partition("]")
    if not separator or not closing:
        return None
    names = (name.strip().strip('"') for name in listed.split(","))
    return Row(f"{head}{WRAPPERS}", FrozenList(filter(None, names)), f"]{tail}")


def read_by_clean_crates(tail: str) -> str:
    if READ_BY_CLEAN_CRATES in tail:
        return tail
    before, separator, reason = tail.partition('reason = "')
    if separator:
        return f'{before}reason = "{READ_BY_CLEAN_CRATES}; {reason}'
    return tail.replace(" }", f', reason = "{READ_BY_CLEAN_CRATES}" }}', 1)


def starts_row(line: str, krate: str) -> bool:
    return line.lstrip().startswith(f'{{ crate = "{krate}", {WRAPPERS}')


def extended(line: str, missing: OrderedCollection[Edge]) -> str | Refusal:
    added = FrozenList(
        edge.dependent for edge in missing if starts_row(line, edge.target)
    )
    if not added:
        return line
    found = row(line)
    if found is None:
        return Refusal(f"{DENY}: unreadable row: {line}")
    quoted = ", ".join(f'"{name}"' for name in (*found.names, *added))
    shared = any(
        line.lstrip().startswith(f'{{ crate = "{krate}",')
        for krate in SHARED_ROWS
    )
    tail = found.tail if shared else read_by_clean_crates(found.tail)
    return f"{found.head}{quoted}{tail}"


def add_wrappers(text: str, missing: OrderedCollection[Edge]) -> str | Refusal:
    rows = FrozenList(extended(line, missing) for line in lines(text))
    bad = next((found for found in rows if isinstance(found, Refusal)), None)
    if bad is not None:
        return bad
    return "\n".join(str(found) for found in rows) + "\n"


def unextended(left: OrderedCollection[Edge]) -> Refusal | None:
    first = next(iter(left), None)
    return (
        Refusal(
            f"{first.text()}, and its row is not one line the import can extend"
        )
        if first is not None
        else None
    )


@dataclass(frozen=True, slots=True)
class TreeEntry:
    path: str
    object: str


def plain_path(path: str) -> bool:
    parts = PurePosixPath(path).parts
    return bool(parts) and not path.startswith("/") and ".." not in parts


def tree_entry(entry: str, revision: str) -> TreeEntry | Refusal:
    meta, _, path = entry.partition("\t")
    match meta.split(" "):
        case [mode, _, identity]:
            pass
        case _:
            return Refusal(f"can't read the tree entry {entry}")
    if mode not in PLAIN_MODES or not plain_path(path):
        return Refusal(f"{path} in {revision} is not a plain file")
    return TreeEntry(path, identity)


def tree_entries(
    listing: str, revision: str
) -> FrozenList[TreeEntry] | Refusal:
    found = FrozenList(
        tree_entry(entry, revision) for entry in listing.split("\0") if entry
    )
    bad = next((entry for entry in found if isinstance(entry, Refusal)), None)
    if bad is not None:
        return bad
    return FrozenList(entry for entry in found if isinstance(entry, TreeEntry))


def errors(stderr: str) -> str:
    shown = (
        line
        for line in lines(stderr)
        if line.startswith(("error", "warning")) or "-->" in line
    )
    return "".join(f"{line}\n" for line in islice(shown, ERROR_LINES))


def owner_line(domain: str, spec: str, *, owned: bool) -> str:
    found = parameter_entries(spec)
    if not found or owned:
        return ""
    return (
        f"import: add {OWNERS}/{domain}.toml, an owner for each rule of the "
        f"Parameter entries {', '.join(found)}\n"
    )


def followed_lines(missing: Sequence[Edge]) -> str:
    rows = "".join(
        f'import: {DENY}\'s "{edge.target}" row now lists "{edge.dependent}"; add `{edge.target}` to the "{edge.dependent}" row of crates/README.md\'s crate table\n'
        for edge in missing
    )
    return f"{rows}import: {DENY} and {LOCK} committed as the manifests need\n"


def followed_message(domain: str) -> str:
    return (
        f"Clean room: {DENY} and {LOCK} follow the manifests of {domain}'s "
        "round [exact]"
    )


@dataclass(frozen=True, slots=True)
class GitSnapshot:
    src: str
    config_matches: bool
    empty_folders: Mapping[str, bool]
    names: Sequence[str]
    odd: Sequence[str]
    pointers: Sequence[str]
    nested: Sequence[str]


def first_breach(
    src: str, *, is_dir: bool, recorded: str, actual: str
) -> FrozenList[str]:
    if not is_dir:
        return FrozenList((f"{src} is not a directory",))
    if recorded != actual:
        return FrozenList((f"{src} is not the folder `cleanroom export` made",))
    return FrozenList()


def breaches(found: GitSnapshot) -> FrozenList[str]:
    config = (
        ()
        if found.config_matches
        else (f"{found.src}/config is not the exported configuration",)
    )
    folders = (
        f"{found.src}/{folder} is not the empty exported folder"
        for folder, empty in found.empty_folders.items()
        if not empty
    )
    strange = (
        f"{found.src}/{name} is not git's"
        for name in found.names
        if name not in GIT_ENTRIES
    )
    return FrozenList(
        sorted((
            *config,
            *folders,
            *strange,
            *(f"{path} is not a file or folder" for path in found.odd),
            *(f"{path} points git elsewhere" for path in found.pointers),
            *(
                f"{path} is a .git other than the export's"
                for path in found.nested
            ),
        ))
    )


CAPABILITY = FrozenList((
    "-A",
    "warnings",
    "-A",
    "clippy::all",
    "-A",
    "clippy::pedantic",
    "-A",
    "clippy::nursery",
    "-A",
    "clippy::restriction",
))
MEGABYTE = 1 << 20


def checkout_refusal(branch: str, dirty: str) -> Refusal | None:
    if branch.strip() and not dirty.strip():
        return None
    return Refusal("check out the lane branch, with nothing uncommitted, first")


def mirror_cap(text: str) -> int | Refusal:
    if text.isdigit():
        return int(text)
    return Refusal(
        f"CLEANROOM_MIRROR_MAX_MB={text}: not a whole number of megabytes"
    )


def cap_refusal(objects: str, size: int, max_mb: int) -> Refusal | None:
    if size <= max_mb * MEGABYTE:
        return None
    return Refusal(
        f"{objects} holds {size} bytes, over CLEANROOM_MIRROR_MAX_MB={max_mb}"
    )


def history_refusal(roots: Sequence[str], exported: str) -> Refusal | None:
    if FrozenList(roots) == FrozenList((exported,)):
        return None
    return Refusal(
        f"the export's history doesn't start at its export commit {exported}"
    )


def area_refusal(name: str, area: str, crates: Sequence[str]) -> Refusal | None:
    if area != "types" and area in crates:
        return None
    return Refusal(
        f"{PLAN} houses {name} in {area}, which is not an area crate on this branch"
    )


def commits_refusal(merges: str, listed: Sequence[str]) -> Refusal | None:
    if merges.strip():
        return Refusal("the export holds a merge commit")
    if not listed:
        return Refusal("no commits after the export's")
    return None


def lint_failure(
    out: str, findings: Sequence[str], outside: Sequence[str]
) -> Refusal:
    listed = "".join(f"{finding}\n" for finding in findings)
    beyond = (
        f"applied changes outside the clean crates: {' '.join(outside)}\n"
        if outside
        else ""
    )
    return Refusal(
        f"{out}{listed}{beyond}the applied branch fails the checks{REFUSED}"
    )
