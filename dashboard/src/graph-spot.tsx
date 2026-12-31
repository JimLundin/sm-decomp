import type { ReactElement } from "react";
import type { Spot } from "./place.ts";

const room = 4;
const tone = (spot: Spot): string =>
  [spot.cyclic ? "cycle" : "plain", spot.faded ? "faded" : "", spot.picked ? "picked" : ""]
    .join(" ")
    .trim();

export const GraphSpot = ({ spot }: { readonly spot: Spot }): ReactElement => (
  <a href={spot.href} aria-label={spot.name} className={tone(spot)}>
    <circle cx={spot.left} cy={spot.top} r={spot.radius} />
    <text x={spot.left + spot.radius + room} y={spot.top} dy="0.32em">
      {spot.name}
    </text>
  </a>
);
