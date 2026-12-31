import { height, steps, width } from "./chart.ts";
import type { Project } from "./project.ts";
import type { ReactElement } from "react";

const heading = "Replay frontier over time";
const last = -1;
const none = 0;

export const FrontierChart = ({ project }: { readonly project: Project }): ReactElement => {
  const points = project.frontier.map((day) => ({ date: day.date, value: day.frame }));
  const [start] = points;
  const latest = points.at(last)?.value ?? none;
  const until = project.commits.at(last)?.date ?? points.at(last)?.date ?? "";
  return (
    <section className="trend">
      <h2>{heading}</h2>
      <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={heading}>
        <path d={steps(points, until)} />
      </svg>
      <p className="caption">{`${start?.date ?? ""} to ${until}. Frames replayed from power-on, now ${latest.toLocaleString("en-US")}.`}</p>
    </section>
  );
};
