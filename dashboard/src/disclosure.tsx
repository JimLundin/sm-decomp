import type { ReactElement } from "react";

interface Props {
  readonly title: string;
  readonly children: ReadonlyArray<Readonly<ReactElement>>;
}

export const Disclosure = ({ title, children }: Props): ReactElement => (
  <details>
    <summary>{`${title} · ${children.length}`}</summary>
    <ul>{children}</ul>
  </details>
);
