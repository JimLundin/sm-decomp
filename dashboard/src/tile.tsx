import type { Cell } from "./treemap.ts";
import type { ReactElement } from "react";

const faint = 0.18;
const full = 1;

export const Tile = ({ cell }: { readonly cell: Cell }): ReactElement => (
  <a href={cell.folder === undefined ? undefined : `#${cell.folder}`} aria-label={cell.file.path}>
    <rect
      className={cell.file.tests ? "tests" : "source"}
      x={cell.box.left}
      y={cell.box.top}
      width={cell.box.width}
      height={cell.box.height}
      fillOpacity={faint + (full - faint) * cell.heat}
    >
      <title>{`${cell.file.path} · ${cell.file.lines.toLocaleString("en-US")} lines · ${cell.file.changes} commits`}</title>
    </rect>
  </a>
);
