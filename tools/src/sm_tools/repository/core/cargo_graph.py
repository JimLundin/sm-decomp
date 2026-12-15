from pathlib import PurePosixPath
from typing import NotRequired, TypedDict, assert_never, final
lazy from collections.abc import Mapping, Sequence

from standards_rust.rules.cargo import relative
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok, collected
from std.schema import JsonValue
lazy from std.collections import OrderedSet
lazy from std.result import Result


class EdgeKindPayload(TypedDict, extra_items=JsonValue):
    kind: NotRequired[str | None]


class EdgePayload(TypedDict, extra_items=JsonValue):
    pkg: str
    dep_kinds: NotRequired[Sequence[EdgeKindPayload]]


class NodePayload(TypedDict, extra_items=JsonValue):
    id: str
    deps: NotRequired[Sequence[EdgePayload]]
    features: NotRequired[Sequence[str]]


class ResolvePayload(TypedDict, extra_items=JsonValue):
    nodes: NotRequired[Sequence[NodePayload]]


class PackagePayload(TypedDict, extra_items=JsonValue):
    id: str
    name: str
    version: NotRequired[str]
    source: NotRequired[str | None]
    manifest_path: NotRequired[str | None]


class MetadataPayload(TypedDict, extra_items=JsonValue):
    workspace_root: NotRequired[str]
    packages: NotRequired[Sequence[PackagePayload]]
    workspace_members: NotRequired[Sequence[str]]
    resolve: NotRequired[ResolvePayload | None]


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
    return FrozenOrderedSet(
        kind.get("kind") or "normal" for kind in edge.get("dep_kinds", ())
    )


def local_path(package: PackagePayload, *, root: str) -> str | None:
    if package.get("source") is not None:
        return None
    match package.get("manifest_path"):
        case str() as manifest:
            return relative(
                PurePosixPath(manifest).parent.as_posix(), root=root
            )
        case _:
            return None


def resolved_of(
    node: NodePayload, *, packages: Mapping[str, PackagePayload], root: str
) -> Result[Resolved, Unlisted]:
    match packages.get(node.get("id")):
        case None:
            return Err(Unlisted(node=node.get("id")))
        case package:
            return Ok(
                Resolved(
                    id=node.get("id"),
                    name=package.get("name"),
                    version=package.get("version", ""),
                    path=local_path(package, root=root),
                    features=FrozenList(node.get("features", ())),
                    edges=FrozenOrderedDict(
                        (edge.get("pkg"), edge_kinds(edge))
                        for edge in node.get("deps", ())
                    ),
                )
            )


def graph_of(payload: MetadataPayload) -> Result[Graph, Unlisted]:
    packages = FrozenOrderedDict(
        (package.get("id"), package) for package in payload.get("packages", ())
    )
    resolve = payload.get("resolve")
    nodes = resolve.get("nodes", ()) if resolve else ()
    match resolved := collected(
        resolved_of(
            node, packages=packages, root=payload.get("workspace_root", "")
        )
        for node in nodes
    ):
        case Err(unlisted):
            return Err(unlisted)
        case Ok(found):
            return Ok(
                Graph(
                    members=FrozenOrderedSet(
                        payload.get("workspace_members", ())
                    ),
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
