import { bars, height, peak, steps, width } from "./chart.ts";
import { describe, expect, it } from "@effect/vitest";
import { CommitChart } from "./commit-chart.tsx";
import { Effect } from "effect";
import { FrontierChart } from "./frontier-chart.tsx";
import { createElement } from "react";
import { decodeProject } from "./project.ts";
import { renderToStaticMarkup } from "react-dom/server";

const reached = [
  { date: "2026-11-24", value: 100 },
  { date: "2026-11-26", value: 400 },
] as const;
const landed = [
  { date: "2026-12-01", value: 2 },
  { date: "2026-12-02", value: 8 },
  { date: "2026-12-04", value: 4 },
] as const;
const project = decodeProject(
  [
    '{"commits":[{"commits":2,"date":"2026-12-01"},{"commits":1200,"date":"2026-12-04"}]',
    '"frontier":[{"date":"2026-11-24","frame":270},{"date":"2026-11-26","frame":15196}]',
    '"history":30,"movieFrames":20,"stretches":[]}',
  ].join(","),
);
const quiet = decodeProject(
  '{"commits":[],"frontier":[],"history":30,"movieFrames":20,"stretches":[]}',
);

describe(steps, () => {
  it("steps up at each date and runs flat to the last day", () => {
    expect.assertions(3);
    expect(steps(reached, "2026-11-28")).toBe(`M0,${height}H0V112H300V0H${width}`);
    expect(steps(reached, "2026-11-26")).toBe(`M0,${height}H0V112H600V0H${width}`);
    expect(steps([], "2026-11-28")).toBe("");
  });

  it("stays on the floor when nothing was reached", () => {
    expect.assertions(2);
    expect(steps([{ date: "2026-11-24", value: 0 }], "2026-11-24")).toBe(
      `M0,${height}H0V${height}H${width}`,
    );
    expect(peak([])).toBe(0);
  });
});

describe(bars, () => {
  it("gives each day a slot by its date and a height by its share of the peak", () => {
    expect.assertions(4);
    expect(bars(landed)).toStrictEqual([
      { date: "2026-12-01", height: 38, left: 0, top: 112, value: 2, width: 148 },
      { date: "2026-12-02", height: 150, left: 150, top: 0, value: 8, width: 148 },
      { date: "2026-12-04", height: 75, left: 450, top: 75, value: 4, width: 148 },
    ]);
    expect(peak(landed)).toBe(8);
    expect(bars([])).toStrictEqual([]);
    expect(bars([{ date: "2026-12-01", value: 0 }])).toStrictEqual([
      { date: "2026-12-01", height: 0, left: 0, top: 150, value: 0, width: 598 },
    ]);
  });
});

describe(FrontierChart, () => {
  it.effect("draws the frontier to the day of the last commit", () =>
    Effect.map(project, (decoded) => {
      const markup = renderToStaticMarkup(createElement(FrontierChart, { project: decoded }));
      expect(markup).toContain('d="M0,150H0V147H120V0H600"');
      expect(markup).toContain("2026-11-24 to 2026-12-04.");
      expect(markup).toContain("now 15,196.");
    }),
  );

  it.effect("draws nothing without history", () =>
    Effect.map(quiet, (decoded) => {
      const markup = renderToStaticMarkup(createElement(FrontierChart, { project: decoded }));
      expect(markup).toContain('d=""');
      expect(markup).toContain("now 0.");
    }),
  );
});

describe("a frontier that fell back", () => {
  const fallen = decodeProject(
    [
      '{"commits":[]',
      '"frontier":[{"date":"2026-11-24","frame":100},{"date":"2026-11-26","frame":95}]',
      '"history":30,"movieFrames":20,"stretches":[]}',
    ].join(","),
  );

  it.effect("says the latest frame and keeps the peak for the scale", () =>
    Effect.map(fallen, (decoded) => {
      const markup = renderToStaticMarkup(createElement(FrontierChart, { project: decoded }));
      expect(markup).toContain("now 95.");
      expect(markup).toContain('d="M0,150H0V0H600V7H600"');
    }),
  );
});

describe(CommitChart, () => {
  it.effect("draws a bar for each day with its count", () =>
    Effect.map(project, (decoded) => {
      const markup = renderToStaticMarkup(createElement(CommitChart, { project: decoded }));
      expect(markup).toContain("<title>2026-12-01: 2 commits</title>");
      expect(markup).toContain("<title>2026-12-04: 1,200 commits</title>");
      expect(markup).toContain("Last 30 days, to 2026-12-04. Busiest day: 1,200 commits.");
    }),
  );

  it.effect("says so when no day is known", () =>
    Effect.map(quiet, (decoded) => {
      const markup = renderToStaticMarkup(createElement(CommitChart, { project: decoded }));
      expect(markup).not.toContain("<rect");
      expect(markup).toContain("Last 30 days, to now. Busiest day: 0 commits.");
    }),
  );
});

describe("the days between two dates", () => {
  it("counts across month ends, leap days and years", () => {
    expect.assertions(4);
    const spans = bars([
      { date: "2026-12-31", value: 1 },
      { date: "2027-01-01", value: 1 },
    ]);
    expect(spans.map((bar) => bar.left)).toStrictEqual([0, 300]);
    expect(steps([{ date: "2028-02-28", value: 1 }], "2028-03-01")).toBe("M0,150H0V0H600");
    expect(
      steps(
        [
          { date: "2028-02-28", value: 1 },
          { date: "2028-02-29", value: 2 },
        ],
        "2028-03-01",
      ),
    ).toBe("M0,150H0V75H300V0H600");
    expect(
      steps(
        [
          { date: "2100-02-28", value: 1 },
          { date: "2100-03-01", value: 2 },
        ],
        "2100-03-02",
      ),
    ).toBe("M0,150H0V75H300V0H600");
  });
});
