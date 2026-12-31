import { CommitChart } from "./commit-chart.tsx";
import { FrontierChart } from "./frontier-chart.tsx";
import type { Project } from "./project.ts";
import type { ReactElement } from "react";

export const Trends = ({ project }: { readonly project: Project }): ReactElement => (
  <div className="trends">
    <FrontierChart project={project} />
    <CommitChart project={project} />
  </div>
);
