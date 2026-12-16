import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

const question = "What does the replay borrow?";
const explanation =
  "Independent credit begins when the run needs no recorded inputs beyond the movie’s controller inputs.";

export const BorrowedInput = ({
  input,
}: {
  readonly input: NonNullable<Replay["borrowed"]>;
}): ReactElement => (
  <details>
    <summary>{question}</summary>
    <p>{explanation}</p>
    <p>{`One borrowed input is ${input.item}.`}</p>
    {input.issues.map((issue) => (
      <a
        key={issue}
        href={`https://github.com/JimLundin/sm-decomp/issues/${issue}`}
      >{`Work issue #${issue}`}</a>
    ))}
  </details>
);
