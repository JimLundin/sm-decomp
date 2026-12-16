import { describe, expect, it } from "@effect/vitest";
import { Effect } from "effect";
import { Overview } from "./overview.tsx";
import type { Schema } from "effect";
import { createElement } from "react";
import { decodeReplay } from "./replay.ts";
import { renderToStaticMarkup } from "react-dom/server";

const measurements =
  '"alone":null,"alonePercent":null,"borrowed":null,"milestone":"Test milestone","milestoneFrames":5,"movieFrames":10,"reach":null,"reachPercent":null';
const pageFor = (stop: string): Effect.Effect<string, Schema.SchemaError> =>
  decodeReplay(`{${measurements},"stop":${stop}}`).pipe(
    Effect.map((replay) => renderToStaticMarkup(createElement(Overview, { replay }))),
  );

describe(Overview, () => {
  it.effect("distinguishes missing measurements from zero credit", () =>
    Effect.map(pageFor("null"), (page) => {
      expect(page).toContain("Unmeasured");
      expect(page).toContain("No recorded stop");
      expect(page).not.toContain("0.0%");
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
