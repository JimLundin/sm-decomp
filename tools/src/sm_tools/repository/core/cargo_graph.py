from dataclasses import dataclass
from pathlib import PurePosixPath
from typing import final
lazy from collections.abc import Mapping, Sequence

import msgspec
from standards_rust.rules.cargo import relative
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet


@final
class EdgeKindPayload(msgspec.Struct, frozen=True):
    kind: str | None = None


@final
class EdgePayload(msgspec.Struct, frozen=True):
    pkg: str
    dep_kinds: Sequence[EdgeKindPayload] = ()


@final
class NodePayload(msgspec.Struct, frozen=True):
    id: str
    deps: Sequence[EdgePayload] = ()
    features: Sequence[str] = ()


@final
class ResolvePayload(msgspec.Struct, frozen=True):
    nodes: Sequence[NodePayload] = ()


@final
class PackagePayload(msgspec.Struct, frozen=True):
    id: str
    name: str
    version: str = ""
    source: str | None = None
    manifest_path: str | None = None


@final
class MetadataPayload(msgspec.Struct, frozen=True):
    workspace_root: str = ""
    packages: Sequence[PackagePayload] = ()
    workspace_members: Sequence[str] = ()
    resolve: ResolvePayload | None = None


@final
@dataclass(frozen=True, slots=True)
class Resolved:
    id: str
    name: str
    version: str
    path: str | None
    features: FrozenList[str]
    edges: FrozenOrderedDict[str, FrozenOrderedSet[str]]


@final
@dataclass(frozen=True, slots=True)
class Graph:
    members: FrozenOrderedSet[str]
    nodes: FrozenOrderedDict[str, Resolved]


class IncompleteGraphError(ValueError):
    def __init__(self, node: str) -> None:
        super().__init__(f"Cargo metadata lists no package for {node}")


def edge_kinds(edge: EdgePayload) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(kind.kind or "normal" for kind in edge.dep_kinds)


def local_path(package: PackagePayload, root: str) -> str | None:
    match package:
        case PackagePayload(source=None, manifest_path=str(manifest)):
            return relative(
                PurePosixPath(manifest).parent.as_posix(), root=root
            )
        case _:
            return None


def package_for(
    packages: Mapping[str, PackagePayload], node: NodePayload
) -> PackagePayload:
    match packages.get(node.id):
        case None:
            raise IncompleteGraphError(node.id)
        case package:
            return package


def resolved_of(
    node: NodePayload, packages: Mapping[str, PackagePayload], root: str
) -> Resolved:
    package = package_for(packages, node)
    return Resolved(
        node.id,
        package.name,
        package.version,
        local_path(package, root),
        FrozenList(node.features),
        FrozenOrderedDict((edge.pkg, edge_kinds(edge)) for edge in node.deps),
    )


def read_graph(source: str) -> Graph:
    payload = msgspec.json.decode(source, type=MetadataPayload)
    packages = FrozenOrderedDict(
        (package.id, package) for package in payload.packages
    )
    nodes = payload.resolve.nodes if payload.resolve is not None else ()
    return Graph(
        FrozenOrderedSet(payload.workspace_members),
        FrozenOrderedDict(
            (node.id, resolved_of(node, packages, payload.workspace_root))
            for node in nodes
        ),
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
