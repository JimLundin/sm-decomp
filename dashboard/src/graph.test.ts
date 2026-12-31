import { describe, expect, it } from "@effect/vitest";
import { CodeGraph } from "./code-graph.tsx";
import { Effect } from "effect";
import { GraphLine } from "./graph-line.tsx";
import { PartDetail } from "./part-detail.tsx";
import { createElement } from "react";
import { decodeGraph } from "./graph.ts";
import { fold } from "./fold.ts";
import { place } from "./place.ts";
import { renderToStaticMarkup } from "react-dom/server";

const file = (id: string, score: number, tokens: number): string =>
  `{"counts":{"code":{"tokens":${tokens}},"tests":{"tokens":1}},"id":"${id}","scores":{"weighted":${score},"tokens":${tokens}}}`;
const nodes = [
  file("crates/app/main.rs", 10, 8),
  file("crates/game/a.rs", 40, 30),
  file("crates/game/b.rs", 20, 15),
  file("crates/types/lib.rs", 90, 70),
  file("tools/run.py", 5, 4),
].join(",");
const links = [
  '{"kinds":{"call":2},"source":0,"target":1}',
  '{"kinds":{"call":1,"type":3},"source":0,"target":2}',
  '{"kinds":{"type":5},"source":1,"target":3}',
  '{"kinds":{"call":1},"source":1,"target":2}',
  '{"kinds":{"call":1},"source":2,"target":1}',
  '{"kinds":{"call":9},"source":4,"target":4}',
].join(",");
const graph = decodeGraph(
  `{"links":[${links}],"nodes":[${nodes}],"scales":{"weighted":{},"tokens":{}}}`,
);
const crates = { folder: "crates/", pick: "", scale: "weighted" };
const game = { folder: "crates/game/", pick: "", scale: "weighted" };

describe(fold, () => {
  it.effect("groups the files of the open folder under their next name", () =>
    Effect.map(graph, (decoded) => {
      expect(fold(decoded, crates).parts).toStrictEqual([
        { files: 1, folder: "crates/types/", name: "types", score: 90, tokens: 71 },
        { files: 2, folder: "crates/game/", name: "game", score: 60, tokens: 47 },
        { files: 1, folder: "crates/app/", name: "app", score: 10, tokens: 9 },
      ]);
      expect(fold(decoded, game).parts).toStrictEqual([
        { files: 1, folder: "", name: "a.rs", score: 40, tokens: 31 },
        { files: 1, folder: "", name: "b.rs", score: 20, tokens: 16 },
      ]);
      expect(
        fold(decoded, { ...crates, scale: "tokens" }).parts.map((part) => part.score),
      ).toStrictEqual([70, 45, 8]);
      expect(
        fold(decoded, { ...crates, scale: "absent" }).parts.map((part) => part.name),
      ).toStrictEqual(["app", "game", "types"]);
    }),
  );

  it.effect("adds the links between two parts and drops those inside one", () =>
    Effect.map(graph, (decoded) => {
      expect(fold(decoded, crates).ties).toStrictEqual([
        { count: 6, from: "app", kinds: { call: 3, type: 3 }, to: "game" },
        { count: 5, from: "game", kinds: { type: 5 }, to: "types" },
      ]);
      expect(fold(decoded, game).ties).toStrictEqual([
        { count: 1, from: "a.rs", kinds: { call: 1 }, to: "b.rs" },
        { count: 1, from: "b.rs", kinds: { call: 1 }, to: "a.rs" },
      ]);
      expect(fold(decoded, { ...crates, folder: "" }).ties).toStrictEqual([]);
    }),
  );
});

describe(place, () => {
  it.effect("puts what depends on others to the left of what it depends on", () =>
    Effect.map(graph, (decoded) => {
      const picture = place(fold(decoded, crates), crates);
      expect(
        picture.spots.map((spot) => [spot.name, spot.left, spot.top, spot.radius]),
      ).toStrictEqual([
        ["types", 424, 70, 11],
        ["game", 224, 70, 10],
        ["app", 24, 70, 6],
      ]);
      expect([picture.width, picture.height]).toStrictEqual([624, 140]);
      expect(picture.lines.map((line) => [line.path, line.tone, line.width])).toStrictEqual([
        ["M30,70C124,70 124,70 214,70", "plain", 5],
        ["M234,70C324,70 324,70 413,70", "plain", 0.6 + 4.4 * Math.sqrt(5 / 6)],
      ]);
      expect(picture.spots.map((spot) => spot.cyclic || spot.faded || spot.picked)).toStrictEqual([
        false,
        false,
        false,
      ]);
    }),
  );
});

describe("a cycle in the picture", () => {
  it.effect("stacks a cycle in one column and bends its lines round", () =>
    Effect.map(graph, (decoded) => {
      const picture = place(fold(decoded, game), game);
      expect(
        picture.spots.map((spot) => [spot.name, spot.left, spot.top, spot.cyclic]),
      ).toStrictEqual([
        ["a.rs", 24, 57, true],
        ["b.rs", 24, 83, true],
      ]);
      expect(picture.lines.map((line) => [line.path, line.tone])).toStrictEqual([
        [`M24,57C${44 + 26 / 6},57 ${44 + 26 / 6},83 24,83`, "cycle"],
        [`M24,83C${44 + 26 / 6},83 ${44 + 26 / 6},57 24,57`, "cycle"],
      ]);
      expect(place({ parts: [], ties: [] }, game)).toStrictEqual({
        height: 140,
        lines: [],
        spots: [],
        width: 224,
      });
    }),
  );
});

describe("a picked node in the picture", () => {
  it.effect("marks the picked node, its lines and what they do not touch", () =>
    Effect.map(graph, (decoded) => {
      const view = { ...crates, pick: "game" };
      const picture = place(fold(decoded, view), view);
      expect(picture.lines.map((line) => line.tone)).toStrictEqual(["in", "out"]);
      expect(picture.spots.map((spot) => [spot.picked, spot.faded, spot.href])).toStrictEqual([
        [false, false, "#crates/?pick=types"],
        [true, false, "#crates/"],
        [false, false, "#crates/?pick=app"],
      ]);
      const far = { ...crates, pick: "app" };
      const other = place(fold(decoded, far), far);
      expect(other.spots.map((spot) => spot.faded)).toStrictEqual([true, false, false]);
      expect(other.lines.map((line) => line.tone)).toStrictEqual(["out", "faded"]);
    }),
  );
});

describe(CodeGraph, () => {
  it.effect("draws the whole code base with its scales and no node picked", () =>
    Effect.map(graph, (decoded) => {
      const markup = renderToStaticMarkup(createElement(CodeGraph, { graph: decoded }));
      expect(markup).toContain('<a href="#" aria-current="true">weighted</a>');
      expect(markup).toContain('<a href="#?scale=tokens" aria-current="false">tokens</a>');
      expect(markup).toContain('<a href="#">All code</a>');
      expect(markup).toContain('<a href="#?pick=crates" aria-label="crates" class="plain">');
      expect(markup).toContain("Select a node to see what it depends on and what uses it.");
    }),
  );
});

describe("a picked node", () => {
  it.effect("lists what it depends on and what uses it, with a way in", () =>
    Effect.map(graph, (decoded) => {
      const view = { ...crates, pick: "game" };
      const markup = renderToStaticMarkup(
        createElement(PartDetail, { folded: fold(decoded, view), view }),
      );
      expect(markup).toContain('crates/game <a href="#crates/game/">Open</a>');
      expect(markup).toContain("weighted 60 · 47 tokens · 2 files");
      expect(markup).toContain("<h4>Depends on · 1</h4><ul><li>types · 5</li></ul>");
      expect(markup).toContain("<h4>Used by · 1</h4><ul><li>app · 6</li></ul>");
    }),
  );

  it.effect("offers no way into a file and names each kind of link", () =>
    Effect.map(graph, (decoded) => {
      const view = { ...game, pick: "a.rs" };
      const folded = fold(decoded, view);
      const markup = renderToStaticMarkup(createElement(PartDetail, { folded, view }));
      expect(markup).not.toContain("Open");
      expect(markup).toContain("crates/game/a.rs");
      const [line] = place(fold(decoded, crates), crates).lines;
      const drawn =
        line === undefined ? "" : renderToStaticMarkup(createElement(GraphLine, { line }));
      expect(drawn).toContain("<title>app depends on game: 3 call, 3 type</title>");
      expect(drawn).toContain(
        '<path class="plain" d="M30,70C124,70 124,70 214,70" stroke-width="5">',
      );
    }),
  );
});
