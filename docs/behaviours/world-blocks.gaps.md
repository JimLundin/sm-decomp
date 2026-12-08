# World blocks integration gaps

The model is specified one frame at a time. Production runs the model's room start and her
motion's questions; the rows below are the inputs it lacks or stands in for.

| Model input | Engine owner or missing prerequisite |
| --- | --- |
| Another part's placement that no part takes | A room whose placements include an item's, or one no clean model runs, is typed Unsupported in the caller (`LoadFault::UnplacedPart`) until W3 and the other parts write their own cells as the room starts. It decides nothing a player sees. |
| `PlainAir` | No cached room holds one (the harness cases), so no observation tells it from `Air`. The spec's rule, air to her, rests on the original's tables alone. |
| What she meets outside the room | Above and below the room, and past its cells, the original reads earlier memory (`PastTheEdges`). No production producer supplies it: a question the model answers as outside is typed Unsupported once her movement step returns (`MotionRefusal::Outside`). |
| An item's cell | A `TouchBlock` marked `Other` that is an item's has no producer until W3 ([domains](../architecture/domains.md), W3). Her touch of it is typed Unsupported, as every touch of an answered cell is (below). A room that places an item is refused already (above). The replay case movement/W15 meets the Morph Ball's item cell at cut 817 and holds there as a boundary: W3's. W15 was the only indexed case of her wall jump (samus-movement); its wall test and reached cells at 817 are uncompared until W3 gives the item cell a producer. |
| Her touches of answered cells | What a bomb block or a touch block answers her touch (`AnswersToHerMotion`) is the blocks' step's, and no request sender hands it her touches (#1023): a touch of one is typed Unsupported once her movement step returns (`MissingTouchAnswer`). |
| The spans her motion asks about | samus-movement asks about one cell at a time, so the caller hands in each question as a span of one cell. Spans past the room's left and top edges reach production once samus-movement asks about spans (#1062). |
| The room's reactions in its content | The importer's reactions show a pattern as cells, not the spec's lines (§2), so the room's content holds none until the importer gives lines. Nothing in play steps the blocks (#1023), so no reaction is read. |
| The places at a room's start | Play builds a room's places free: clearing them as a room loads is R2's. Nothing in play steps the blocks (#1023). A played seed's places aren't decoded from the record. |
| The screens before the first room | A preset room's screens past its own keep what memory held. Before the new game's first room no production owner holds them, so the played runs read them from the record at the start's seed, their producer and timing unproved. |
