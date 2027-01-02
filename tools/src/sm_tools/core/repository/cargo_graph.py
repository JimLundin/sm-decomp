from typing import NewType, final
lazy from collections.abc import Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSet

lazy from sm_tools.core.engine_runner import CargoPackageId

CargoPath = NewType("CargoPath", str)


@final
@record
class Resolved:
    id: CargoPackageId
    name: str
    version: str
    source: str | None
    path: CargoPath | None
    features: FrozenList[str]
    edges: FrozenOrderedDict[CargoPackageId, FrozenOrderedSet[str]]


@final
@record
class Graph:
    members: FrozenOrderedSet[CargoPackageId]
    nodes: FrozenOrderedDict[CargoPackageId, Resolved]


def reach(
    found: OrderedSet[CargoPackageId],
    *,
    edges: OrderedMapping[CargoPackageId, FrozenList[CargoPackageId]],
) -> FrozenOrderedSet[CargoPackageId]:
    more = FrozenOrderedSet.of(
        other
        for identity in found
        for other in edges.get(identity, FrozenList())
        if other not in found
    )
    return (
        reach(FrozenOrderedSet.of(found) | more, edges=edges)
        if more
        else FrozenOrderedSet.of(found)
    )


def closure(
    graph: Graph,
    *,
    names: OrderedSet[str],
    kinds: OrderedSet[str],
) -> Iterator[Resolved]:
    roots = FrozenOrderedSet.of(
        node.id
        for node in graph.nodes.values()
        if node.id in graph.members and node.name in names
    )
    edges = FrozenOrderedDict.of_pairs(
        (
            node.id,
            FrozenList.of(
                target for target, used in node.edges.items() if used & kinds
            ),
        )
        for node in graph.nodes.values()
    )
    return (
        node
        for identity in reach(roots, edges=edges)
        if (node := graph.nodes.get(identity)) is not None
    )
