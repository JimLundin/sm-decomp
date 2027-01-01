import type { Folded } from "./fold.ts";
import type { ReactElement } from "react";
import { TieList } from "./tie-list.tsx";
import type { View } from "./view.ts";
import { write } from "./view.ts";

const hint = "Select a node to see what it depends on and what uses it.";
const open = "Open";
const none = 0;
const separate = "No dependencies between the items shown.";

interface Props {
  readonly folded: Folded;
  readonly view: View;
}

export const PartDetail = ({ folded, view }: Props): ReactElement => {
  const part = folded.parts.find((found) => found.name === view.pick);
  if (part === undefined && folded.ties.length === none) {
    return (
      <p className="caption">
        {separate}
        {folded.parts
          .filter((item) => item.folder !== "")
          .map((item) => (
            <a key={item.name} href={write({ ...view, folder: item.folder, pick: "" })}>
              {`${open} ${item.name}`}
            </a>
          ))}
      </p>
    );
  }
  if (part === undefined) {
    return <p className="caption">{hint}</p>;
  }
  return (
    <aside>
      <h3>
        {`${view.folder}${part.name} `}
        {part.folder === "" ? undefined : (
          <a href={write({ ...view, folder: part.folder, pick: "" })}>{open}</a>
        )}
      </h3>
      <p className="caption">{`${view.scale} ${Math.round(part.score).toLocaleString("en-US")} · ${part.tokens.toLocaleString("en-US")} tokens · ${part.files.toLocaleString("en-US")} files`}</p>
      <TieList folded={folded} name={part.name} side="uses" />
      <TieList folded={folded} name={part.name} side="users" />
    </aside>
  );
};
