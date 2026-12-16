import { CurrentStop } from "./current-stop.tsx";
import { Metric } from "./metric.tsx";
import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

const progressGuide = "Replay evidence and method";
const codeGuide = "Crate responsibilities";
const game = "Super Metroid";
const separator = "/";
const report = "Replay progress";
const milestone = "Current milestone";
const reached = "Milestone reached from power-on";
const empty = 0;
const evidence = "Reviewed frame data";

export const Overview = ({ replay }: { readonly replay: Replay }): ReactElement => (
  <main>
    <header>
      <span className="sigil" aria-hidden="true" />
      {game}
      <span className="divider">{separator}</span>
      {report}
    </header>
    <section className="hero">
      <p className="label">
        {replay.reach !== null &&
        replay.milestoneFrames > empty &&
        replay.reach >= replay.milestoneFrames
          ? reached
          : milestone}
      </p>
      <h1>{replay.milestone}</h1>
    </section>
    <div className="metrics">
      <Metric
        title="Full movie replayed"
        held={replay.reach}
        total={replay.movieFrames}
        percent={replay.reachPercent}
        description="Consecutive frames from power-on, using the movie’s controller inputs."
      />
      <Metric
        title="Milestone replayed independently"
        held={replay.alone}
        total={replay.milestoneFrames}
        percent={replay.alonePercent}
        description="A run earns independent credit when it needs only controller inputs."
        borrowed={replay.borrowed}
      />
    </div>
    <CurrentStop stop={replay.stop} />
    <footer>
      <a href="https://github.com/JimLundin/sm-decomp/blob/main/scenarios/replay/movie-progress.toml">
        {evidence}
      </a>
      <a href="https://github.com/JimLundin/sm-decomp/blob/main/docs/STATUS.md#evidence-from-earlier-changes">
        {progressGuide}
      </a>
      <a href="https://github.com/JimLundin/sm-decomp/blob/main/crates/README.md">{codeGuide}</a>
    </footer>
  </main>
);
