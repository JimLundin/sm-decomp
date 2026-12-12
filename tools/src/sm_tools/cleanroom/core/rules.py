from dataclasses import dataclass
from functools import partial
from pathlib import PurePosixPath
lazy from collections.abc import Container, Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Err, Ok, collected
lazy from std.result import Result

from sm_tools.cleanroom.core.layering import layering
from sm_tools.cleanroom.core.source_rules import LiteralInclude, OtherInclude
from sm_tools.cleanroom.core.source_rules import check as check_source
from sm_tools.cleanroom.core.tokens import Toks, toks
from sm_tools.repository.core.cargo_manifest import (
    Dependencies,
    Dependency,
    Manifest,
    WorkspaceTable,
    lint_level,
    with_features,
)
from sm_tools.repository.core.rust import in_tests

CLEAN = "crates/clean"
ALLOWED_DEPS = "tools/cleanroom/allowed_deps.txt"
DENIED_LEVELS = FrozenOrderedSet(("deny", "forbid"))


@dataclass(frozen=True, slots=True)
class Finding:
    path: str
    tag: str
    detail: str

    def text(self) -> str:
        return f"{self.path}: {self.tag}: {self.detail}"


@dataclass(frozen=True, slots=True)
class Approval:
    version: str
    kinds: FrozenOrderedSet[str]
    features: FrozenOrderedSet[str]


@dataclass(frozen=True, slots=True)
class Policy:
    denied: FrozenOrderedSet[str]
    approved: Mapping[str, Approval]
    model_crates: Mapping[str, str]

    def domains(self, krate: str) -> FrozenList[str]:
        housed = FrozenList(
            domain
            for domain, home in self.model_crates.items()
            if home == krate
        )
        own = FrozenList((krate.replace("_", "-"),))
        return FrozenList() if krate == "types" else housed or own


@dataclass(frozen=True, slots=True)
class Crate:
    name: str
    manifest: Manifest | None
    sources: Sequence[tuple[str, str]]


def normal(path: str) -> str | None:
    parts: FrozenList[str] = FrozenList()
    for part in PurePosixPath(path).parts:
        if part == "/" or (part == ".." and not parts):
            return None
        parts = parts[:-1] if part == ".." else FrozenList((*parts, part))
    return "/".join(parts)


@dataclass(frozen=True, slots=True)
class Unpinned:
    name: str

    def text(self) -> str:
        return f"{self.name} needs an exact workspace version"


@dataclass(frozen=True, slots=True)
class NotThreeColumns:
    line: str

    def text(self) -> str:
        return f"allowed_deps.txt: `{self.line}` is not three columns"


def approval_row(
    name: str, kinds: str, features: str, pinned: Dependencies
) -> Result[tuple[str, Approval], Unpinned]:
    found = pinned.get(name)
    version = found.table.version if found is not None else None
    if version is None or not version.startswith("="):
        return Err(Unpinned(name))
    return Ok((
        name,
        Approval(
            version,
            FrozenOrderedSet(kinds.split(",")),
            FrozenOrderedSet(f for f in features.split(",") if f != "-"),
        ),
    ))


def columns(line: str) -> list[str]:
    text, _, _ = line.partition("#")
    return text.split()


def approval_line(
    line: str, pinned: Dependencies
) -> Result[tuple[str, Approval], Unpinned | NotThreeColumns]:
    match columns(line):
        case [name, kinds, features]:
            return approval_row(name, kinds, features, pinned)
        case _:
            return Err(NotThreeColumns(line))


def denied_lints(workspace: WorkspaceTable) -> FrozenOrderedSet[str]:
    tables = (("", workspace.lints.rust), ("clippy::", workspace.lints.clippy))
    return FrozenOrderedSet((
        "warnings",
        *(
            f"{prefix}{name}"
            for prefix, lints in tables
            for name, value in lints.items()
            if lint_level(value) in DENIED_LEVELS
        ),
    ))


def policy(
    workspace: WorkspaceTable, allowed: str, model_crates: Mapping[str, str]
) -> Result[Policy, Unpinned | NotThreeColumns]:
    rows = collected(
        approval_line(line, workspace.dependencies)
        for line in allowed.splitlines()
        if columns(line)
    )
    return rows >> partial(
        approved_policy, workspace=workspace, model_crates=model_crates
    )


def approved_policy(
    rows: FrozenList[tuple[str, Approval]],
    *,
    workspace: WorkspaceTable,
    model_crates: Mapping[str, str],
) -> Policy:
    return Policy(
        denied_lints(workspace), FrozenOrderedDict(rows), model_crates
    )


def overridden(found: Dependency) -> bool:
    table = found.table
    sources = (table.version, table.package, table.path)
    remote = (table.git, table.registry, table.registry_index)
    return bool(found.extra) or any(v is not None for v in (*sources, *remote))


def inherited(
    name: str, found: Dependency, workspace: WorkspaceTable
) -> Result[Dependency, Finding]:
    base = workspace.dependencies.get(name) if found.table.workspace else None
    if base is None:
        message = f"{name}: missing workspace dependency"
        return Err(Finding("", "dep-workspace", message))
    if overridden(found):
        message = f"{name}: invalid override on an inherited dependency"
        return Err(Finding("", "dep-registry", message))
    features = (*(base.table.features or ()), *(found.table.features or ()))
    return Ok(with_features(base, features))


def resolve(
    name: str, found: Dependency, workspace: WorkspaceTable
) -> Result[Dependency, Finding]:
    if found.table.workspace is not None:
        return inherited(name, found, workspace)
    return Ok(found)


def remote(found: Dependency) -> bool:
    table = found.table
    return any(
        source is not None
        for source in (table.git, table.registry, table.registry_index)
    )


def approval_findings(
    name: str, kind: str, found: Dependency, approval: Approval
) -> Iterator[Finding]:
    table = found.table
    if table.version != approval.version or kind not in approval.kinds:
        detail = (
            f"{name}: {kind} dependency requires approval at its exact version"
        )
        yield Finding("", "dep-registry", detail)
    for key in found.extra:
        detail = (
            f"{name}: the key `{key}` is not allowed on a registry dependency"
        )
        yield Finding("", "dep-registry", detail)
    for feature in table.features or ():
        if feature not in approval.features:
            detail = f"{name}: feature `{feature}` is not in allowed_deps.txt"
            yield Finding("", "dep-registry", detail)


def registry_findings(
    name: str, kind: str, found: Dependency, approved: Mapping[str, Approval]
) -> Iterator[Finding]:
    table = found.table
    package = table.package if table.package is not None else name
    approval = approved.get(package)
    if remote(found):
        detail = f"{name}: git or alternate-registry dependency"
        yield Finding("", "dep-git", detail)
    elif table.path is not None:
        return
    elif approval is None:
        detail = f"{name}: {package} is not in allowed_deps.txt"
        yield Finding("", "dep-registry", detail)
    else:
        yield from approval_findings(name, kind, found, approval)


def dependency_findings(
    name: str,
    raw: Dependency,
    kind: str,
    workspace: WorkspaceTable,
    approved: Mapping[str, Approval],
) -> Iterator[Finding]:
    match resolve(name, raw, workspace):
        case Ok(found):
            yield from registry_findings(name, kind, found, approved)
        case Err(finding):
            yield finding


def manifest_findings(
    manifest: Manifest,
    workspace: WorkspaceTable,
    approved: Mapping[str, Approval],
) -> Iterator[Finding]:
    if manifest.lints is None or manifest.lints.workspace is not True:
        yield Finding("", "lints-key", "no `[lints] workspace = true`")
    for deps, kind in manifest.scopes():
        for name, raw in deps.items():
            yield from dependency_findings(name, raw, kind, workspace, approved)


def include_allowed(target: str, *, text: bool, domains: Sequence[str]) -> bool:
    spec = any(target == f"docs/behaviours/{domain}.md" for domain in domains)
    rest = target.removeprefix(f"{CLEAN}/")
    source = (
        PurePosixPath(target).suffix == ".rs"
        and rest != target
        and "/src/" in rest
    )
    return text and (spec or source)


def include_target(file: str, literal: str) -> str | None:
    parent = str(PurePosixPath(file).parent)
    return (
        normal(f"{parent}/{literal}") if not literal.startswith("/") else None
    )


def literal_finding(
    file: str, include: LiteralInclude, domains: Sequence[str]
) -> Finding | None:
    target = include_target(file, include.path)
    allowed = target is not None and include_allowed(
        target, text=include.text, domains=domains
    )
    own = '" or "'.join(domains)
    detail = (
        f'"{include.path}" is not "{own}"\'s spec or a clean crate\'s source'
    )
    return Finding(file, "include-path", detail) if not allowed else None


def include_finding(
    file: str, include: LiteralInclude | OtherInclude, domains: Sequence[str]
) -> Finding | None:
    match include:
        case LiteralInclude():
            return literal_finding(file, include, domains)
        case OtherInclude(call=call):
            return Finding(
                file, "include-path", f"{call} is not a literal path"
            )


def read_finding(
    file: str, read: str | None, domains: Sequence[str]
) -> Finding | None:
    if read is not None and read in domains:
        return None
    call = f'"{read}"' if read is not None else "vector_file"
    own = '" or "'.join(domains)
    detail = f'{call} is not vector_file::read("{own}")'
    return Finding(file, "vector-read", detail)


def source_findings(
    rel: str,
    path: str,
    tokens: Toks,
    domains: Sequence[str],
    denied: Container[str],
) -> Iterator[Finding]:
    file = f"{rel}/{path}"
    found = check_source(tokens, test_file=in_tests(path), denied=denied)
    yield from (Finding(file, hit.tag, hit.detail) for hit in found.hits)
    includes = (include_finding(file, i, domains) for i in found.includes)
    reads = (read_finding(file, read, domains) for read in found.vector_reads)
    yield from (
        finding for finding in (*includes, *reads) if finding is not None
    )


def source_path(path: str) -> bool:
    return path.startswith(("src/", "tests/")) and path.endswith(".rs")


def library_path(path: str) -> str | None:
    library = path.removeprefix("src/")
    test = library == path or in_tests(library)
    return library if not test else None


def library_findings(
    rel: str, library: Sequence[tuple[str, Toks]]
) -> Iterator[Finding]:
    paths = FrozenOrderedDict(enumerate(path for path, _ in library))
    for cycle in layering(library):
        yield Finding(
            f"{rel}/src/{paths.get(cycle.file)}", "layering", cycle.detail
        )


def check_crate(
    crate: Crate, workspace: WorkspaceTable, policy: Policy
) -> Iterator[Finding]:
    rel = f"{CLEAN}/{crate.name}"
    domains = policy.domains(crate.name)
    if crate.manifest is not None:
        found = manifest_findings(crate.manifest, workspace, policy.approved)
        yield from (
            Finding(f"{rel}/Cargo.toml", f.tag, f.detail) for f in found
        )
    parsed = FrozenList((path, toks(text)) for path, text in crate.sources)
    for path, tokens in parsed:
        yield from source_findings(rel, path, tokens, domains, policy.denied)
    library = FrozenList(
        (module, tokens)
        for path, tokens in parsed
        if (module := library_path(path)) is not None
    )
    yield from library_findings(rel, library)


def check(
    crates: Sequence[Crate], workspace: WorkspaceTable, policy: Policy
) -> FrozenList[Finding]:
    return FrozenList(
        finding
        for crate in crates
        for finding in check_crate(crate, workspace, policy)
    )
