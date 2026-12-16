import { FetchHttpClient, HttpClient, HttpClientResponse } from "effect/http";
import { Effect } from "effect";
import { Overview } from "./overview.tsx";
import { createRoot } from "react-dom/client";
import { decodeReplay } from "./replay.ts";

const unavailable = "Replay measurements unavailable";
const retry = "Reload the page to try again.";

const root = createRoot(document.body);
const load = Effect.gen(function* loadReplay() {
  const response = yield* HttpClient.get(new URL("replay.json", document.baseURI));
  yield* HttpClientResponse.filterStatusOk(response);
  return yield* decodeReplay(yield* response.text);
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
      onSuccess: (replay) => {
        root.render(<Overview replay={replay} />);
      },
    }),
  ),
);
