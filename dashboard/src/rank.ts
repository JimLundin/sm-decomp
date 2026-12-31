import type { Folded } from "./fold.ts";

const none = 0;
const one = 1;

interface Rank {
  readonly column: number;
  readonly knot: string;
  readonly shape: "cycle" | "plain";
}

type Reach = Readonly<Record<string, ReadonlyArray<string>>>;
type Levels = Readonly<Record<string, number>>;
type Ranks = Readonly<Record<string, Rank>>;

const direct = (folded: Folded): Reach =>
  Object.fromEntries(
    folded.parts.map((part) => [
      part.name,
      folded.ties.flatMap((tie) => (tie.from === part.name ? [tie.to] : [])),
    ]),
  );

const wider = (reach: Reach): Reach =>
  Object.fromEntries(
    Object.keys(reach).map((name) => {
      const seen = reach[name] ?? [];
      return [name, [...new Set([...seen, ...seen.flatMap((next) => reach[next] ?? [])])]];
    }),
  );

const size = (reach: Reach): number => Object.values(reach).flat().length;

const closure = (reach: Reach): Reach => {
  const next = wider(reach);
  return size(next) === size(reach) ? reach : closure(next);
};

const cyclic = (name: string, reach: Reach): boolean => (reach[name] ?? []).includes(name);

const knotOf = (name: string, reach: Reach): string =>
  [name, ...(reach[name] ?? [])]
    .filter((other) => other === name || (reach[other] ?? []).includes(name))
    .toSorted((left, right) => left.localeCompare(right))
    .at(none) ?? name;

const knotsOf = (far: Reach): Readonly<Record<string, string>> =>
  Object.fromEntries(Object.keys(far).map((name) => [name, knotOf(name, far)]));

const between = (near: Reach, knots: Readonly<Record<string, string>>): Reach =>
  Object.fromEntries(
    [...new Set(Object.values(knots))].map((knot) => [
      knot,
      [
        ...new Set(
          Object.keys(near).flatMap((name) =>
            knots[name] === knot
              ? (near[name] ?? []).flatMap((next) =>
                  knots[next] === knot ? [] : [knots[next] ?? next],
                )
              : [],
          ),
        ),
      ],
    ]),
  );

const deeper = (steps: Reach, levels: Levels): Levels =>
  Object.fromEntries(
    Object.keys(steps).map((knot) => [
      knot,
      Math.max(none, ...(steps[knot] ?? []).map((next) => (levels[next] ?? none) + one)),
    ]),
  );

const mark = (levels: Levels): string => Object.values(levels).join(",");

const depths = (steps: Reach, levels: Levels): Levels => {
  const next = deeper(steps, levels);
  return mark(next) === mark(levels) ? levels : depths(steps, next);
};

const rank = (folded: Folded): Ranks => {
  const near = direct(folded);
  const far = closure(near);
  const knots = knotsOf(far);
  const deep = depths(between(near, knots), {});
  const deepest = Math.max(none, ...Object.values(deep));
  return Object.fromEntries(
    folded.parts.map((part) => [
      part.name,
      {
        column: deepest - (deep[knots[part.name] ?? part.name] ?? none),
        knot: knots[part.name] ?? part.name,
        shape: cyclic(part.name, far) ? "cycle" : "plain",
      },
    ]),
  );
};

export type { Ranks };
export { rank };
