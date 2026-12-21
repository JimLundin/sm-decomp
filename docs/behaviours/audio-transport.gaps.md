# Audio transport integration gaps

The model is specified one frame at a time and compared at each NMI cut. Production integration
waits for the inputs below.

| Model input | Engine owner or missing prerequisite |
| --- | --- |
| Cue offers, allowance and suppression | [Sound](audio-sender.md#effectjoins) resolves each cue and occasion against the imported bank. [Room work](shot-audio-order.md#roomsoundwork) orders movement, footstep, spin, warning, HUD and actor offers, including held drawings and doorway permission changes. A producer report alone cannot establish delivery or playback. See [remaining joins](audio-sender.gaps.md). |
| Whether a frame runs a sender service | Borrowed per frame, like a lag cut, until T1 owns the CPU's frame timing. Sender downtime and queue reset are not modeled. |
| Audio cadence per frame (effect turns before and after the service, music turns) | Borrowed per frame until T1 models the audio processor's clock. A record supplies it only when its APU port log carries the SPC's writes; the lean cache rows carry only the CPU side. |
| Typed resident music and effects | A3 must import checked Forever roots, phrases and saved event positions, resolved dense non-noise timbres, sample-neutral instruments and fixed echo delay. No production importer supplies these assets. |
| Loaded transport, song and effect state | The session loader must supply the admitted initial State once, including every ordered release-history entry (Action one, Ambient one, Contact two), even dormant parts. A future bridge holds the State as a plain value through the one codec. |
| Controlled repeat expiry | The indexed control covers cuts 0 through 183. Its two repeat decisions occur at 57 and 149. The indexed expiry case ends at 64, just before an external edit. A separate recording contains the sender, requests and playback state after that edit and the 119 following cuts. Reusing the earlier state first differs on `track0.repeats` at 65. The index still needs a restart from the new state to exercise the return from the finite phrase. Production makes no such edit. |

The model emits, per frame, each line's reply and its sender, staged, handled and song State.
The room carries the three queues, sender progress and request lines across restoration.
The escape shaft exercises its Ambient service with supplied replies. U1 still needs
to encode the port writes and carry the replies through playback. A later mixer consumes
the music and effects.

Fresh construction validates the two-track state/content relation, saved phrase positions,
complete ordered effect histories, pitch domains and resolved timbres. A restored State resumes
with the same validated resident content identity; it is not reinitialized or supplied with
replacement content. The harness retains one immutable Content for every saved continuation.

Effect timbres name admitted instruments. Retained effect-instrument playback output is outside
this transport boundary; a future audio backend needs its own modeled owner. Music instrument
retention is compared separately.

Native evidence admits only the two frozen opening arms. Broader cached rows are unsupported
until their independent content, cadence and loaded transport states are decoded. Decode or
admission failures are defects, not successful skips. Constructed vectors establish no native
row coverage.

The native cases preserve the independently fixed CPU cuts. At every cut they compare the group
replies (except those of an effect turn under way at the cut), the music reply, the three
request lines and the committed song and release fields. The sender's State is not compared:
the captures record no CPU memory. The 77 source-write
exclusions belong to the 13 music turns under way at a cut, listed in
[decode notes](audio-transport.decode.md#harness-note); inactive ramp configuration is
supplementary observer state, rather than admitted retained model State.

Raw per-cut release-history probes are diagnostic evidence. Original effect scratch can
already contain an unfinished turn's writes at a fixed CPU cut, so raw equality there is not the
committed-history gate. The generator retains these probes separately and decodes every
ordered history at the seed. Future native turns and every restored continuation additionally
exercise dormant history when later playback consumes it.

## Native and played inputs

Native cases supply observed CPU offers and service order. A partially completed effect turn
finishes in the next frame, so replies already published at the cut can differ. The played
shaft supplies its burst offer. The Ambient service opportunity and reply are replay inputs.
Resident SPC state, effect playback and waveform remain unproved.
