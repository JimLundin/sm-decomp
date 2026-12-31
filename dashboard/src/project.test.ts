import { crumbs, height, layout, opened, width } from "./treemap.ts";
import { describe, expect, it } from "@effect/vitest";
import { CodeMap } from "./code-map.tsx";
import { Effect } from "effect";
import { MovieBar } from "./movie-bar.tsx";
import { createElement } from "react";
import { decodeProject } from "./project.ts";
import { renderToStaticMarkup } from "react-dom/server";

const files = [
  '{"changes":4,"lines":300,"path":"crates/game/src/lib.rs","tests":false}',
  '{"changes":1,"lines":100,"path":"crates/game/src/tests.rs","tests":true}',
  '{"changes":0,"lines":75,"path":"crates/app/src/main.rs","tests":false}',
  '{"changes":0,"lines":25,"path":"crates/build.rs","tests":false}',
].join(",");
const stretches =
  '{"first":1,"held":4,"issue":7,"last":4,"name":"Boot"},{"first":5,"held":1,"issue":8,"last":8,"name":"Title"}';
const project = decodeProject(
  `{"files":[${files}],"movieFrames":20,"stretches":[${stretches}],"window":7}`,
);
const crates = "crates/";
const map = Effect.map(project, (decoded) => layout(decoded.files, crates));
const cell = (path: string): Effect.Effect<unknown, unknown> =>
  Effect.map(map, (placed) => placed.cells.find((found) => found.file.path === path));

describe(decodeProject, () => {
  it.effect("refuses a negative count", () =>
    Effect.map(
      Effect.match(decodeProject('{"files":[],"movieFrames":-1,"stretches":[],"window":7}'), {
        onFailure: () => "refused",
        onSuccess: () => "decoded",
      }),
      (outcome) => {
        expect(outcome).toBe("refused");
      },
    ),
  );
});

describe(MovieBar, () => {
  const page = Effect.map(project, (decoded) =>
    renderToStaticMarkup(createElement(MovieBar, { project: decoded })),
  );
  it.effect("sums the held frames across the stretches", () =>
    Effect.map(page, (markup) => {
      expect(markup).toContain('value="5" max="20"');
      expect(markup).toContain("Frame 5 of 20");
      expect(markup).toContain("/issues/7");
      expect(markup).toContain("/issues/8");
    }),
  );
  it.effect("sizes each stretch by its frames and fills the held share", () =>
    Effect.map(page, (markup) => {
      expect(markup).toContain('title="Boot: 4 of 4 frames"');
      expect(markup).toContain('title="Title: 1 of 4 frames"');
      expect(markup).toContain("flex-grow:4");
      expect(markup).toContain("width:100%");
      expect(markup).toContain("width:25%");
    }),
  );
});

describe(layout, () => {
  it.effect("places the heaviest folder first and fills the whole map", () =>
    Effect.map(map, (placed) => {
      expect(placed.groups).toStrictEqual([
        { box: { height, left: 0, top: 0, width: 800 }, lines: 400, name: "game" },
        { box: { height: 390, left: 800, top: 0, width: 200 }, lines: 75, name: "app" },
      ]);
      expect(placed.cells.map((found) => found.file.path)).toStrictEqual([
        "crates/game/src/lib.rs",
        "crates/game/src/tests.rs",
        "crates/app/src/main.rs",
        "crates/build.rs",
      ]);
    }),
  );
});

describe("a placed file", () => {
  it.effect("splits a folder below its name along its longer side", () =>
    Effect.map(cell("crates/game/src/lib.rs"), (found) => {
      expect(found).toMatchObject({
        box: { height: 501, left: 0, top: 18, width: 599 },
        folder: "crates/game/",
        heat: 1,
      });
    }),
  );
  it.effect("shades by the square root of the share of the most commits", () =>
    Effect.map(cell("crates/game/src/tests.rs"), (found) => {
      expect(found).toMatchObject({
        box: { height: 501, left: 600, top: 18, width: 199 },
        heat: 0.5,
      });
    }),
  );
  it.effect("gives a file beside the folders its own unnamed box", () =>
    Effect.map(cell("crates/build.rs"), (found) => {
      expect(found).toMatchObject({
        box: { height: 129, left: 800, top: 390, width: 199 },
        folder: undefined,
        heat: 0,
      });
    }),
  );
});

describe("an opened folder", () => {
  it.effect("holds only its own files under their next folder", () =>
    Effect.map(project, (decoded) => {
      const placed = layout(decoded.files, "crates/game/");
      expect(placed.groups.map((group) => group.name)).toStrictEqual(["src"]);
      expect(placed.cells.map((found) => found.folder)).toStrictEqual([
        "crates/game/src/",
        "crates/game/src/",
      ]);
      expect(layout([], crates)).toStrictEqual({ cells: [], groups: [] });
    }),
  );

  it("gives an empty file a box and no shade", () => {
    expect.assertions(1);
    const first = { changes: 0, lines: 0, path: "crates/build.rs", tests: false };
    const second = { changes: 0, lines: 0, path: "crates/lib.rs", tests: false };
    const box = { height: height - 1, left: 0, top: 0, width: 499 };
    expect(layout([first, second], crates).cells).toStrictEqual([
      { box, file: first, folder: undefined, heat: 0 },
      { box: { ...box, left: 500 }, file: second, folder: undefined, heat: 0 },
    ]);
  });

  it("names each folder on the way to the open one", () => {
    expect.assertions(1);
    expect(crumbs("crates/clean/")).toStrictEqual([
      { folder: crates, name: "crates" },
      { folder: "crates/clean/", name: "clean" },
    ]);
  });

  it("opens the folder named after the hash, or the crates", () => {
    expect.assertions(4);
    expect(opened("#crates/clean/")).toBe("crates/clean/");
    expect(opened("")).toBe(crates);
    expect(opened("#crates/clean")).toBe(crates);
    expect(opened("#tools/")).toBe(crates);
  });
});

describe(CodeMap, () => {
  const page = Effect.map(project, (decoded) =>
    renderToStaticMarkup(createElement(CodeMap, { project: decoded })),
  );
  it.effect("draws every file from the crates folder with its figures", () =>
    Effect.map(page, (markup) => {
      expect(markup).toContain('<a href="#crates/">crates</a>');
      expect(markup).toContain("crates/game/src/lib.rs · 300 lines · 4 commits");
      expect(markup).toContain('<text x="4" y="13">game · 400</text>');
      expect(markup).toContain("last 7 days");
      expect(markup).toContain(`viewBox="0 0 ${width} ${height}"`);
    }),
  );
  it.effect("marks tests, shades by commits and links each folder", () =>
    Effect.map(page, (markup) => {
      expect(markup).toContain(
        '<a href="#crates/game/" aria-label="crates/game/src/lib.rs"><rect class="source" x="0" y="18"',
      );
      expect(markup).toContain('class="tests"');
      expect(markup).toContain('fill-opacity="1"');
      expect(markup).toContain('fill-opacity="0.59');
      expect(markup).toContain('<a aria-label="crates/build.rs"><rect class="source" x="800"');
    }),
  );
});
