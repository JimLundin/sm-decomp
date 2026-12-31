import type { SourceFile } from "./project.ts";

const width = 1000;
const height = 520;
const band = 18;
const gap = 1;
const none = 0;
const one = 1;
const half = 2;
const separator = "/";
const root = "crates/";

interface Box {
  readonly left: number;
  readonly top: number;
  readonly width: number;
  readonly height: number;
}
interface Part {
  readonly name: string;
  readonly files: ReadonlyArray<SourceFile>;
  readonly weight: number;
}
interface Placed {
  readonly part: Part;
  readonly box: Box;
}
interface Cell {
  readonly box: Box;
  readonly file: SourceFile;
  readonly folder: string | undefined;
  readonly heat: number;
}
interface Group {
  readonly box: Box;
  readonly name: string;
  readonly lines: number;
}
interface Layout {
  readonly cells: ReadonlyArray<Cell>;
  readonly groups: ReadonlyArray<Group>;
}
interface Crumb {
  readonly name: string;
  readonly folder: string;
}

const total = (parts: ReadonlyArray<Part>): number =>
  parts.reduce((sum, part) => sum + part.weight, none);

const part = (name: string, files: ReadonlyArray<SourceFile>): Part => ({
  files,
  name,
  weight: files.reduce((sum, file) => sum + Math.max(file.lines, one), none),
});

const heavier = (left: Part, right: Part): number => right.weight - left.weight;

const halfway = (parts: ReadonlyArray<Part>): number => {
  const target = total(parts) / half;
  const reached = parts.findIndex(
    (_part, index) => total(parts.slice(none, index + one)) >= target,
  );
  return Math.min(reached + one, parts.length - one);
};

const divide = (box: Box, share: number): readonly [Box, Box] =>
  box.width >= box.height
    ? [
        { ...box, width: box.width * share },
        { ...box, left: box.left + box.width * share, width: box.width * (one - share) },
      ]
    : [
        { ...box, height: box.height * share },
        { ...box, height: box.height * (one - share), top: box.top + box.height * share },
      ];

const split = (parts: ReadonlyArray<Part>, box: Box): ReadonlyArray<Placed> => {
  const [only] = parts;
  if (only === undefined) {
    return [];
  }
  if (parts.length === one) {
    return [{ box, part: only }];
  }
  const at = halfway(parts);
  const head = parts.slice(none, at);
  const [first, second] = divide(box, total(head) / total(parts));
  return [...split(head, first), ...split(parts.slice(at), second)];
};

const rounded = (box: Box): Box => ({
  height: Math.round(box.top + box.height) - Math.round(box.top),
  left: Math.round(box.left),
  top: Math.round(box.top),
  width: Math.round(box.left + box.width) - Math.round(box.left),
});

const inset = (box: Box): Box => ({
  ...rounded(box),
  height: Math.max(rounded(box).height - gap, none),
  width: Math.max(rounded(box).width - gap, none),
});

const below = (box: Box): Box => ({
  height: Math.max(box.height - band, none),
  left: box.left,
  top: box.top + Math.min(band, box.height),
  width: box.width,
});

const nameIn = (file: SourceFile, folder: string): string =>
  file.path.slice(folder.length).split(separator).at(none) ?? "";

const groupsOf = (files: ReadonlyArray<SourceFile>, folder: string): ReadonlyArray<Part> => {
  const inside = files.filter((file) => file.path.startsWith(folder));
  return Array.from(new Set(inside.map((file) => nameIn(file, folder))), (name) =>
    part(
      name,
      inside.filter((file) => nameIn(file, folder) === name),
    ),
  ).toSorted(heavier);
};

const single = (group: Part, folder: string): boolean =>
  group.files.some((file) => file.path === `${folder}${group.name}`);

const cellsOf = (placed: Placed, folder: string, hottest: number): ReadonlyArray<Cell> => {
  const alone = single(placed.part, folder);
  const files = placed.part.files.map((file) => part(file.path, [file])).toSorted(heavier);
  return split(files, alone ? placed.box : below(placed.box)).flatMap((leaf) =>
    leaf.part.files.map((file) => ({
      box: inset(leaf.box),
      file,
      folder: alone ? undefined : `${folder}${placed.part.name}${separator}`,
      heat: Math.sqrt(file.changes / hottest),
    })),
  );
};

const layout = (files: ReadonlyArray<SourceFile>, folder: string): Layout => {
  const placed = split(groupsOf(files, folder), { height, left: none, top: none, width });
  const hottest = Math.max(one, ...files.map((file) => file.changes));
  return {
    cells: placed.flatMap((group) => cellsOf(group, folder, hottest)),
    groups: placed.flatMap((group) =>
      single(group.part, folder)
        ? []
        : [{ box: rounded(group.box), lines: group.part.weight, name: group.part.name }],
    ),
  };
};

const crumbs = (folder: string): ReadonlyArray<Crumb> => {
  const names = folder.slice(none, -one).split(separator);
  return names.map((name, index) => ({
    folder: `${names.slice(none, index + one).join(separator)}${separator}`,
    name,
  }));
};

const opened = (hash: string): string => {
  const folder = hash.slice(one);
  return folder.startsWith(root) && folder.endsWith(separator) ? folder : root;
};

export type { Cell, Group };
export { crumbs, height, layout, opened, width };
