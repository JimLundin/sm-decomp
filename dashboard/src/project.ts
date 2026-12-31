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
const reached = Schema.Struct({ date: Schema.String, frame: count });
const landed = Schema.Struct({ commits: count, date: Schema.String });
const overview = Schema.Struct({
  commits: Schema.Array(landed),
  frontier: Schema.Array(reached),
  history: count,
  movieFrames: count,
  stretches: Schema.Array(stretch),
});
type Project = typeof overview.Type;
type Stretch = typeof stretch.Type;
const decodeProject = Schema.decodeUnknownEffect(Schema.fromJsonString(overview));

export type { Project, Stretch };
export { decodeProject };
