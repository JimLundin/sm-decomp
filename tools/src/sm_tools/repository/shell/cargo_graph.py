from pathlib import PurePosixPath
from typing import NotRequired, TypedDict, assert_never, final, override
lazy from collections.abc import Iterator

from standards_rust.rules.cargo import relative
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decoded_json
from std.record import error, record
from std.result import Err, Ok, collected
from std.schema import JsonValue
lazy from std.collections import ReadableMapping
lazy from std.result import Result

from sm_tools.core.engine_runner import CargoPackageId
from sm_tools.repository.core.cargo_graph import (
    CargoPath,
    Graph,
    Resolved,
)
from sm_tools.shell.decoding import decoded


class EdgeKindPayload(TypedDict, extra_items=JsonValue):
    kind: NotRequired[str | None]


class EdgePayload(TypedDict, extra_items=JsonValue):
    pkg: CargoPackageId
    dep_kinds: NotRequired[FrozenList[EdgeKindPayload]]


class NodePayload(TypedDict, extra_items=JsonValue):
    id: CargoPackageId
    deps: NotRequired[FrozenList[EdgePayload]]
    features: NotRequired[FrozenList[str]]


class ResolvePayload(TypedDict, extra_items=JsonValue):
    nodes: NotRequired[FrozenList[NodePayload]]


class PackagePayload(TypedDict, extra_items=JsonValue):
    id: CargoPackageId
    name: str
    version: NotRequired[str]
    source: NotRequired[str | None]
    manifest_path: NotRequired[PurePosixPath | None]


class MetadataPayload(TypedDict, extra_items=JsonValue):
    workspace_root: NotRequired[str]
    packages: NotRequired[FrozenList[PackagePayload]]
    workspace_members: NotRequired[FrozenList[CargoPackageId]]
    resolve: NotRequired[ResolvePayload | None]


@final
@record
class Unlisted:
    node: str


def edge_kinds(edge: EdgePayload) -> Iterator[str]:
    return (kind.get("kind") or "normal" for kind in edge.get("dep_kinds", ()))


def local_path(package: PackagePayload, *, root: str) -> CargoPath | None:
    if package.get("source") is not None:
        return None
    match package.get("manifest_path"):
        case PurePosixPath() as manifest:
            return CargoPath(relative(manifest.parent, root=root))
        case _:
            return None


def resolved_of(
    node: NodePayload,
    *,
    packages: ReadableMapping[CargoPackageId, PackagePayload],
    root: str,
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
                        (edge.get("pkg"), FrozenOrderedSet(edge_kinds(edge)))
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


@final
@error
class IncompleteGraphError(ValueError):
    node: str

    @override
    def __str__(self) -> str:
        return f"Cargo metadata lists no package for {self.node}"


def read_graph(source: str) -> Graph:
    found = decoded_json(source, MetadataPayload)
    match resolved := graph_of(decoded(found, "cargo metadata")):
        case Ok(graph):
            return graph
        case Err(unlisted):
            raise IncompleteGraphError(node=unlisted.node)
        case _:
            assert_never(resolved)
