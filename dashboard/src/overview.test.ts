import { describe, expect, it } from "@effect/vitest";
import { Effect } from "effect";
import { Overview } from "./overview.tsx";
import type { Schema } from "effect";
import { createElement } from "react";
import { decodeReplay } from "./replay.ts";
import { renderToStaticMarkup } from "react-dom/server";

const measurements =
  '"milestone":"Test milestone","milestoneFrames":5,"movieFrames":10,"reach":5,"reachPercent":"50.0%"';
const noCredit = '"alone":null,"alonePercent":null,"borrowed":null';
const pageFor = (stop: string, credit = noCredit): Effect.Effect<string, Schema.SchemaError> =>
  decodeReplay(`{${measurements},${credit},"stop":${stop}}`).pipe(
    Effect.map((replay) => renderToStaticMarkup(createElement(Overview, { replay }))),
  );

describe(Overview, () => {
  it.effect("distinguishes missing measurements from zero credit", () =>
    Effect.map(pageFor("null"), (page) => {
      expect(page).toContain("Unmeasured");
      expect(page).toContain("Awaiting verified evidence for the selected power-on run");
      expect(page).toContain("No recorded stop");
      expect(page).not.toContain(">0.0%<");
    }),
  );
  it.effect("shows verified zero credit and the selected run's input owner", () =>
    Effect.map(
      pageFor("null", '"alone":0,"alonePercent":"0.0%","borrowed":{"item":"wait","issues":[10]}'),
      (page) => {
        expect(page).toContain(">0.0%<");
        expect(page).toContain("Example of an input declared by this run");
        expect(page).toContain("wait");
        expect(page).toContain("/issues/10");
      },
    ),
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
