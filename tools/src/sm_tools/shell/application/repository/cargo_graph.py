from pathlib import Path, PurePosixPath
from typing import NotRequired, TypedDict, assert_never, final, override
lazy from collections.abc import Callable, Iterator

from checks.base.schema import FrozenJsonValue
from standards_rust.rules.cargo import relative
from std.codec import Json, JsonValue
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import error, record
from std.result import Err, Ok, collected
lazy from std.collections import OrderedMapping
lazy from std.result import Result

from sm_tools.core.engine_runner import CargoPackageId
from sm_tools.core.repository.cargo_graph import (
    CargoPath,
    Graph,
    Resolved,
)
from sm_tools.shell.application.decoding import decoded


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


class CargoTargetRow(TypedDict, extra_items=JsonValue):
    name: NotRequired[str | None]
    src_path: PurePosixPath
    kind: NotRequired[FrozenList[str]]


class CargoDependencyRow(TypedDict, extra_items=JsonValue):
    path: NotRequired[PurePosixPath | None]


class StandardsRow(TypedDict, extra_items=JsonValue):
    layer: NotRequired[FrozenJsonValue]


class PackageMetadataRow(TypedDict, extra_items=JsonValue):
    standards: NotRequired[StandardsRow]


class CargoPackageRow(TypedDict, extra_items=JsonValue):
    id: CargoPackageId
    name: str
    version: NotRequired[str]
    source: NotRequired[str | None]
    manifest_path: NotRequired[Path | None]
    targets: NotRequired[FrozenList[CargoTargetRow]]
    dependencies: NotRequired[FrozenList[CargoDependencyRow]]
    metadata: NotRequired[PackageMetadataRow | None]
    publish: NotRequired[FrozenList[str] | None]


class MetadataPayload(TypedDict, extra_items=JsonValue):
    workspace_root: NotRequired[str]
    target_directory: NotRequired[str | None]
    packages: NotRequired[FrozenList[CargoPackageRow]]
    workspace_members: NotRequired[FrozenList[CargoPackageId]]
    resolve: NotRequired[ResolvePayload | None]


@final
@record
class Unlisted:
    node: str


def manifest_path(package: CargoPackageRow) -> Path:
    if path := package.get("manifest_path"):
        return path
    message = f"cargo metadata omitted the manifest for {package.get('id')}"
    raise ValueError(message)


def read_metadata(
    source: str,
    *,
    origin: str = "cargo metadata",
    refusal: Callable[[str], Exception | SystemExit] = ValueError,
) -> MetadataPayload:
    return decoded(Json(MetadataPayload).parse(source), origin, refusal=refusal)


def edge_kinds(edge: EdgePayload) -> Iterator[str]:
    return (kind.get("kind") or "normal" for kind in edge.get("dep_kinds", ()))


def local_path(package: CargoPackageRow, *, root: str) -> CargoPath | None:
    if package.get("source") is not None:
        return None
    match package.get("manifest_path"):
        case Path() as manifest:
            return CargoPath(
                relative(
                    PurePosixPath(manifest.parent), root=PurePosixPath(root)
                ).as_posix()
            )
        case _:
            return None


def resolved_of(
    node: NodePayload,
    *,
    packages: OrderedMapping[CargoPackageId, CargoPackageRow],
    root: str,
) -> Result[Resolved, Unlisted]:
    match packages.get(node.get("id")):
        case None:
            return Err(Unlisted(node=node.get("id")))
        case package:
            features = FrozenList.of(node.get("features", ()))
            return Ok(
                Resolved(
                    id=node.get("id"),
                    name=package.get("name"),
                    version=package.get("version", ""),
                    source=package.get("source"),
                    path=local_path(package, root=root),
                    features=features,
                    edges=FrozenOrderedDict.of_pairs(
                        (edge.get("pkg"), FrozenOrderedSet.of(edge_kinds(edge)))
                        for edge in node.get("deps", ())
                    ),
                )
            )


def graph_of(payload: MetadataPayload) -> Result[Graph, Unlisted]:
    packages = FrozenOrderedDict.of_pairs(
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
            members = FrozenOrderedSet.of(payload.get("workspace_members", ()))
            return Ok(
                Graph(
                    members=members,
                    nodes=FrozenOrderedDict.of_pairs(
                        (node.id, node) for node in found
                    ),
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
    match resolved := graph_of(read_metadata(source)):
        case Ok(graph):
            return graph
        case Err(unlisted):
            raise IncompleteGraphError(node=unlisted.node)
        case _:
            assert_never(resolved)
