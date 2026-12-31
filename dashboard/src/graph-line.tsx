import type { Line } from "./place.ts";
import type { ReactElement } from "react";

const none = 0;
const said = (line: Line): string =>
  Object.keys(line.tie.kinds)
    .map((kind) => `${(line.tie.kinds[kind] ?? none).toLocaleString("en-US")} ${kind}`)
    .join(", ");

export const GraphLine = ({ line }: { readonly line: Line }): ReactElement => (
  <path className={line.tone} d={line.curve} strokeWidth={line.width}>
    <title>{`${line.tie.from} depends on ${line.tie.to}: ${said(line)}`}</title>
  </path>
);
