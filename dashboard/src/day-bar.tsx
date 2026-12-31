import type { Bar } from "./chart.ts";
import type { ReactElement } from "react";

export const DayBar = ({ bar }: { readonly bar: Bar }): ReactElement => (
  <rect x={bar.left} y={bar.top} width={bar.width} height={bar.height}>
    <title>{`${bar.date}: ${bar.value.toLocaleString("en-US")} commits`}</title>
  </rect>
);
