import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

const question = "Which input does the run borrow?";

export const BorrowedInput = ({
  input,
}: {
  readonly input: NonNullable<Replay["borrowed"]>;
}): ReactElement => (
  <details>
    <summary>{question}</summary>
    <p>{input.item}</p>
    {input.issues.map((issue) => (
      <a
        key={issue}
        href={`https://github.com/JimLundin/sm-decomp/issues/${issue}`}
      >{`Work issue #${issue}`}</a>
    ))}
  </details>
);
