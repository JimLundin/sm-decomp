import { CurrentStop } from "./current-stop.tsx";
import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";
import { ReplayMetrics } from "./replay-metrics.tsx";
import { RunScope } from "./run-scope.tsx";

const progressGuide = "Reviewed case outcomes";
const codeGuide = "Workspace crates";
const game = "Super Metroid";
const separator = "/";
const report = "Replay progress";
const milestone = "Current milestone";
const reached = "Frame target reached from power-on";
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
    <ReplayMetrics replay={replay} />
    <CurrentStop stop={replay.stop} />
    <RunScope replay={replay} />
    <footer>
      <a href="https://github.com/JimLundin/sm-decomp/blob/main/scenarios/replay/movie-progress.toml">
        {evidence}
      </a>
      <a href="https://github.com/JimLundin/sm-decomp/blob/main/scenarios/replay/baseline.toml">
        {progressGuide}
      </a>
      <a href="https://github.com/JimLundin/sm-decomp/tree/main/crates">{codeGuide}</a>
    </footer>
  </main>
);
