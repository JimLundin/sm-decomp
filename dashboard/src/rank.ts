import type { Folded } from "./fold.ts";

const none = 0;
const one = 1;

interface Rank {
  readonly column: number;
  readonly cyclic: boolean;
  readonly knot: string;
}

type Reach = Readonly<Record<string, ReadonlyArray<string>>>;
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

const weight = (name: string, reach: Reach): number =>
  (reach[name] ?? []).length + (cyclic(name, reach) ? none : one);

const depths = (near: Reach, far: Reach): Readonly<Record<string, number>> => {
  const found = new Map<string, number>();
  const order = Object.keys(far).toSorted(
    (left, right) => weight(left, far) - weight(right, far) || left.localeCompare(right),
  );
  for (const name of order) {
    const knot = knotOf(name, far);
    const below = (near[name] ?? []).flatMap((next) =>
      knotOf(next, far) === knot ? [] : [(found.get(knotOf(next, far)) ?? none) + one],
    );
    found.set(knot, Math.max(found.get(knot) ?? none, ...below));
  }
  return Object.fromEntries(found);
};

const rank = (folded: Folded): Ranks => {
  const near = direct(folded);
  const far = closure(near);
  const deep = depths(near, far);
  const deepest = Math.max(none, ...Object.values(deep));
  return Object.fromEntries(
    folded.parts.map((part) => [
      part.name,
      {
        column: deepest - (deep[knotOf(part.name, far)] ?? none),
        cyclic: cyclic(part.name, far),
        knot: knotOf(part.name, far),
      },
    ]),
  );
};

export type { Ranks };
export { rank };
