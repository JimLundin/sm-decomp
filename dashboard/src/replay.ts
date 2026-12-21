import { Schema } from "effect";

const firstFrame = 0;
const count = Schema.Int.check(Schema.isGreaterThanOrEqualTo(firstFrame));
const borrowed = Schema.Struct({ issues: Schema.Array(count), item: Schema.String });
const stop = Schema.Struct({
  frame: count,
  issue: Schema.NullOr(count),
  reason: Schema.NullOr(Schema.String),
  status: Schema.Literals(["unsupported", "difference"]),
});
const snapshot = Schema.Struct({
  alone: Schema.NullOr(count),
  alonePercent: Schema.NullOr(Schema.String),
  borrowed: Schema.NullOr(Schema.Array(borrowed)),
  masked: Schema.NullOr(Schema.Array(Schema.String)),
  milestone: Schema.String,
  milestoneFrames: count,
  movieFrames: count,
  reach: Schema.NullOr(count),
  reachPercent: Schema.NullOr(Schema.String),
  stop: Schema.NullOr(stop),
});
export type Replay = typeof snapshot.Type;
export const decodeReplay = Schema.decodeUnknownEffect(Schema.fromJsonString(snapshot));
