import { crumbs, height, layout, opened, width } from "./treemap.ts";
import { MapLabel } from "./map-label.tsx";
import type { Project } from "./project.ts";
import type { ReactElement } from "react";
import { Tile } from "./tile.tsx";
import { useSyncExternalStore } from "react";

const heading = "Code map";
const label = "Rust files sized by lines of code and shaded by recent commits";

const subscribe = (notify: () => void): (() => void) => {
  globalThis.addEventListener("hashchange", notify);
  return () => {
    globalThis.removeEventListener("hashchange", notify);
  };
};
const current = (): string => globalThis.location.hash;
const server = (): string => "";

export const CodeMap = ({ project }: { readonly project: Project }): ReactElement => {
  const folder = opened(useSyncExternalStore(subscribe, current, server));
  const map = layout(project.files, folder);
  return (
    <section className="code-map">
      <h2>{heading}</h2>
      <p className="caption">{`Each box is a Rust file sized by lines of code. Brighter boxes had more commits in the last ${project.window} days. Amber boxes are tests. Select a box to open its folder.`}</p>
      <nav aria-label="Folder">
        {crumbs(folder).map((crumb) => (
          <a key={crumb.folder} href={`#${crumb.folder}`}>
            {crumb.name}
          </a>
        ))}
      </nav>
      <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={label}>
        {map.cells.map((cell) => (
          <Tile key={cell.file.path} cell={cell} />
        ))}
        {map.groups.map((group) => (
          <MapLabel key={group.name} group={group} />
        ))}
      </svg>
    </section>
  );
};
