import { FetchHttpClient, HttpClient, HttpClientResponse } from "effect/http";
import { Effect } from "effect";
import { Overview } from "./overview.tsx";
import { createRoot } from "react-dom/client";
import { decodeGraph } from "./graph.ts";
import { decodeProject } from "./project.ts";
import { decodeReplay } from "./replay.ts";

const unavailable = "Replay measurements unavailable";
const retry = "Reload the page to try again.";

const root = createRoot(document.body);
const read = Effect.fn(function* readDocument(name: string) {
  const response = yield* HttpClient.get(new URL(name, document.baseURI));
  yield* HttpClientResponse.filterStatusOk(response);
  return yield* response.text;
});
const load = Effect.gen(function* loadReport() {
  const replay = yield* decodeReplay(yield* read("replay.json"));
  const project = yield* decodeProject(yield* read("project.json"));
  const graph = yield* decodeGraph(yield* read("graph.json"));
  return [replay, project, graph] as const;
});
Effect.runFork(
  load.pipe(
    Effect.provide(FetchHttpClient.layer),
    Effect.match({
      onFailure: () => {
        root.render(
          <main>
            <h1>{unavailable}</h1>
            <p>{retry}</p>
          </main>,
        );
      },
      onSuccess: ([replay, project, graph]) => {
        root.render(<Overview replay={replay} project={project} graph={graph} />);
      },
    }),
  ),
);
