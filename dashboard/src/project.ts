import { Schema } from "effect";

const firstFrame = 0;
const count = Schema.Int.check(Schema.isGreaterThanOrEqualTo(firstFrame));
const stretch = Schema.Struct({
  first: count,
  held: count,
  issue: count,
  last: count,
  name: Schema.String,
});
const sourceFile = Schema.Struct({
  changes: count,
  lines: count,
  path: Schema.String,
  tests: Schema.Boolean,
});
const overview = Schema.Struct({
  files: Schema.Array(sourceFile),
  movieFrames: count,
  stretches: Schema.Array(stretch),
  window: count,
});
type Project = typeof overview.Type;
type Stretch = typeof stretch.Type;
type SourceFile = typeof sourceFile.Type;
const decodeProject = Schema.decodeUnknownEffect(Schema.fromJsonString(overview));

export type { Project, SourceFile, Stretch };
export { decodeProject };
