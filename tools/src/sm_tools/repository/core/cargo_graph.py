from dataclasses import dataclass
from functools import partial
from pathlib import PurePosixPath
lazy from collections.abc import Mapping, Sequence

from standards_rust.rules.cargo import relative
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, collected
lazy from std.result import Result


@dataclass(frozen=True, slots=True)
class EdgeKindPayload:
    kind: str | None = None


@dataclass(frozen=True, slots=True)
class EdgePayload:
    pkg: str
    dep_kinds: Sequence[EdgeKindPayload] = ()


@dataclass(frozen=True, slots=True)
class NodePayload:
    id: str
    deps: Sequence[EdgePayload] = ()
    features: Sequence[str] = ()


@dataclass(frozen=True, slots=True)
class ResolvePayload:
    nodes: Sequence[NodePayload] = ()


@dataclass(frozen=True, slots=True)
class PackagePayload:
    id: str
    name: str
    version: str = ""
    source: str | None = None
    manifest_path: str | None = None


@dataclass(frozen=True, slots=True)
class MetadataPayload:
    workspace_root: str = ""
    packages: Sequence[PackagePayload] = ()
    workspace_members: Sequence[str] = ()
    resolve: ResolvePayload | None = None


@dataclass(frozen=True, slots=True)
class Resolved:
    id: str
    name: str
    version: str
    path: str | None
    features: FrozenList[str]
    edges: FrozenOrderedDict[str, FrozenOrderedSet[str]]


@dataclass(frozen=True, slots=True)
class Graph:
    members: FrozenOrderedSet[str]
    nodes: FrozenOrderedDict[str, Resolved]


@record
class Unlisted:
    node: str

    @property
    def message(self) -> str:
        return f"Cargo metadata lists no package for {self.node}"


def edge_kinds(edge: EdgePayload) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(kind.kind or "normal" for kind in edge.dep_kinds)


def local_path(package: PackagePayload, root: str) -> str | None:
    match package:
        case PackagePayload(source=None, manifest_path=str(manifest)):
            return relative(PurePosixPath(manifest).parent.as_posix(), root)
        case _:
            return None


def resolved_of(
    node: NodePayload, packages: Mapping[str, PackagePayload], root: str
) -> Result[Resolved, Unlisted]:
    match packages.get(node.id):
        case None:
            return Err(Unlisted(node=node.id))
        case package:
            return Ok(
                Resolved(
                    node.id,
                    package.name,
                    package.version,
                    local_path(package, root),
                    FrozenList(node.features),
                    FrozenOrderedDict(
                        (edge.pkg, edge_kinds(edge)) for edge in node.deps
                    ),
                )
            )


def graph_with(
    members: FrozenOrderedSet[str], nodes: FrozenList[Resolved]
) -> Graph:
    return Graph(members, FrozenOrderedDict((node.id, node) for node in nodes))


def graph_of(payload: MetadataPayload) -> Result[Graph, Unlisted]:
    packages = FrozenOrderedDict(
        (package.id, package) for package in payload.packages
    )
    nodes = payload.resolve.nodes if payload.resolve is not None else ()
    resolved = collected(
        resolved_of(node, packages, payload.workspace_root) for node in nodes
    )
    return resolved >> partial(
        graph_with, FrozenOrderedSet(payload.workspace_members)
    )


def reach(
    found: FrozenOrderedSet[str], edges: Mapping[str, FrozenList[str]]
) -> FrozenOrderedSet[str]:
    more = FrozenOrderedSet(
        other
        for identity in found
        for other in edges.get(identity, FrozenList())
        if other not in found
    )
    return reach(found | more, edges) if more else found


def closure(
    graph: Graph, names: FrozenOrderedSet[str], kinds: FrozenOrderedSet[str]
) -> FrozenList[Resolved]:
    roots = FrozenOrderedSet(
        node.id
        for node in graph.nodes.values()
        if node.id in graph.members and node.name in names
    )
    edges = FrozenOrderedDict(
        (
            node.id,
            FrozenList(
                target for target, used in node.edges.items() if used & kinds
            ),
        )
        for node in graph.nodes.values()
    )
    return FrozenList(
        node
        for identity in reach(roots, edges)
        if (node := graph.nodes.get(identity)) is not None
    )
