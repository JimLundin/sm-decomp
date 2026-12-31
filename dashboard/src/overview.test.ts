import { describe, expect, it } from "@effect/vitest";
import { Effect } from "effect";
import { Overview } from "./overview.tsx";
import type { Schema } from "effect";
import { createElement } from "react";
import { decodeGraph } from "./graph.ts";
import { decodeProject } from "./project.ts";
import { decodeReplay } from "./replay.ts";
import { renderToStaticMarkup } from "react-dom/server";

const measurements =
  '"milestone":"Test milestone","milestoneFrames":5,"movieFrames":10,"reach":5,"reachPercent":"50.0%"';
const noCredit = '"alone":null,"alonePercent":null,"borrowed":null,"masked":null';
const project = decodeProject(
  '{"commits":[],"frontier":[],"history":30,"movieFrames":10,"stretches":[]}',
);
const graph = decodeGraph('{"links":[],"nodes":[],"scales":{}}');
const pageFor = (stop: string, credit = noCredit): Effect.Effect<string, Schema.SchemaError> =>
  Effect.gen(function* page() {
    const replay = yield* decodeReplay(`{${measurements},${credit},"stop":${stop}}`);
    return renderToStaticMarkup(
      createElement(Overview, { graph: yield* graph, project: yield* project, replay }),
    );
  });

describe(Overview, () => {
  it.effect("distinguishes missing measurements from zero credit", () =>
    Effect.map(pageFor("null"), (page) => {
      expect(page).toContain("Unmeasured");
      expect(page).not.toContain("Recorded inputs ·");
      expect(page).toContain("Awaiting verified evidence for the selected power-on run");
      expect(page).toContain("No recorded stop");
      expect(page).not.toContain(">0.0%<");
    }),
  );
  it.effect("shows verified zero credit and the selected run's input owner", () =>
    Effect.map(
      pageFor(
        "null",
        '"alone":0,"alonePercent":"0.0%","borrowed":[{"item":"wait","issues":[10,20]}],"masked":["haze"]',
      ),
      (page) => {
        expect(page).toContain(">0.0%<");
        expect(page).toContain("Recorded inputs · 1");
        expect(page).toContain("/issues/10");
        expect(page).toContain("/issues/20");
        expect(page).toContain("Excluded comparisons · 1");
      },
    ),
  );
  it.effect("keeps comparison limits visible for independent playback", () =>
    Effect.map(
      pageFor("null", '"alone":5,"alonePercent":"100.0%","borrowed":[],"masked":["haze"]'),
      (page) => {
        expect(page).toContain(">100.0%<");
        expect(page).toContain("haze");
        expect(page).not.toContain("Recorded inputs ·");
        expect(page).not.toContain("Unmeasured");
      },
    ),
  );
});

describe("replay progress links", () => {
  it.effect("separates frame reach from milestone acceptance", () =>
    Effect.map(pageFor("null"), (page) => {
      expect(page).toContain("Frame target reached from power-on");
      expect(page).toContain("/issues/1381");
      expect(page).toContain("/projects/1");
      expect(page).toContain("No matching replay evidence");
    }),
  );

  it.effect("links the work groups even when evidence is unavailable", () =>
    Effect.map(pageFor("null"), (page) => {
      expect(page).toContain("/issues/1631");
      expect(page).toContain("/issues/1632");
      expect(page).toContain("/issues/1633");
      expect(page).toContain("/issues/1634");
      expect(page).toContain("/issues/1652");
    }),
  );

  it.effect("identifies a comparison failure and links its work issue", () =>
    Effect.map(
      pageFor('{"frame":6,"issue":123,"reason":"camera","status":"difference"}'),
      (page) => {
        expect(page).toContain("Comparison failure");
        expect(page).toContain("camera");
        expect(page).toContain("/issues/123");
      },
    ),
  );
});
