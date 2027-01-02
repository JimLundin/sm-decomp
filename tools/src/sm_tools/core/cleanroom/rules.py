from functools import reduce
from pathlib import PurePosixPath
from typing import Final, assert_never, final
lazy from collections.abc import Iterable, Iterator

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
    OrderedSet,
)
from std.record import record

from sm_tools.core.cleanroom import source_rules
from sm_tools.core.cleanroom.layering import layering
from sm_tools.core.cleanroom.source_rules import LiteralInclude, OtherInclude
from sm_tools.core.cleanroom.tokens import Toks, toks
from sm_tools.core.repository.behaviours import is_spec
from sm_tools.core.repository.cargo_manifest import (
    Dependencies,
    Dependency,
    Manifest,
    WorkspaceTable,
    with_features,
)
from sm_tools.core.repository.rust import in_tests

CLEAN: Final = "crates/clean"
ALLOWED_DEPS: Final = "tools/cleanroom/allowed_deps.txt"
DENIED_LEVELS: Final = FrozenOrderedSet("deny", "forbid")


@final
@record
class Finding:
    path: PurePosixPath | None
    tag: str
    detail: str

    def text(self) -> str:
        path = self.path.as_posix() if self.path is not None else ""
        return f"{path}: {self.tag}: {self.detail}"


@final
@record
class Approval:
    version: str
    kinds: FrozenOrderedSet[str]
    features: FrozenOrderedSet[str]


@final
@record
class Policy:
    denied: FrozenOrderedSet[str]
    approved: FrozenOrderedDict[str, Approval]
    model_crates: FrozenOrderedDict[str, str]

    def domains(self, krate: str) -> FrozenList[str]:
        housed = FrozenList.of(
            domain
            for domain, home in self.model_crates.items()
            if home == krate
        )
        own = FrozenList(krate.replace("_", "-"))
        return FrozenList() if krate == "types" else housed or own


@final
@record
class Crate:
    name: str
    manifest: Manifest | None
    sources: FrozenList[tuple[str, str]]


def normal_step(
    parts: OrderedSequence[str] | None,
    part: str,
) -> FrozenList[str] | None:
    if parts is None or part == "/" or (part == ".." and not parts):
        return None
    return (
        FrozenList.of(parts[:-1]) if part == ".." else FrozenList(*parts, part)
    )


def normal(path: PurePosixPath) -> str | None:
    parts = reduce(normal_step, path.parts, FrozenList[str]())
    return "/".join(parts) if parts is not None else None


def approval_row(
    name: str,
    *,
    kinds: str,
    features: str,
    pinned: Dependencies,
) -> tuple[str, Approval] | str:
    found = pinned.get(name)
    version = found.table.version if found is not None else None
    if version is None or not version.startswith("="):
        return f"{name} needs an exact workspace version"
    return name, Approval(
        version=version,
        kinds=FrozenOrderedSet.of(kinds.split(",")),
        features=FrozenOrderedSet.of(
            f for f in features.split(",") if f != "-"
        ),
    )


def approval_line(
    line: str,
    *,
    pinned: Dependencies,
) -> tuple[str, Approval] | str | None:
    text, _, _ = line.partition("#")
    match text.split():
        case []:
            return None
        case [name, kinds, features]:
            return approval_row(
                name, kinds=kinds, features=features, pinned=pinned
            )
        case _:
            return f"allowed_deps.txt: `{line}` is not three columns"


def denied_lints(workspace: WorkspaceTable) -> FrozenOrderedSet[str]:
    tables = (("", workspace.lints.rust), ("clippy::", workspace.lints.clippy))
    return FrozenOrderedSet(
        "warnings",
        *(
            f"{prefix}{name}"
            for prefix, lints in tables
            for name, value in lints.items()
            if value in DENIED_LEVELS
        ),
    )


def policy(
    workspace: WorkspaceTable,
    *,
    allowed: str,
    model_crates: OrderedMapping[str, str],
) -> Policy | str:
    rows = FrozenList.of(
        row
        for line in allowed.splitlines()
        if (row := approval_line(line, pinned=workspace.dependencies))
        is not None
    )
    error = next((row for row in rows if isinstance(row, str)), None)
    if error is not None:
        return error
    approved = FrozenOrderedDict.of_pairs(
        row for row in rows if not isinstance(row, str)
    )
    return Policy(
        denied=denied_lints(workspace),
        approved=approved,
        model_crates=FrozenOrderedDict(source=model_crates.items()),
    )


def overridden(found: Dependency) -> bool:
    table = found.table
    sources = (table.version, table.package, table.path)
    remote = (table.git, table.registry, table.registry_index)
    return bool(found.extra) or any(v is not None for v in (*sources, *remote))


def inherited(
    name: str,
    *,
    found: Dependency,
    workspace: WorkspaceTable,
) -> Dependency | Finding:
    base = workspace.dependencies.get(name) if found.table.workspace else None
    if base is None:
        return Finding(
            path=None,
            tag="dep-workspace",
            detail=f"{name}: missing workspace dependency",
        )
    if overridden(found):
        message = f"{name}: invalid override on an inherited dependency"
        return Finding(path=None, tag="dep-registry", detail=message)
    features = (*(base.table.features or ()), *(found.table.features or ()))
    return with_features(base, features=FrozenList.of(features))


def resolve(
    name: str,
    *,
    found: Dependency,
    workspace: WorkspaceTable,
) -> Dependency | Finding:
    if found.table.workspace is not None:
        return inherited(name, found=found, workspace=workspace)
    return found


def remote(found: Dependency) -> bool:
    table = found.table
    return any(
        source is not None
        for source in (table.git, table.registry, table.registry_index)
    )


def approval_findings(
    name: str,
    *,
    kind: str,
    found: Dependency,
    approval: Approval,
) -> Iterator[Finding]:
    table = found.table
    if table.version != approval.version or kind not in approval.kinds:
        detail = (
            f"{name}: {kind} dependency requires approval at its exact version"
        )
        yield Finding(path=None, tag="dep-registry", detail=detail)
    for key in found.extra:
        detail = (
            f"{name}: the key `{key}` is not allowed on a registry dependency"
        )
        yield Finding(path=None, tag="dep-registry", detail=detail)
    yield from (
        Finding(
            path=None,
            tag="dep-registry",
            detail=f"{name}: feature `{feature}` is not in allowed_deps.txt",
        )
        for feature in table.features or ()
        if feature not in approval.features
    )


def registry_findings(
    name: str,
    *,
    kind: str,
    found: Dependency,
    approved: OrderedMapping[str, Approval],
) -> Iterator[Finding]:
    table = found.table
    package = table.package if table.package is not None else name
    approval = approved.get(package)
    if remote(found):
        detail = f"{name}: git or alternate-registry dependency"
        yield Finding(path=None, tag="dep-git", detail=detail)
    elif table.path is not None:
        return
    elif approval is None:
        detail = f"{name}: {package} is not in allowed_deps.txt"
        yield Finding(path=None, tag="dep-registry", detail=detail)
    else:
        yield from approval_findings(
            name, kind=kind, found=found, approval=approval
        )


def dependency_findings(
    name: str,
    *,
    raw: Dependency,
    kind: str,
    workspace: WorkspaceTable,
    approved: OrderedMapping[str, Approval],
) -> Iterator[Finding]:
    match found := resolve(name, found=raw, workspace=workspace):
        case Finding():
            yield found
        case _:
            yield from registry_findings(
                name, kind=kind, found=found, approved=approved
            )


def manifest_findings(
    manifest: Manifest,
    *,
    workspace: WorkspaceTable,
    approved: OrderedMapping[str, Approval],
) -> Iterator[Finding]:
    if not manifest.inherits_lints():
        yield Finding(
            path=None, tag="lints-key", detail="no `[lints] workspace = true`"
        )
    for deps, kind in manifest.scopes():
        for name, raw in deps.items():
            yield from dependency_findings(
                name, raw=raw, kind=kind, workspace=workspace, approved=approved
            )


def include_allowed(
    target: str,
    *,
    text: bool,
    domains: OrderedSequence[str],
) -> bool:
    spec = is_spec(target) and PurePosixPath(target).stem in domains
    rest = target.removeprefix(f"{CLEAN}/")
    source = (
        PurePosixPath(target).suffix == ".rs"
        and rest != target
        and "/src/" in rest
    )
    return text and (spec or source)


def include_target(
    file: PurePosixPath,
    *,
    literal: PurePosixPath,
) -> str | None:
    return normal(file.parent / literal) if not literal.is_absolute() else None


def literal_finding(
    file: PurePosixPath,
    *,
    include: LiteralInclude,
    domains: OrderedSequence[str],
) -> Finding | None:
    target = include_target(file, literal=include.path)
    allowed = target is not None and include_allowed(
        target, text=include.text, domains=domains
    )
    own = '" or "'.join(domains)
    detail = (
        f'"{include.literal}" is not "{own}"\'s spec or a clean crate\'s source'
    )
    return (
        Finding(path=file, tag="include-path", detail=detail)
        if not allowed
        else None
    )


def include_finding(
    file: PurePosixPath,
    *,
    include: LiteralInclude | OtherInclude,
    domains: OrderedSequence[str],
) -> Finding | None:
    match include:
        case LiteralInclude():
            return literal_finding(file, include=include, domains=domains)
        case OtherInclude(call=call):
            return Finding(
                path=file,
                tag="include-path",
                detail=f"{call} is not a literal path",
            )
        case _:
            assert_never(include)


def read_finding(
    file: PurePosixPath,
    *,
    read: str | None,
    domains: OrderedSequence[str],
) -> Finding | None:
    if read is not None and read in domains:
        return None
    call = f'"{read}"' if read is not None else "vector_file"
    own = '" or "'.join(domains)
    detail = f'expected a vector_file reader with literal domain "{own}", found {call}'
    return Finding(path=file, tag="vector-read", detail=detail)


def source_findings(
    rel: str,
    *,
    source_name: str,
    tokens: Toks,
    domains: OrderedSequence[str],
    denied: OrderedSet[str],
) -> Iterator[Finding]:
    file = PurePosixPath(rel) / source_name
    found = source_rules.check(
        tokens, test_file=in_tests(source_name), denied=denied
    )
    yield from (
        Finding(path=file, tag=hit.tag, detail=hit.detail) for hit in found.hits
    )
    includes = (
        include_finding(file, include=i, domains=domains)
        for i in found.includes
    )
    reads = (
        read_finding(file, read=read, domains=domains)
        for read in found.vector_reads
    )
    yield from (
        finding for finding in (*includes, *reads) if finding is not None
    )


def source_path(source_name: str) -> bool:
    return source_name.startswith(("src/", "tests/")) and source_name.endswith(
        ".rs"
    )


def library_path(source_name: str) -> str | None:
    library = source_name.removeprefix("src/")
    test = library == source_name or in_tests(library)
    return library if not test else None


def library_findings(
    rel: str,
    *,
    library: OrderedSequence[tuple[str, Toks]],
) -> Iterator[Finding]:
    paths = FrozenOrderedDict(source=enumerate(path for path, _ in library))
    for cycle in layering(library):
        yield Finding(
            path=PurePosixPath(rel) / "src" / str(paths.get(cycle.file)),
            tag="layering",
            detail=cycle.detail,
        )


def check_crate(
    crate: Crate,
    *,
    workspace: WorkspaceTable,
    policy: Policy,
) -> Iterator[Finding]:
    rel = f"{CLEAN}/{crate.name}"
    domains = policy.domains(crate.name)
    if crate.manifest is not None:
        found = manifest_findings(
            crate.manifest, workspace=workspace, approved=policy.approved
        )
        yield from (
            Finding(
                path=PurePosixPath(rel) / "Cargo.toml",
                tag=f.tag,
                detail=f.detail,
            )
            for f in found
        )
    parsed = FrozenList.of((path, toks(text)) for path, text in crate.sources)
    for path, tokens in parsed:
        yield from source_findings(
            rel,
            source_name=path,
            tokens=tokens,
            domains=domains,
            denied=policy.denied,
        )
    library = FrozenList.of(
        (module, tokens)
        for path, tokens in parsed
        if (module := library_path(path)) is not None
    )
    yield from library_findings(rel, library=library)


def check(
    crates: Iterable[Crate],
    *,
    workspace: WorkspaceTable,
    policy: Policy,
) -> Iterator[Finding]:
    return (
        finding
        for crate in crates
        for finding in check_crate(crate, workspace=workspace, policy=policy)
    )
