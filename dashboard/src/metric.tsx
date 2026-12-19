import { BorrowedInput } from "./borrowed-input.tsx";
import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

interface Measure {
  readonly title: string;
  readonly held: number | null;
  readonly total: number;
  readonly percent: string | null;
  readonly description: string;
  readonly awaiting: string;
  readonly borrowed?: Replay["borrowed"];
}
const empty = 0;

export const Metric = ({
  title,
  held,
  total,
  percent,
  description,
  awaiting,
  borrowed,
}: Measure): ReactElement => (
  <article>
    <h2>{title}</h2>
    <strong>{percent ?? "Unmeasured"}</strong>
    {held !== null && total > empty && <progress aria-label={title} value={held} max={total} />}
    <p>
      {held === null
        ? awaiting
        : `${held.toLocaleString("en-US")} of ${total.toLocaleString("en-US")} frames`}
    </p>
    <p className="caption">{description}</p>
    {borrowed && <BorrowedInput input={borrowed} />}
  </article>
);
