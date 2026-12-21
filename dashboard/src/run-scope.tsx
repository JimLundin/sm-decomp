import { BorrowedInput } from "./borrowed-input.tsx";
import { Disclosure } from "./disclosure.tsx";
import { ProjectLinks } from "./project-links.tsx";
import type { ReactElement } from "react";
import type { Replay } from "./replay.ts";

const empty = 0;
const heading = "What the run uses";
const distinction =
  "Ceres allows a declared lag schedule. The game must supply its own sound replies. Independent replay also requires the game to predict the waits.";
const unavailable = "No matching replay evidence for this revision.";

export const RunScope = ({ replay }: { readonly replay: Replay }): ReactElement => {
  const inputs = replay.borrowed?.map((input) => <BorrowedInput key={input.item} input={input} />);
  const exclusions = replay.masked?.map((item) => <li key={item}>{item}</li>);
  return (
    <section className="scope">
      <h2>{heading}</h2>
      <p>{distinction}</p>
      {replay.borrowed === null && <p className="caption">{unavailable}</p>}
      {inputs && inputs.length > empty && <Disclosure title="Recorded inputs">{inputs}</Disclosure>}
      {exclusions && exclusions.length > empty && (
        <Disclosure title="Excluded comparisons">{exclusions}</Disclosure>
      )}
      <ProjectLinks />
    </section>
  );
};
