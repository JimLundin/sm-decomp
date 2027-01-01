import { crumbs, read, write } from "./view.ts";
import { describe, expect, it } from "@effect/vitest";

const crates = { folder: "crates/", pick: "", scale: "weighted" } as const;
const game = { folder: "crates/game/", pick: "", scale: "weighted" } as const;

describe(read, () => {
  it("reads the folder, the scale and the picked node from the hash", () => {
    expect.assertions(4);
    expect(read("")).toStrictEqual({ folder: "", pick: "", scale: "weighted" });
    expect(read("#crates/game/?scale=tokens&pick=a.rs")).toStrictEqual({
      folder: "crates/game/",
      pick: "a.rs",
      scale: "tokens",
    });
    expect(read("#crates/game")).toStrictEqual({ folder: "", pick: "", scale: "weighted" });
    expect(read("#?pick=crates")).toStrictEqual({ folder: "", pick: "crates", scale: "weighted" });
  });

  it("keeps a nonempty fragment even when returning to All code", () => {
    expect.assertions(5);
    const all = { folder: "", pick: "", scale: "weighted" };
    expect(write(all)).toBe("#all");
    expect(read(write(all))).toStrictEqual(all);
    expect(write(crates)).toBe("#crates/");
    expect(write({ folder: "crates/", pick: "game", scale: "weighted" })).toBe(
      "#crates/?pick=game",
    );
    expect(write({ folder: "", pick: "a b", scale: "tokens" })).toBe("#?scale=tokens&pick=a+b");
  });

  it("names each folder on the way to the open one", () => {
    expect.assertions(2);
    expect(crumbs({ folder: "", pick: "", scale: "weighted" })).toStrictEqual([
      { folder: "", name: "All code" },
    ]);
    expect(crumbs(game)).toStrictEqual([
      { folder: "", name: "All code" },
      { folder: "crates/", name: "crates" },
      { folder: "crates/game/", name: "game" },
    ]);
  });
});
