import { bars, height, peak, width } from "./chart.ts";
import { DayBar } from "./day-bar.tsx";
import type { Project } from "./project.ts";
import type { ReactElement } from "react";

const heading = "Commits on main per day";
const last = -1;

export const CommitChart = ({ project }: { readonly project: Project }): ReactElement => {
  const points = project.commits.map((day) => ({ date: day.date, value: day.commits }));
  return (
    <section className="trend">
      <h2>{heading}</h2>
      <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={heading}>
        {bars(points).map((bar) => (
          <DayBar key={bar.date} bar={bar} />
        ))}
      </svg>
      <p className="caption">{`Last ${project.history} days, to ${project.commits.at(last)?.date ?? "now"}. Busiest day: ${peak(points).toLocaleString("en-US")} commits.`}</p>
    </section>
  );
};
