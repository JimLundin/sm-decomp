import type { Graph, GraphNode } from "./graph.ts";
import type { View } from "./view.ts";

const none = 0;
const separator = "/";
const joint = "\n";

interface Part {
  readonly files: number;
  readonly folder: string;
  readonly name: string;
  readonly score: number;
  readonly tokens: number;
}
interface Tie {
  readonly count: number;
  readonly from: string;
  readonly kinds: Readonly<Record<string, number>>;
  readonly to: string;
}
interface Folded {
  readonly parts: ReadonlyArray<Part>;
  readonly ties: ReadonlyArray<Tie>;
}

const nameIn = (id: string, folder: string): string | undefined =>
  id.startsWith(folder) ? id.slice(folder.length).split(separator).at(none) : undefined;

const sum = (counts: ReadonlyArray<number>): number => {
  let all = none;
  for (const count of counts) {
    all += count;
  }
  return all;
};

const total = (tally: Readonly<Record<string, number>>): number => sum(Object.values(tally));

const tokens = (node: GraphNode): number =>
  sum(Object.values(node.counts).map((counts) => counts["tokens"] ?? none));

const merged = (
  left: Readonly<Record<string, number>>,
  right: Readonly<Record<string, number>>,
): Readonly<Record<string, number>> =>
  Object.fromEntries(
    [...new Set([...Object.keys(left), ...Object.keys(right)])].map((kind) => [
      kind,
      (left[kind] ?? none) + (right[kind] ?? none),
    ]),
  );

const partOf = (name: string, nodes: ReadonlyArray<GraphNode>, view: View): Part => ({
  files: nodes.length,
  folder: nodes.some((node) => node.id === `${view.folder}${name}`)
    ? ""
    : `${view.folder}${name}${separator}`,
  name,
  score: sum(nodes.map((node) => node.scores[view.scale] ?? none)),
  tokens: sum(nodes.map((node) => tokens(node))),
});

const partsOf = (graph: Graph, view: View): ReadonlyArray<Part> => {
  const inside = graph.nodes.filter((node) => nameIn(node.id, view.folder) !== undefined);
  const names = [...new Set(inside.map((node) => nameIn(node.id, view.folder) ?? ""))];
  return names
    .map((name) =>
      partOf(
        name,
        inside.filter((node) => nameIn(node.id, view.folder) === name),
        view,
      ),
    )
    .toSorted((left, right) => right.score - left.score || left.name.localeCompare(right.name));
};

const tiesOf = (graph: Graph, view: View): ReadonlyArray<Tie> => {
  const names = graph.nodes.map((node) => nameIn(node.id, view.folder));
  const found = new Map<string, Tie>();
  for (const link of graph.links) {
    const from = names.at(link.source);
    const to = names.at(link.target);
    if (from !== undefined && to !== undefined && from !== to) {
      const key = `${from}${joint}${to}`;
      const before = found.get(key);
      found.set(key, {
        count: (before?.count ?? none) + total(link.kinds),
        from,
        kinds: merged(before?.kinds ?? {}, link.kinds),
        to,
      });
    }
  }
  return [...found.values()];
};

const fold = (graph: Graph, view: View): Folded => ({
  parts: partsOf(graph, view),
  ties: tiesOf(graph, view),
});

export type { Folded, Part, Tie };
export { fold };
