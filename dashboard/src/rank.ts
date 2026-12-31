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

const below = (name: string, near: Reach, far: Reach, levels: Levels): ReadonlyArray<number> =>
  (near[name] ?? []).flatMap((next) =>
    knotOf(next, far) === knotOf(name, far) ? [] : [(levels[next] ?? none) + one],
  );

const deeper = (near: Reach, far: Reach, levels: Levels): Levels =>
  Object.fromEntries(
    Object.keys(far).map((name) => [
      name,
      Math.max(
        none,
        ...Object.keys(far).flatMap((other) =>
          knotOf(other, far) === knotOf(name, far) ? below(other, near, far, levels) : [],
        ),
      ),
    ]),
  );

const mark = (levels: Levels): string => Object.values(levels).join(",");

const depths = (near: Reach, far: Reach, levels: Levels): Levels => {
  const next = deeper(near, far, levels);
  return mark(next) === mark(levels) ? levels : depths(near, far, next);
};

const rank = (folded: Folded): Ranks => {
  const near = direct(folded);
  const far = closure(near);
  const deep = depths(near, far, {});
  const deepest = Math.max(none, ...Object.values(deep));
  return Object.fromEntries(
    folded.parts.map((part) => [
      part.name,
      {
        column: deepest - (deep[part.name] ?? none),
        knot: knotOf(part.name, far),
        shape: cyclic(part.name, far) ? "cycle" : "plain",
      },
    ]),
  );
};

export type { Ranks };
export { rank };
