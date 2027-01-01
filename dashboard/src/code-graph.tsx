import { crumbs, read, write } from "./view.ts";
import type { Graph } from "./graph.ts";
import { GraphPicture } from "./graph-picture.tsx";
import { PartDetail } from "./part-detail.tsx";
import type { ReactElement } from "react";
import { fold } from "./fold.ts";
import { place } from "./place.ts";
import { useSyncExternalStore } from "react";

const heading = "Code map";
const crates = "crates/";
const guide =
  "How the code connects, from Librarian's graph. Each node is a folder or file, sized by the chosen scale. A line means the node on the left depends on the node on the right. Orange marks a cycle.";

const subscribe = (notify: () => void): (() => void) => {
  globalThis.addEventListener("hashchange", notify);
  return () => {
    globalThis.removeEventListener("hashchange", notify);
  };
};
const current = (): string => globalThis.location.hash;
const server = (): string => "";

export const CodeGraph = ({ graph }: { readonly graph: Graph }): ReactElement => {
  const hash = useSyncExternalStore(subscribe, current, server);
  const start = hash === "" && graph.nodes.some((node) => node.id.startsWith(crates));
  const view = read(start ? `#${crates}` : hash);
  const folded = fold(graph, view);
  return (
    <section className="code-map">
      <h2>{heading}</h2>
      <p className="caption">{guide}</p>
      <nav aria-label="Scale">
        {Object.keys(graph.scales).map((scale) => (
          <a key={scale} href={write({ ...view, scale })} aria-current={scale === view.scale}>
            {scale}
          </a>
        ))}
      </nav>
      <nav aria-label="Folder">
        {crumbs(view).map((crumb) => (
          <a key={crumb.folder} href={write({ ...view, folder: crumb.folder, pick: "" })}>
            {crumb.name}
          </a>
        ))}
      </nav>
      <GraphPicture picture={place(folded, view)} />
      <PartDetail folded={folded} view={view} />
    </section>
  );
};
