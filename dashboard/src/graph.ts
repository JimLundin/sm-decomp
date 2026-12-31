import { Schema } from "effect";

const tally = Schema.Record(Schema.String, Schema.Number);
const node = Schema.Struct({
  counts: Schema.Record(Schema.String, tally),
  id: Schema.String,
  scores: tally,
});
const link = Schema.Struct({
  kinds: tally,
  source: Schema.Number,
  target: Schema.Number,
});
const graph = Schema.Struct({
  links: Schema.Array(link),
  nodes: Schema.Array(node),
  scales: Schema.Record(Schema.String, Schema.Unknown),
});
type Graph = typeof graph.Type;
type GraphNode = typeof node.Type;
const decodeGraph = Schema.decodeUnknownEffect(Schema.fromJsonString(graph));

export type { Graph, GraphNode };
export { decodeGraph };
