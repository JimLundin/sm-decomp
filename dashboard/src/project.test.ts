import { describe, expect, it } from "@effect/vitest";
import { Effect } from "effect";
import { MovieBar } from "./movie-bar.tsx";
import { createElement } from "react";
import { decodeProject } from "./project.ts";
import { renderToStaticMarkup } from "react-dom/server";

const stretches =
  '{"first":1,"held":4,"issue":7,"last":4,"name":"Boot"},{"first":5,"held":1,"issue":8,"last":8,"name":"Title"}';
const project = decodeProject(
  `{"commits":[],"frontier":[],"history":30,"movieFrames":20,"stretches":[${stretches}]}`,
);

describe(decodeProject, () => {
  it.effect("refuses a negative count", () =>
    Effect.map(
      Effect.match(
        decodeProject('{"commits":[],"frontier":[],"history":30,"movieFrames":-1,"stretches":[]}'),
        {
          onFailure: () => "refused",
          onSuccess: () => "decoded",
        },
      ),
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
