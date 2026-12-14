from typing import assert_never, final, override

from std.decode import decoded_json
from std.record import error
from std.result import Err, Ok

from sm_tools.repository.core.cargo_graph import MetadataPayload, graph_of
from sm_tools.shell.decoding import decoded
lazy from sm_tools.repository.core.cargo_graph import Graph


@final
@error
class IncompleteGraphError(ValueError):
    node: str

    @override
    def __str__(self) -> str:
        return f"Cargo metadata lists no package for {self.node}"


def read_graph(source: str) -> Graph:
    found = decoded_json(source, schema=MetadataPayload)
    match resolved := graph_of(decoded(found, "cargo metadata")):
        case Ok(graph):
            return graph
        case Err(unlisted):
            raise IncompleteGraphError(node=unlisted.node)
        case _:
            assert_never(resolved)
