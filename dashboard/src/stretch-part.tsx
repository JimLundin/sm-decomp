import type { CSSProperties, ReactElement } from "react";
import type { Stretch } from "./project.ts";

const one = 1;
const hundred = 100;

const frames = (stretch: Stretch): number => stretch.last - stretch.first + one;
const sized = (stretch: Stretch): CSSProperties => ({ flexGrow: frames(stretch) });
const filled = (stretch: Stretch): CSSProperties => ({
  width: `${(hundred * stretch.held) / frames(stretch)}%`,
});

export const StretchPart = ({ stretch }: { readonly stretch: Stretch }): ReactElement => (
  <li
    style={sized(stretch)}
    title={`${stretch.name}: ${stretch.held.toLocaleString("en-US")} of ${frames(stretch).toLocaleString("en-US")} frames`}
  >
    <a href={`https://github.com/JimLundin/sm-decomp/issues/${stretch.issue}`}>
      <span className="held" style={filled(stretch)} />
      <span className="name">{stretch.name}</span>
    </a>
  </li>
);
