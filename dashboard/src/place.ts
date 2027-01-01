import type { Folded, Part, Tie } from "./fold.ts";
import type { Ranks } from "./rank.ts";
import type { View } from "./view.ts";
import { rank } from "./rank.ts";
import { write } from "./view.ts";

const none = 0;
const one = 1;
const half = 2;
const pad = 24;
const minimumWidth = 200;
const letterWidth = 8;
const rowHeight = 26;
const smallest = 3;
const growth = 8;
const thinnest = 0.6;
const thickening = 4.4;
const bulge = 20;
const reachLimit = 70;
const slope = 6;
const least = 140;

interface Spot {
  readonly href: string;
  readonly left: number;
  readonly name: string;
  readonly radius: number;
  readonly tone: string;
  readonly top: number;
}
interface Line {
  readonly curve: string;
  readonly tie: Tie;
  readonly tone: string;
  readonly width: number;
}
interface Picture {
  readonly height: number;
  readonly lines: ReadonlyArray<Line>;
  readonly spots: ReadonlyArray<Spot>;
  readonly width: number;
}
interface Frame {
  readonly columnWidth: number;
  readonly folded: Folded;
  readonly ranks: Ranks;
  readonly view: View;
}

const columnOf = (part: Part, frame: Frame): number => frame.ranks[part.name]?.column ?? none;

const tallest = (frame: Frame): number =>
  Math.max(
    one,
    ...frame.folded.parts.map(
      (part) =>
        frame.folded.parts.filter((other) => columnOf(other, frame) === columnOf(part, frame))
          .length,
    ),
  );

const heightOf = (frame: Frame): number => Math.max(least, tallest(frame) * rowHeight + pad * half);

const touches = (name: string, frame: Frame): boolean =>
  frame.view.pick === "" ||
  name === frame.view.pick ||
  frame.folded.ties.some(
    (tie) =>
      (tie.from === frame.view.pick && tie.to === name) ||
      (tie.to === frame.view.pick && tie.from === name),
  );

const stateOf = (name: string, frame: Frame): string => {
  if (frame.view.pick === name) {
    return " picked";
  }
  return touches(name, frame) ? "" : " faded";
};

const markOf = (name: string, frame: Frame): string =>
  `${frame.ranks[name]?.shape ?? "plain"}${stateOf(name, frame)}`;

const spotOf = (part: Part, frame: Frame): Spot => {
  const peers = frame.folded.parts.filter(
    (other) => columnOf(other, frame) === columnOf(part, frame),
  );
  const most = Math.max(one, ...frame.folded.parts.map((other) => other.score));
  const row = peers.indexOf(part) - (peers.length - one) / half;
  return {
    href: write({ ...frame.view, pick: frame.view.pick === part.name ? "" : part.name }),
    left: pad + columnOf(part, frame) * frame.columnWidth,
    name: part.name,
    radius: Math.round(smallest + growth * Math.sqrt(Math.max(part.score, none) / most)),
    tone: markOf(part.name, frame),
    top: Math.round(heightOf(frame) / half + row * rowHeight),
  };
};

const toneOf = (tie: Tie, frame: Frame): string => {
  if (frame.view.pick === tie.from) {
    return "out";
  }
  if (frame.view.pick === tie.to) {
    return "in";
  }
  if (frame.view.pick !== "") {
    return "faded";
  }
  return frame.ranks[tie.from]?.knot === frame.ranks[tie.to]?.knot ? "cycle" : "plain";
};

const pathOf = (from: Spot, to: Spot): string => {
  if (to.left > from.left) {
    const middle = (from.left + to.left) / half;
    return `M${from.left + from.radius},${from.top}C${middle},${from.top} ${middle},${to.top} ${to.left - to.radius},${to.top}`;
  }
  const far =
    Math.max(from.left, to.left) +
    bulge +
    Math.min(reachLimit, Math.abs(from.top - to.top) / slope);
  return `M${from.left},${from.top}C${far},${from.top} ${far},${to.top} ${to.left},${to.top}`;
};

const linesOf = (spots: ReadonlyArray<Spot>, frame: Frame): ReadonlyArray<Line> => {
  const most = Math.max(one, ...frame.folded.ties.map((tie) => tie.count));
  return frame.folded.ties.flatMap((tie) => {
    const from = spots.find((spot) => spot.name === tie.from);
    const to = spots.find((spot) => spot.name === tie.to);
    return from === undefined || to === undefined
      ? []
      : [
          {
            curve: pathOf(from, to),
            tie,
            tone: toneOf(tie, frame),
            width: thinnest + thickening * Math.sqrt(tie.count / most),
          },
        ];
  });
};

const place = (folded: Folded, view: View): Picture => {
  const longest = Math.max(none, ...folded.parts.map((part) => part.name.length));
  const columnWidth = Math.max(minimumWidth, longest * letterWidth + pad * half);
  const frame = { columnWidth, folded, ranks: rank(folded), view };
  const spots = folded.parts.map((part) => spotOf(part, frame));
  const columns = Math.max(none, ...folded.parts.map((part) => columnOf(part, frame))) + one;
  return {
    height: heightOf(frame),
    lines: linesOf(spots, frame),
    spots,
    width: columns * columnWidth + pad,
  };
};

export type { Line, Picture, Spot };
export { place };
