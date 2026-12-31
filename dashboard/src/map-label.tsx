import type { Group } from "./treemap.ts";
import type { ReactElement } from "react";

const indent = 4;
const baseline = 13;

export const MapLabel = ({ group }: { readonly group: Group }): ReactElement => (
  <text x={group.box.left + indent} y={group.box.top + baseline}>
    {`${group.name} · ${group.lines.toLocaleString("en-US")}`}
  </text>
);
