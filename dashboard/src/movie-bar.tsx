import type { Project } from "./project.ts";
import type { ReactElement } from "react";
import { StretchPart } from "./stretch-part.tsx";

const heading = "The any% movie";
const whole = "Whole movie replayed from power-on";
const reached = "Stretches of the current milestone";
const none = 0;

export const MovieBar = ({ project }: { readonly project: Project }): ReactElement => {
  const held = project.stretches.reduce((sum, stretch) => sum + stretch.held, none);
  return (
    <section className="movie">
      <h2>{heading}</h2>
      <progress aria-label={whole} value={held} max={project.movieFrames} />
      <p className="caption">{`Frame ${held.toLocaleString("en-US")} of ${project.movieFrames.toLocaleString("en-US")}`}</p>
      <ol aria-label={reached}>
        {project.stretches.map((stretch) => (
          <StretchPart key={stretch.name} stretch={stretch} />
        ))}
      </ol>
    </section>
  );
};
