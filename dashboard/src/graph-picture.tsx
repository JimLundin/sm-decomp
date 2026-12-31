import { GraphLine } from "./graph-line.tsx";
import { GraphSpot } from "./graph-spot.tsx";
import type { Picture } from "./place.ts";
import type { ReactElement } from "react";

const label = "Dependencies between the parts of the open folder";

export const GraphPicture = ({ picture }: { readonly picture: Picture }): ReactElement => (
  <div className="scroll">
    <svg
      viewBox={`0 0 ${picture.width} ${picture.height}`}
      width={picture.width}
      height={picture.height}
      role="img"
      aria-label={label}
    >
      {picture.lines.map((line) => (
        <GraphLine key={`${line.tie.from} ${line.tie.to}`} line={line} />
      ))}
      {picture.spots.map((spot) => (
        <GraphSpot key={spot.name} spot={spot} />
      ))}
    </svg>
  </div>
);
