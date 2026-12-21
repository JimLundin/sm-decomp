# Sound effect offers, replay evidence

Companion to [sound effect offers](../../audio/audio-sender.md). The transport's
[decode notes](audio-transport.decode.md) own the memory map and service
observations. The offer comparison counts waiting identities in queue order
and ignores unused queue slots.

| Observation | Recorded extent |
| --- | --- |
| Opening offer, permission, starting queue and progress | sender-offer/native-00 through native-18 on `chain-any-0003-DFD7`. The independently captured offer precedes the selected group's next service entry. Compare the FIFO and progress at that entry. Both offers at cut 157 and both at 183 have independent order. |
| Movement's produced cue and graphics permission | movement/soft-touchdown-57 and movement/soft-touchdown-124. The movement input provides contact and the starting body. The after-offer FIFO comes from the next Contact service entry. |
| Airborne spin end | `chain-any-0003-DFD7` cuts 29 and 81. The offered cue joins Action at the drawing limit. |
| The last place, ordered repetitions and permission reasons | The indexed constructed sender controls and the mechanism's constructed vectors. The opening native brackets are all enabled and admit every offered cue. |
| HUD item switch at the limit | `chain-0106-AD5E`, cuts 394 and 415. Six Action cues wait when the highlight moves. Both offers are rejected. See [HUD's evidence](../interface/interface-hud.decode.md#sources-per-entry). |
| Passage permission and shaft delivery | audio-sender/shaft-bursts carries the Ambient sender through ten offers. Three hall offers are suppressed. The seven shaft offers join, including the last whose particle is culled. The sender compares its independently borrowed replies separately from its initial permission and queue observations. |
| Discovery shell and cries | `any-intro-2219` cuts 1723, 1736, 1959 and 2023. The shell sound is Ambient. The three cries are Contact. |
| Warning, swish and getaway | `samus-ceres-push` has tail swish at 931, the low-energy warning at 993 and getaway sound at 1158. The alternate Ceres warning case compares the warning typewriter at its own opportunity. |
| Blackout silences | `chain-any-0011-DF45` cut 241. The save completes and one silence joins each queue. The scene's music request is compared separately. |
| Hurt restart | `samus-screw-attack` cuts 341, 410, 504, 550, 773 and 841 retain the Screw Attack cue. The [Appearance gap](../samus/samus-appearance.gaps.md#hurt-spin-restart) records the observable differences from the original. |

A recorded FIFO comparison needs the incoming queue, the observed cue and permission at
the offer and the independently observed outgoing queue. Decode recorded identity, group
and allowance independently from the production content, so a changed cue row or route
cannot alter the expectation. Use passage work and the actor turn to generate live shaft
offers. Adjacent cuts can corroborate what a single queue adds. Cross-queue order comes
from qualified observation of the producer opportunities, as at cuts 157 and 183.

The constructed vectors use authored cue names, queues, limits, states and events.
They exercise the order where both touchdown and drawing offer a spin end. The
limits also have source checks at equal occupancy, including every occupied count
up to fifteen and wrapped queue positions. The opening capture witnesses no instance
of both spin-end opportunities on one frame.

The offer-only restore vectors round-trip queued cues, delivery progress and request
lines while supplying no playable clips. A missing clip at an actual playback selection
is a separate production check using audio transport. In the opening reference, the
two same-cut pairs can each be visited as one ordered input because both offers fall
before either selected group's service. This proves the receiver's report order and
FIFOs for the captured inputs. It does not provide a combined live producer witness
for those cuts.

## A delivery interrupted by a music hold

The two held-to-ordinary Contact continuations corroborate the interrupted wait, the
two-service delay and the next ordinary clear. The retained queue and sender progress
are independent of whether the abandoned cue was played.

| Recorded row and cuts | Sender observation |
| --- | --- |
| `boss-kraid-defeated` 294 to 295 | Contact delivers a cue. The next cut begins the music hold and clears the remembered cue. The sender keeps waiting at the same phase. |
| `boss-kraid-defeated` 298 to 302 | A new Contact cue joins during the hold. The held sender leaves it in order. |
| `boss-kraid-defeated` 303 to 306 | The first ordinary service starts the two-service delay with the queue intact. The delay expires at 305. Only cut 306 claims the waiting cue for delivery. |
| `item-energy-tank` 249 to 259 | Contact crosses a hold with no cue waiting. The two-service clear delay starts at 258. One service remains on the row's final cut. |

The locked cuts corroborate the remembered cue, sender phase, remaining delay and
waiting FIFO. Compare explicit clear writes and the two stale replies in source
controls. A repeated absence write remains observable when the line already carries
absence. The constructed stale replies represent the abandoned cue and another
cue. A recorded sender-only case can compare the physical line writes where the
CPU port trace is available. Upload readiness, driver turn timing and what the
driver plays stay outside this comparison.
