import type { Folded, Tie } from "./fold.ts";
import type { ReactElement } from "react";

const shown = 8;
const none = 0;

type Side = "uses" | "users";

interface Props {
  readonly folded: Folded;
  readonly name: string;
  readonly side: Side;
}

const near = (tie: Tie, side: Side): string => (side === "uses" ? tie.from : tie.to);
const other = (tie: Tie, side: Side): string => (side === "uses" ? tie.to : tie.from);

export const TieList = ({ folded, name, side }: Props): ReactElement => {
  const ties = folded.ties.filter((tie) => near(tie, side) === name);
  return (
    <div>
      <h4>{`${side === "uses" ? "Depends on" : "Used by"} · ${ties.length}`}</h4>
      <ul>
        {ties
          .toSorted((left, right) => right.count - left.count)
          .slice(none, shown)
          .map((tie) => (
            <li
              key={other(tie, side)}
            >{`${other(tie, side)} · ${tie.count.toLocaleString("en-US")}`}</li>
          ))}
      </ul>
    </div>
  );
};
