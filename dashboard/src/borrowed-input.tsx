import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

type Inputs = NonNullable<Replay["borrowed"]>;
export const BorrowedInput = ({ input }: { readonly input: Inputs[number] }): ReactElement => (
  <li>
    {input.item}
    {input.issues.map((issue) => (
      <a
        key={issue}
        href={`https://github.com/JimLundin/sm-decomp/issues/${issue}`}
      >{`#${issue}`}</a>
    ))}
  </li>
);
