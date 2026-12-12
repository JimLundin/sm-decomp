import re
from enum import Enum, auto
from pathlib import PurePosixPath
from re import fullmatch
from typing import Final, final
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedCollection

from sm_tools.cleanroom.core.lanes import Refusal
from sm_tools.cleanroom.core.tokens import Toks, toks
from sm_tools.cleanroom.core.toml_text import Table, toml_text
from sm_tools.repository.core.rust import Kind
lazy from sm_tools.repository.core.cargo_manifest import (
    ExportedDependency,
    ExportedWorkspace,
    Level,
    PrioritisedLint,
)

CLEAN: Final = "crates/clean"
VECTOR_FILE: Final = "crates/vector_file"
MECHANISMS: Final = "docs/cleanroom/MECHANISMS.md"
PLAN: Final = "docs/architecture/domains.toml"
ALLOWED_DEPS: Final = "tools/cleanroom/allowed_deps.txt"
SPECS: Final = "docs/behaviours/"
VECTORS: Final = "scenarios/vectors/"
IGNORED: Final = "/target\n/vendor\n"
OFFLINE: Final = "[net]\noffline = true\n"
VENDORED: Final = '\n[source.crates-io]\nreplace-with = "vendored"\n\n[source.vendored]\ndirectory = "vendor/crates-io"\n'
REGISTRY: Final = 'source = "registry+'
SHARED_ENTRIES: Final = (
    CLEAN,
    VECTOR_FILE,
    "scenarios/vectors",
    "rust-toolchain.toml",
    "clippy.toml",
)
IMPLEMENTER_ENTRIES: Final = (
    "docs/behaviours",
    "docs/cleanroom/DESIGN.md",
    MECHANISMS,
    ".agents/skills/implementer/SKILL.md",
)
REVIEWER_ENTRIES: Final = (".agents/skills/blind-reviewer/SKILL.md",)
CRATE_NAME: Final = re.compile(r"[a-z0-9_]+")
NAMED_CRATE: Final = re.compile(r"crates/clean/(?=([^/]*)/)")
INCLUDES: Final = FrozenOrderedSet(("include", "include_str", "include_bytes"))


class Role(Enum):
    IMPLEMENTER = auto()
    REVIEWER = auto()


@final
@record
class Export:
    domain: str
    commit: str
    role: Role


def export_args(
    args: Sequence[str], *, commit: str = "HEAD", role: Role = Role.IMPLEMENTER
) -> tuple[Export, str] | None:
    match args:
        case ["--commit", value, *rest]:
            return export_args(rest, commit=value, role=role)
        case ["--review", *rest]:
            return export_args(rest, commit=commit, role=Role.REVIEWER)
        case [domain, brief]:
            return Export(domain=domain, commit=commit, role=role), brief
        case _:
            return None


def lane_name(domain: str, *, role: Role) -> str:
    return f"{domain}-review" if role is Role.REVIEWER else domain


def entries(role: Role) -> FrozenList[str]:
    own = IMPLEMENTER_ENTRIES if role is Role.IMPLEMENTER else REVIEWER_ENTRIES
    return FrozenList((*SHARED_ENTRIES, *own))


def stem(path: str, *, prefix: str, suffix: str) -> str | None:
    if not path.startswith(prefix) or not path.endswith(suffix):
        return None
    return path.removeprefix(prefix).removesuffix(suffix)


def carried(path: str) -> bool:
    spec = stem(path, prefix=SPECS, suffix=".md")
    vector = stem(path, prefix=VECTORS, suffix=".toml")
    if path.startswith(SPECS):
        return spec is not None and fullmatch(r"[^./]+", spec) is not None
    if path.startswith(VECTORS):
        return vector is not None and fullmatch(r"[^/]+", vector) is not None
    return True


def carried_files(listing: str) -> FrozenList[str]:
    return FrozenList(
        path for path in listing.split("\0") if path and carried(path)
    )


def missing_root(
    roots: Sequence[str], *, files: Sequence[str], commit: str
) -> Refusal | None:
    missing = (
        root
        for root in roots
        if not any(
            file == root or file.startswith(f"{root}/") for file in files
        )
    )
    root = next(missing, None)
    return (
        Refusal(text=f"{root} is not in {commit}") if root is not None else None
    )


def area_crate(crates: Mapping[str, str], *, domain: str) -> str | Refusal:
    found = crates.get(domain)
    return (
        found
        if found is not None
        else Refusal(
            text=f"{domain} has no [[model]] entry in {PLAN}: a new domain is a [[model]] entry naming the existing area crate that holds it, added before the export"
        )
    )


def housed_area(crates: Mapping[str, str], *, domain: str) -> str | Refusal:
    krate = area_crate(crates, domain=domain)
    if krate == "types":
        return Refusal(
            text=f"{PLAN}: {domain} is housed in types, which holds nothing domain-specific"
        )
    return krate


def absent_area(
    krate: str, *, domain: str, commit: str, listed: str
) -> Refusal | None:
    if listed.strip():
        return None
    return Refusal(
        text=f"{domain}'s area crate {CLEAN}/{krate} is not in {commit}: a round adds no crate, and a new crate needs a design Jim approves"
    )


def reviewed_crates(brief: str) -> FrozenOrderedSet[str]:
    names = (found.group(1) for found in NAMED_CRATE.finditer(brief))
    return FrozenOrderedSet(
        sorted(
            FrozenOrderedSet(
                name for name in names if CRATE_NAME.fullmatch(name)
            )
        )
    )


def review_refusal(
    role: Role, *, reviewed: OrderedCollection[str]
) -> Refusal | None:
    if role is Role.REVIEWER and not reviewed:
        return Refusal(
            text=f"a review brief lists the files the round changed, and this one names none under {CLEAN}"
        )
    return None


def dependency_table(found: str | ExportedDependency) -> str | Table:
    if isinstance(found, str):
        return found
    fields = (
        ("default-features", found.default_features),
        ("features", found.features),
        ("package", found.package),
        ("version", found.version),
    )
    return FrozenOrderedDict(
        (name, value) for name, value in fields if value is not None
    )


def lint_table(found: Level | PrioritisedLint) -> str | Table:
    if isinstance(found, str):
        return found
    priority = (
        (("priority", found.priority),) if found.priority is not None else ()
    )
    return FrozenOrderedDict((("level", found.level), *priority))


def approved_names(approved: str) -> Iterator[str]:
    for line in approved.splitlines():
        kept, _, _ = line.partition("#")
        yield from kept.split()[:1]


def exported_dependencies(
    workspace: ExportedWorkspace, *, approved: str
) -> Table | Refusal:
    names = FrozenList(approved_names(approved))
    unknown = next(
        (name for name in names if name not in workspace.dependencies), None
    )
    if unknown is not None:
        return Refusal(
            text=f"{unknown} is approved but not a workspace dependency"
        )
    return FrozenOrderedDict(
        (name, dependency_table(found))
        for name in sorted(FrozenOrderedSet(names))
        if (found := workspace.dependencies.get(name)) is not None
    )


def exported_manifest(
    workspace: ExportedWorkspace, *, approved: str, members: Sequence[str]
) -> str | Refusal:
    dependencies = exported_dependencies(workspace, approved=approved)
    if isinstance(dependencies, Refusal):
        return dependencies
    lints = FrozenOrderedDict(
        (
            group,
            FrozenOrderedDict(
                (name, lint_table(level))
                for name, level in sorted(table.items())
            ),
        )
        for group, table in sorted(workspace.lints.items())
    )
    package = workspace.package
    return toml_text(
        FrozenOrderedDict({
            "workspace": FrozenOrderedDict({
                "dependencies": dependencies,
                "lints": lints,
                "members": FrozenList(
                    f"{CLEAN}/{member}" for member in members
                ),
                "package": FrozenOrderedDict({
                    "edition": package.edition,
                    "license": package.license,
                    "publish": package.publish,
                    "version": package.version,
                }),
                "resolver": workspace.resolver,
            })
        })
    )


def vendored(lock: str) -> bool:
    return REGISTRY in lock


def vendor_config(lock: str) -> str:
    return OFFLINE + (VENDORED if vendored(lock) else "")


def reads_docs_at(found: Toks, *, index: int) -> bool:
    literal = found.get(index + 3)
    return (
        found.text(index) in INCLUDES
        and found.punct(index + 1, text="!")
        and found.is_kind(index + 2, kind=Kind.OPEN)
        and found.is_kind(index + 3, kind=Kind.LIT)
        and literal is not None
        and "docs/" in literal.text
    )


def reads_docs(text: str) -> bool:
    found = toks(text)
    return any(reads_docs_at(found, index=index) for index in found.indices())


def reads_vectors(text: str) -> bool:
    found = toks(text)
    return any(
        found.word(index)
        and found.text(index) == "vector_file"
        and found.punct(index + 1, text="::")
        and found.text(index + 2) == "read"
        for index in found.indices()
    )


def declares_module(found: Toks, *, index: int) -> bool:
    return (
        found.word(index)
        and found.text(index) == "mod"
        and found.word(index + 1)
        and found.punct(index + 2, text=";")
    )


def file_modules(text: str) -> FrozenList[str]:
    found = toks(text)
    return FrozenList(
        found.text(index + 1)
        for index in found.indices()
        if declares_module(found, index=index)
    )


@final
@record
class Source:
    path: str
    text: str


def target_folders(path: PurePosixPath, *, text: str) -> FrozenList[str] | None:
    match path.parts:
        case (_,):
            return FrozenList((*file_modules(text), path.stem))
        case (folder, "main.rs"):
            return FrozenList((folder,))
        case _:
            return None


def reaches(root: PurePosixPath, *, folders: Sequence[str], path: str) -> bool:
    found = PurePosixPath(path)
    return found == root or any(
        found.is_relative_to(PurePosixPath(folder))
        or found == PurePosixPath(f"{folder}.rs")
        for folder in folders
    )


def runs_vectors(tests: Sequence[Source], *, source: Source) -> bool:
    root = PurePosixPath(source.path)
    folders = target_folders(root, text=source.text)
    return folders is not None and any(
        reaches(root, folders=folders, path=other.path)
        and reads_vectors(other.text)
        for other in tests
    )


def vector_targets(
    tests: Sequence[Source], *, left_out: Sequence[str]
) -> tuple[bool, bool]:
    running = FrozenList(
        source.path for source in tests if runs_vectors(tests, source=source)
    )
    return bool(running), any(path not in left_out for path in running)


@final
@record
class ReviewCrate:
    shown: str
    under_review: bool
    manifest: str
    src: Sequence[Source]
    tests: Sequence[Source]


def kept_in(krate: ReviewCrate, *, folder: str, source: Source) -> bool:
    name = PurePosixPath(source.path).name
    return folder == "src" or f"tests/{name}" in krate.manifest


def left_out(krate: ReviewCrate) -> FrozenList[str] | Refusal:
    readers = FrozenList(
        (folder, source)
        for folder, sources in (("src", krate.src), ("tests", krate.tests))
        for source in sources
        if reads_docs(source.text)
    )
    kept = next(
        (
            f"{krate.shown}/{folder}/{source.path}"
            for folder, source in readers
            if kept_in(krate, folder=folder, source=source)
        ),
        None,
    )
    if kept is not None:
        return Refusal(
            text=f"{kept} reads docs/ and can't be left out of a code-only copy"
        )
    dropped = FrozenList(source.path for _, source in readers)
    runs, kept_runs = vector_targets(krate.tests, left_out=dropped)
    if krate.under_review and runs and not kept_runs:
        return Refusal(
            text=f"{krate.shown}: every test target that runs vectors reads docs/, so leaving them out would hide the vector test from the blind review: move the spec check into tests/spec.rs"
        )
    return FrozenList(f"tests/{path}" for path in dropped)


def cleanroom_md(domain: str, *, area: str) -> str:
    return f"""# Clean room: {domain}

This repository is everything you may read: every clean crate, every behaviour spec and every
vector file. Build the {domain} model from `docs/behaviours/{domain}.md` and
`scenarios/vectors/{domain}.toml`; the rules are in `docs/cleanroom/DESIGN.md` and
`.agents/skills/implementer/SKILL.md`. Use nothing you remember about how the original game is
programmed (its code, memory layout, disassemblies or annotated listings); if you recognise
something from such a source, report it.

- Write the model as a module of its area crate, `crates/clean/{area}`, with the domain's own
  State and types in that module. Add no crate.
- Build with the mechanisms the models share, which `docs/cleanroom/MECHANISMS.md` lists with
  their modules in `crates/clean/types` and `crates/clean/render`. Where the spec states rows of
  one, your model passes those rows to it, and your report names what it couldn't say.
- Extend a neighbouring clean crate rather than copy it, and keep its vectors passing. A value
  two crates exchange is the type of the crate that receives it. `crates/clean/types` holds only
  what two area crates read, nothing domain-specific. DESIGN.md's "One engine, written once"
  gives these rules in full.
- The crates depend on each other, std and the registry crates their manifests name. A new
  dependency between clean crates goes in a manifest, and your report names it; the import
  brings `Cargo.lock` along, so leave it uncommitted. Ask in your report for a registry crate.
  Cargo works offline here.
- The spec is the catalogue: write no catalogue module. Write the domain's spec test target,
  which holds the spec to its vectors with `vector_file::spec::check`, as DESIGN.md's
  "Behaviours are named and switchable" shows.
- Check with `cleanroom test`. It runs the code rules of DESIGN.md on every clean crate, the
  clean-room scan on the files you changed, `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`, and
  passes only when all of them do. A name hit is a word the original's code uses: reword it in
  the player's terms. It also lists each dependency row the import will add for you.
- Commit only the manifests and the Rust files under `src/` and `tests/` of the crates under
  `crates/clean`, each message ending with the trailer `Role: implementer`. Anything else,
  a new crate among it, is refused on import.
- Report a gap you can't explain, with the vector, the field, the expected and actual values and
  the spec entry you suspect.
"""
