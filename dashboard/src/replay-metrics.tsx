import { Metric } from "./metric.tsx";
import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

export const ReplayMetrics = ({ replay }: { readonly replay: Replay }): ReactElement => (
  <div className="metrics">
    <Metric
      title="Movie replayed from power-on"
      held={replay.reach}
      total={replay.movieFrames}
      percent={replay.reachPercent}
      description="Consecutive matching frames, including runs that use recorded timing or sound replies."
      awaiting="Awaiting a reviewed power-on run"
    />
    <Metric
      title="Milestone replayed independently"
      held={replay.alone}
      total={replay.milestoneFrames}
      percent={replay.alonePercent}
      description="A run earns independent credit when it needs only controller inputs."
      awaiting="Awaiting verified evidence for the selected power-on run"
    />
  </div>
);
