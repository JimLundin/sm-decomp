import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

const summary = "Example of an input declared by this run";

export const BorrowedInput = ({
  input,
}: {
  readonly input: NonNullable<Replay["borrowed"]>;
}): ReactElement => (
  <details>
    <summary>{summary}</summary>
    <p>{input.item}</p>
    {input.issues.map((issue) => (
      <a
        key={issue}
        href={`https://github.com/JimLundin/sm-decomp/issues/${issue}`}
      >{`Work issue #${issue}`}</a>
    ))}
  </details>
);
