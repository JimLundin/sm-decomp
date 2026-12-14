from std.decode import decoded_json

from sm_tools.repository.core.cargo_graph import MetadataPayload, graph_of
from sm_tools.shell.decoding import decoded
lazy from sm_tools.repository.core.cargo_graph import Graph


def read_graph(source: str) -> Graph:
    found = decoded_json(source, schema=MetadataPayload)
    return graph_of(decoded(found, "cargo metadata"))
