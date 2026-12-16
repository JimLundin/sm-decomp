import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

const label = "Current stop";

const outcomes = {
  difference: "Comparison failure",
  unsupported: "Unsupported behaviour",
} as const;

export const CurrentStop = ({ stop }: { readonly stop: Replay["stop"] }): ReactElement => (
  <section className="stop">
    <p className="label">{label}</p>
    <h2>{stop === null ? "No recorded stop" : outcomes[stop.status]}</h2>
    {stop && <p className="frame">{`Frame ${stop.frame.toLocaleString("en-US")}`}</p>}
    {stop && <p>{stop.reason ?? "No further detail was recorded."}</p>}
    {stop && stop.issue !== null && (
      <a
        href={`https://github.com/JimLundin/sm-decomp/issues/${stop.issue}`}
      >{`Work issue #${stop.issue}`}</a>
    )}
  </section>
);
