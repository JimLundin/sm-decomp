from std.decode import decoded_json
from std.result import Err, Ok

from sm_tools.repository.core.cargo_graph import MetadataPayload, graph_of
from sm_tools.shell.decoding import decoded
lazy from sm_tools.repository.core.cargo_graph import Graph


class IncompleteGraphError(ValueError):
    def __init__(self, node: str) -> None:
        super().__init__(f"Cargo metadata lists no package for {node}")
        self.node: str = node


def read_graph(source: str) -> Graph:
    found = decoded_json(source, schema=MetadataPayload)
    match graph_of(decoded(found, "cargo metadata")):
        case Ok(graph):
            return graph
        case Err(unlisted):
            raise IncompleteGraphError(unlisted.node)
