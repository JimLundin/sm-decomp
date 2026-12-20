# How Samus looks, part 1: integration gaps

Where wiring [the spec](samus-appearance.md)'s model into the engine finds something that doesn't fit
(MODEL §5). Each gap names what the engine or a neighbouring model lacks and what it would take.
The integrator files them; the observer, or the neighbouring domain's observer, answers them.

## The engine wiring

The [importer](../../crates/import/src/samus/clips.rs) builds one checked program
per figure. Each position carries its picture and tile material, including a control
that can stay selected. Runtime content holds the programs, paces and tile uploads.
The importer discards raw sprite maps after projecting the body pictures.
Only the verifier uses the map from recorded frame numbers to compact steps. It
refuses an unknown pose or step, a time above 255 or a boost stage above 4.

`player::State` carries `Appearance` through play. `Ahead::of` reports the coming
end and spin turn before Movement. After the move, the appearance update sees the
movement outcome, the chosen figure, the energy after the hit and the active items.
The [picture code](../../crates/game/src/production/played/samus_picture.rs) uses
the same `BodyLook` as [tile selection](../../crates/game/src/production/played/samus.rs).
The two consumers can run at different times. A flicker can suppress drawing while
tiles are still delivered.

### Saved progress and the zero-time rest

The shared cursor changes the saved format and the mounted frames change content
identity. Start from a fresh seed. Existing checkpoints have no migration reader.
A held position can outlive the clip it came from. All 142 recorded kinds of kept
figure pairs have corresponding positions. The constructed shorter clip keeps its
progress and reports missing art when the consumer asks for an absent position.

With a forced zero on a show immediately before a rest, the original countdown
leaves 65,535. The appearance model retains zero under `C-contact-zero` and the
declared range of 0 to 255. No installed ordinary recording reaches that setup.
See [the bounded control](samus-appearance.decode.md#carried-progress).

### Neighbouring inputs

Inputs the engine reads as observed, each with its timing unproved (#1000):

- **The timed special suit colour** (`ProtectionFlicker`): the frame's special colour time
  activity, `$0A68` of the record as the frame begins, read on every played cut.
- **The suit and grapple at the hurt palette opportunity.** Played `room_inputs` supplies the
  preceding cut's completed selection `$0A74` for the pulse and reads grapple activity in
  `$0D32`. The decoder admits Power and dormant grapple. A front-end turn without a supplied
  hurt observation refuses as `HurtNeighbours`. `ordinary_room` refuses upgraded suit items.
  The original pulse chooses from the items switched on at its opportunity.
  At `chain-any-0006-E0B5` cut 610, holding the completed selection at Power while equipping
  Varia or both suits restores Varia or Gravity in the original. The scoped played proof
  holds Power and leaves the live pulse read unproved. The ordinary dry rule needs its own
  completed selection from the current opportunity. Its scoped replay retains the reviewed
  Unsupported boundary. See [the controlled pulse](samus-equipment.decode.md#hurt-palette-source).
- **Palette results in ordinary play.** `appearance::update` reports an unrecognized dry reset
  or hurt pulse directly. `PlayerReport` carries the resulting colours and sound offers only.
  A caller of `State::frame` cannot tell a pulse held for an unreadable input from a turn with
  no palette change. The played adapter supplies a readable pulse, while the completed suit
  for its dry reset remains unavailable. A live palette producer needs to distinguish these
  outcomes before the ordinary path can claim that comparison.
- **The start slowdown at the reach** (`ElevatorReachStance`): the frame's liquid input, not
  one worked out for the standing pose. It is 0 in the dry elevator room.
- **The room's air at a touchdown** (`TouchdownAtmosphere`): dry when the record has neither a
  water nor a lava surface (`$195E` and `$1962` negative), else other air, which the model
  refuses. That these surfaces are what the touchdown's clear reads is unproved.

The getaway's body is the scene's to give (the domain gap notes, "Ceres station: her body in the
getaway").

## What is left

1. **Poses outside the domain.** The model keeps a step only in the domain's poses; in another
   pose (the shinespark's, the grapple's, the x-ray scope's, knockback, the drained fall) her
   animation stands still and has no frame to draw, and a record in one doesn't decode (the
   integration register,
   "Samus's animation timing in the engine"). The engine reaches none of them: samus-movement's
   model chooses only the domain's poses, and the engine runs no other pose's writer. They come
   with the domains that own those poses (spec §7).

2. **The colour reload at an intro placement** (`PlacedStandingLeft`, out of scope). The
   original reloads her suit's colours at a placement when the pose she last took is a spin or a
   wall jump and she has the screw attack. She has no items in the intro (none on any intro
   record), so no placement reaches it, and the spec leaves it out.

## What other domains own

Each reaches the model as an input those domains give, or leaves it as an output they read. The
engine has none of them yet, so the bridge gives the input a domain would (the domain gap notes,
"Samus's
animation timing in the engine"):

- **The liquids:** the step slowdown, the start slowdown and whether she is submerged: 0, 0 and not
  submerged.
- **The sound domain:** the sounds the model asks for leave as ordered typed producer requests, and no sound waits (`BoostingLap`): every boosting lap on record had 0
  waiting.
- **The boost's readers:** the shinespark, the echoes, her glow, the blocks a boost breaks and the
  enemies she touches read the boost stage the engine now keeps; none of them reads it yet
  (the domain gap notes, "The blocks' askers the engine doesn't have yet").

## What is compared

Lockstep compares her step, the time left, the boost stage and the laps left
(`samus.animation`). `0A9A` and the super special request (`0A2C`, `0A32`) are not State: every
frame's start clears them before a rule reads them (ARCHITECTURE §11.6). item-morph-ball, a
gate row, hands over at 687, 1265, 1310 and 1312 and opens its message box at 816; its ratchet
holds as it did before the wiring.

The harness compares the 2,023 frames the harness note adds: the Ceres escape's handler, the
frames a message box opens and the frames a door starts. Left uncompared: the frames in poses
outside the domain (1,688), and the masked boost frame (terrain-quicksand 156, the shinespark's).


## Sound opportunities and bounded native admission

The spec's §9 supplies FootContact, generic SpinStarts, normal-drawing SpinEnds and
first-passage AtTheDoor. Imported contact-step content and actual ordinary Ceres movement, selection and drawing
opportunities produce ordered typed requests through `TickOutput`. No indexed case witnesses
the first-entry AtTheDoor request until the played run carries the sound queue, and the spinning
passage arms still need their callers.
WallJumpBranch's and BoostStages' sounds join the frame's one list of sounds (spec §9.1, §9.2)
without another animation update. Normal drawing during Quieting must run SpinEnds with remembered
movement and frozen animation. The first-entry passage request precedes holding sounds.

Cinematic, boss and special-colour suppression need typed owning inputs or native-seed
validated inactive capabilities; no default-false bridge admission is evidence. Charge,
retained charging resume, echo cancellation, debug and time-up are separate unsupported
engine drawing neighbours. The native M0 observations establish their absence over0..183;
production still validates seed/restoration and preserves that capability. Active restored
owners must be supplied before complete drawing work is admitted. This capability limitation
never changes the clean model's total SpinEnds rule for supplied movements.

Ceres unboosted foot contacts have no graphical slot/OAM effect. Part2 still owns boosted
dust and liquid effects; sound suppression may not drop the graphical contact opportunity.
The library3 family at157 is CeresDoorOpening, produced by the existing Ceres door owner.
Audio replies are U1;
source opportunities alone do not establish native prefix sound-State equality.


Normal drawing's kept action is appearance State (spec §9.1), separate from `Samus.previous`
pose-change history. The engine carries it with the rest of the appearance State, tells the
model which frames prepare her work, and keeps it through paused drawing that bypasses
preparation. Frozen animation alone is not a refresh guard. Production keeps only the
animation part of the appearance State today, so the kept action, the cannon delay and the
colour sequences need the whole State carried before drawing, item controls or the palette
opportunity get an owner.

The ordinary producer capability is separately admitted from independently decoded native
seed facts: no cinematic, boss, special colour, charge/resume, echo, debug, time-up or liquid
surface. The ordinary owner preserves this certificate; Session reopening checks Ceres,
equipped items, drawing and boost quantities along with the ordinary producer/actor path.
Other gameplay has no appearance opportunity admission. Audio queues and replies are not
reseeded, made ready or compared by this producer proof; U1 remains required.

Movement publishes typed `touchdown_requests`. The scoped native soft landings at cuts 57
and 124 use those requests to offer Land to Contact, independently of Appearance's contact
graphics. The timed Frame still needs the native floor and body-fit handoff at that opportunity.
CeresDoorOpening at cut 157 comes separately from the slot-one B8 run. The shared carried shot
path offers it after the actual W1 fire opportunity.

## Hurt spin restart

At count 40 with dormant grapple, the original offers the cue for the active spin pose or
the wall-jump clip's current section, with allowance 9. The model retains the equipped spin
and allowance 6. A plain wall-jump section with Screw Attack switched on gives `PlainSpin`
in the original and `ScrewAttack` in the model. With sound permitted and six to eight Samus
cues waiting, the original can append the request and the retained offer leaves the queue
as it was. The six native restarts at cuts 341, 410, 504, 550, 773 and 841 of `samus-screw-attack`
all used the Screw Attack pose with its item switched on, so they agree on the cue.
See [restart evidence](samus-equipment.decode.md#hurt-palette-source).

## Standing body during the shaft hold and fade

Part 2's bounded elevator contract specifies the body picture and reserved tile strips
in [§13](samus-appearance.md#13-her-standing-picture-on-the-elevator).
The blackout scheduler must keep this pending drawing through interruptions and publish
it with the final room work. The timer and mounted vent drawings remain their owners'
contributions to the room's object buffer. General movement pictures and special drawing
effects remain open.

## Drawing after a decrease in Health

In the scoped Ceres tail, Drawing commits its energy history from each frame's Health, but no
producer compares that history with the frame's energy for the hurt flash. The flash state,
its readers and the visible flash stay outside the production scope.

The moving played turn supplies the energy after the hit to both animation and normal
drawing. The original's normal drawing reads after periodic loss. Any periodic loss between
those opportunities that lowers whole energy distinguishes the readings. Supplying final
drawing energy separately belongs to [Health's frame order](samus-health.md#order-that-matters).

## Samus's turns in the intro rooms

Game runs her turn, health tick and shots while the fight is visible. It supplies the fight
model with flipped frame parity and writes the ring hit's protection and push. The fight
adapter prepares cannon inputs before movement and appearance, then updates the cannon
and shots after the room turn returns.

## Ceres station: her body in the getaway

From Ridley's getaway on (`chain-any-0006-E0B5` from cut 1158), game draws no ordinary body in
Ridley's room: the scene gives her body a drawing only while the station is calm and Ridley is
present. The original goes on drawing her: from cut 1159 it rewrites her art origin (`$0B04`,
`$0B06`) on 390 cuts of the row, cuts 1263-1264 among them, where her flyby shove moves it from
30 to 29. Samus-appearance draws whatever drawing has her body (§16, §17). Which drawings have it
is the scene's picture order, so the body goes back when Ridley's picture order (#1008) gives her
body a drawing in the getaway. No played comparison covers the body's slots there, so the
replay doesn't see the difference.

## Content and comparison limits

- **Samus spritemaps with a zero pointer or past the table.**
  `data::pose::spritemap` returns no map for these pointers. The original reads a pointer or
  count from neighbouring data or work RAM. No reachable vanilla animation selects one.
- **Samus's animation timing spec's defined domain.** Five waiting sounds at boost start,
  a clip end without its required pose handover, and an `again` or `branch` target or a rest
  successor that is not a shown step are outside the clean animation contract. The original may
  continue
  through neighbouring bytes. The five-sound case can occur in vanilla; see
  [the animation input domain](samus-appearance.md#15-the-inputs-domain).
