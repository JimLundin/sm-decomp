import { CurrentStop } from "./current-stop.tsx";
import { Metric } from "./metric.tsx";
import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

const mark = "◈";
const game = "Super Metroid";
const separator = "/";
const report = "Replay progress";
const milestone = "Current milestone";
const evidence = "Reviewed replay data ↗";

export const Overview = ({ replay }: { readonly replay: Replay }): ReactElement => (
  <main>
    <header>
      <span className="sigil" aria-hidden="true">
        {mark}
      </span>
      {game}
      <span className="divider">{separator}</span>
      {report}
    </header>
    <section className="hero">
      <p className="label">{milestone}</p>
      <h1>{replay.milestone}</h1>
      <div className="orbit" aria-hidden="true" />
    </section>
    <div className="metrics">
      <Metric
        title="Full movie reach"
        held={replay.reach}
        total={replay.movieFrames}
        percent={replay.reachPercent}
        description="Consecutive frames reproduced from power-on."
      />
      <Metric
        title="Independent milestone"
        held={replay.alone}
        total={replay.milestoneFrames}
        percent={replay.alonePercent}
        description="Milestone frames reproduced without borrowed inputs."
        borrowed={replay.borrowed}
      />
    </div>
    <CurrentStop stop={replay.stop} />
    <footer>
      <a href="https://github.com/JimLundin/sm-decomp/blob/main/scenarios/replay/movie-progress.toml">
        {evidence}
      </a>
    </footer>
  </main>
);
