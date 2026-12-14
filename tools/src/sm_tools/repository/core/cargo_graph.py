from pathlib import PurePosixPath
from typing import assert_never, final
lazy from collections.abc import Mapping, Sequence

from standards_rust.rules.cargo import relative
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, collected
lazy from std.collections import OrderedSet
lazy from std.result import Result


@final
@record
class EdgeKindPayload:
    kind: str | None = None


@final
@record
class EdgePayload:
    pkg: str
    dep_kinds: Sequence[EdgeKindPayload] = ()


@final
@record
class NodePayload:
    id: str
    deps: Sequence[EdgePayload] = ()
    features: Sequence[str] = ()


@final
@record
class ResolvePayload:
    nodes: Sequence[NodePayload] = ()


@final
@record
class PackagePayload:
    id: str
    name: str
    version: str = ""
    source: str | None = None
    manifest_path: str | None = None


@final
@record
class MetadataPayload:
    workspace_root: str = ""
    packages: Sequence[PackagePayload] = ()
    workspace_members: Sequence[str] = ()
    resolve: ResolvePayload | None = None


@final
@record
class Resolved:
    id: str
    name: str
    version: str
    path: str | None
    features: FrozenList[str]
    edges: FrozenOrderedDict[str, FrozenOrderedSet[str]]


@final
@record
class Graph:
    members: FrozenOrderedSet[str]
    nodes: FrozenOrderedDict[str, Resolved]


@final
@record
class Unlisted:
    node: str


def edge_kinds(edge: EdgePayload) -> FrozenOrderedSet[str]:
    return FrozenOrderedSet(kind.kind or "normal" for kind in edge.dep_kinds)


def local_path(package: PackagePayload, *, root: str) -> str | None:
    match package:
        case PackagePayload(source=None, manifest_path=str(manifest)):
            return relative(
                PurePosixPath(manifest).parent.as_posix(), root=root
            )
        case _:
            return None


def resolved_of(
    node: NodePayload, *, packages: Mapping[str, PackagePayload], root: str
) -> Result[Resolved, Unlisted]:
    match packages.get(node.id):
        case None:
            return Err(Unlisted(node=node.id))
        case package:
            return Ok(
                Resolved(
                    id=node.id,
                    name=package.name,
                    version=package.version,
                    path=local_path(package, root=root),
                    features=FrozenList(node.features),
                    edges=FrozenOrderedDict(
                        (edge.pkg, edge_kinds(edge)) for edge in node.deps
                    ),
                )
            )


def graph_of(payload: MetadataPayload) -> Result[Graph, Unlisted]:
    packages = FrozenOrderedDict(
        (package.id, package) for package in payload.packages
    )
    nodes = payload.resolve.nodes if payload.resolve is not None else ()
    match resolved := collected(
        resolved_of(node, packages=packages, root=payload.workspace_root)
        for node in nodes
    ):
        case Err(unlisted):
            return Err(unlisted)
        case Ok(found):
            return Ok(
                Graph(
                    members=FrozenOrderedSet(payload.workspace_members),
                    nodes=FrozenOrderedDict((node.id, node) for node in found),
                )
            )
        case _:
            assert_never(resolved)


def reach(
    found: OrderedSet[str], *, edges: Mapping[str, FrozenList[str]]
) -> FrozenOrderedSet[str]:
    more = FrozenOrderedSet(
        other
        for identity in found
        for other in edges.get(identity, FrozenList())
        if other not in found
    )
    return (
        reach(FrozenOrderedSet(found) | more, edges=edges)
        if more
        else FrozenOrderedSet(found)
    )


def closure(
    graph: Graph, *, names: OrderedSet[str], kinds: OrderedSet[str]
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
        for identity in reach(roots, edges=edges)
        if (node := graph.nodes.get(identity)) is not None
    )
