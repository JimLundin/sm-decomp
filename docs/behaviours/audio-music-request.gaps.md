# The music request: gaps

What the [mechanism spec](audio-music-request.md) could not establish, or leaves for later rows.
Each item says what is open and who closes it.

| Open | What is known | Closes it |
| --- | --- | --- |
| The rooms' music | A room asks for its set (silence, then the set, both `Usual`) when its set differs from the current set, and for its track (`After(8)`; it would name 6) when the current set and track differ from its own. The start of play sets the current track to the room's own without a request, so the track that follows her fanfare is the room's. These senders read the current set and track. | world-doors and screens-arrival, restated onto this request |
| The room load | The room loader's mechanism spec (round #1437, on its own branch) has a part that asks for the room's music; it will give `sound::MusicRequest`. | That round's rows, stated on this request |
| Other senders | Her fanfare, the elevator's and the statues' hall tracks (which every set shares), the station's explosion when time runs out (the `ceres` track at place 4 in place of `escape`; the explosion's spec does not state it), death, the ending, the demos and the bosses of Zebes ask through this request too. | Each sender's first spec |
| Services outside a pass | As a room loads, and while a message shows, the game runs the music service on frames of its own with no effect step; the arrival's twenty-frame pause is one. | The caller's (screens-arrival, the message boxes) |
| The effect sender after a hold | During a hold the effect sender also forgets the cue each of its lines last presented. How its progress resumes after the hold is not stated. | audio-transport, which does not model the hold yet |
| The hold in audio-transport | The hold is this mechanism's (`ChangesHoldTheEffects`). audio-transport treats such passes as frames without a service and does not read the hold. | audio-transport, which takes the hold from this mechanism in a later round |
| The length of a set's load | The pass that loads a set runs for many video frames; the extra frames are lag. | T1, borrowed until then |
| One set per track | The bank's rows give each track one set. The tracks every set shares (her fanfare, the elevator's and the statues' halls) break that; a track key then belongs to more than one set. | The row type, when the first shared track is stated |
| The current track as a key | The current track is kept as a bank key. In the game it is a place in whatever set is loaded, so once a track is asked while another set is loaded the two differ; only the rooms' rows reach this. | world-doors and screens-arrival, with the rooms' rows |
| Ridley's set | Ridley's fight row asks for a station track and assumes the station's set is loaded in his room. That the set is loaded there is the rooms' to establish. | The rooms' rows |
| The engine's owner | Every sender gives `sound::MusicRequest` and reads `sound::MusicReply`, but the engine does not yet hold `sound::MusicRequestState`: the reply each sender reads is the platform's, built in replay from the record's waiting requests, current set and current track. From power-on through the flight every sender is a row of this request; the first ask that is not is the room load at the station's arrival. | The next round of #1438: the engine holds the State from power-on through the flight, the reply becomes an output compared with the record, and ownership extends past the arrival once the room load's rows give this request |
| Recorded vectors | Every vector of the request itself is constructed and worked by hand. No record of the waiting requests was read for this spec; the senders' recorded vectors pin their rows. | A recorded vector per rule, taken from the record caches |
