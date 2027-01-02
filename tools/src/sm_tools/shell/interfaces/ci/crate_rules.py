import sys
from pathlib import Path, PurePosixPath
from typing import Final
lazy from collections.abc import Callable, Iterator

from checks.base.schema import FrozenTomlValue
from checks.languages.judging import readable_texts
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Err, catching
lazy from std.collections import OrderedMapping

from sm_tools.core.ci import named_cases
from sm_tools.core.ci.crate_rules import (
    LEDGER,
    PROTECTED_CRATES,
    REGISTRY_LEDGER,
    Finding,
    RegistryScope,
    catalogue_findings,
    fault_findings,
    front_end_findings,
    inventory_findings,
    source_findings,
)
from sm_tools.core.faults.check_mutants import MANIFEST
from sm_tools.core.repository.cargo_graph import Resolved
from sm_tools.shell.application.decoding import decoded, toml_bytes
from sm_tools.shell.application.io import read_bytes, read_text
from sm_tools.shell.application.process import output
from sm_tools.shell.application.repository.behaviours import spec_paths
from sm_tools.shell.application.repository.cargo_graph import read_graph
from sm_tools.shell.application.repository.cargo_manifest import manifest
from sm_tools.shell.interfaces.repository.inventory import cargo_metadata
from sm_tools.shell.interfaces.sources import LISTED, rust_sources
lazy from sm_tools.core.repository.cargo_graph import Graph

FIXTURES: Final = (
    "scenarios/replay/*.toml",
    "scenarios/vectors/*.toml",
    "crates/verify/src/*.toml",
)


def fixture_sources(root: Path) -> OrderedMapping[str, str]:
    listed = output("git", *LISTED, *FIXTURES, cwd=root, check=True)
    paths = (
        PurePosixPath(file)
        for file in listed.stdout.decode().split("\0")
        if file
    )
    sources = decoded(readable_texts(root, paths=paths), str(root))
    return FrozenOrderedDict.of_pairs(
        (path.as_posix(), text) for path, text in sources.items()
    )


def fixture_findings(fixtures: OrderedMapping[str, str]) -> Iterator[Finding]:
    for file, text in fixtures.items():
        if "true" not in text and "false" not in text:
            continue
        match toml_bytes(text, schema=FrozenOrderedDict[str, FrozenTomlValue]):
            case Err(error):
                yield Finding(
                    path=PurePosixPath(file),
                    line=0,
                    rule=named_cases.RULE,
                    detail=error.message,
                )
            case parsed:
                for key in named_cases.boolean_values(parsed.value):
                    yield Finding(
                        path=PurePosixPath(file),
                        line=0,
                        rule=named_cases.RULE,
                        detail=f"{key}: use a named case in the fixture",
                    )


def dependencies(data: bytes) -> OrderedMapping[str, FrozenOrderedSet[str]]:
    rows = decoded(
        toml_bytes(data, schema=dict[str, list[str]]),
        LEDGER,
    )
    for name, deps in rows.items():
        if len(deps) != len(FrozenOrderedSet.of(deps)):
            message = f"{LEDGER}: {name} lists a dependency twice"
            raise ValueError(message)
    return FrozenOrderedDict.of_pairs(
        (name, FrozenOrderedSet.of(deps)) for name, deps in rows.items()
    )


def lint_findings(
    graph: Graph,
    *,
    load: Callable[[PurePosixPath], str],
) -> Iterator[Finding]:
    for member in graph.members:
        match graph.nodes.get(member):
            case Resolved(path=str() as folder):
                path = PurePosixPath(folder) / "Cargo.toml"
            case _:
                message = f"cargo metadata omitted the manifest for {member}"
                raise ValueError(message)
        text = load(path)
        package = decoded(manifest(text), str(path))
        if not package.inherits_lints():
            yield Finding(
                path=path,
                line=0,
                rule="workspace lints",
                detail="set workspace = true under [lints]",
            )


def validate_scope(scope: RegistryScope) -> None:
    for root in (*scope.roots, *scope.tests):
        if root not in PROTECTED_CRATES:
            message = f"{REGISTRY_LEDGER}: unknown consumer {root}"
            raise ValueError(message)
    for name, reason in scope.packages.items():
        if not reason.strip():
            message = f"{REGISTRY_LEDGER}: {name} needs a reason"
            raise ValueError(message)


def registry_dependencies(data: bytes) -> OrderedMapping[str, RegistryScope]:
    entries = decoded(
        toml_bytes(
            data, schema=FrozenOrderedDict[str, FrozenList[RegistryScope]]
        ),
        REGISTRY_LEDGER,
    )
    scopes = entries.get("scope", FrozenList())
    for scope in scopes:
        validate_scope(scope)
    rows = FrozenList.of(
        (name, scope) for scope in scopes for name in scope.packages
    )
    approved = FrozenOrderedDict(source=rows)
    if len(rows) != len(approved):
        message = f"{REGISTRY_LEDGER}: duplicate package"
        raise ValueError(message)
    return approved


def check_inventory(
    metadata: str,
    *,
    ledger: bytes,
    registry: bytes,
    load: Callable[[PurePosixPath], str],
) -> FrozenList[Finding]:
    graph = read_graph(metadata)
    table = dependencies(ledger)
    return FrozenList(
        *inventory_findings(graph, table=table),
        *front_end_findings(graph, approved=registry_dependencies(registry)),
        *lint_findings(graph, load=load),
    )


@catching(OSError, ValueError)
def collect_inventory(root: Path) -> FrozenList[Finding]:
    def load(path: PurePosixPath) -> str:
        return read_text(root / path)

    metadata = cargo_metadata(root, "--locked", "--all-features")
    return check_inventory(
        metadata,
        ledger=read_bytes(root / LEDGER),
        registry=read_bytes(root / REGISTRY_LEDGER),
        load=load,
    )


def name_findings(root: Path) -> Iterator[Finding]:
    for spec in spec_paths(root).values():
        relative = PurePosixPath(spec.relative_to(root))
        yield from catalogue_findings(relative, text=read_text(spec))
    yield from fault_findings(read_text(root / MANIFEST))


def main() -> int:
    root = Path()
    sources = rust_sources(
        root,
        FrozenList("crates"),
    )
    match inventory := collect_inventory(root):
        case Err(error):
            _ = sys.stderr.write(f"crate-rules: {error}\n")
            return 2
        case _:
            crate_findings = inventory.value
    found = (
        *crate_findings,
        *source_findings(sources),
        *fixture_findings(fixture_sources(root)),
        *name_findings(root),
    )
    _ = sys.stdout.write("".join(f"{finding.text()}\n" for finding in found))
    _ = sys.stdout.write(f"crate-rules: {len(found)} findings\n")
    return 1 if found else 0
