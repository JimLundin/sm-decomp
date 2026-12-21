# Touchdown publication order

[Example vectors](../../../scenarios/vectors/touchdown-order.toml)

## Header

Area crate: `play`.

Mechanisms: none

This is the publication part of a selected Movement opportunity. The completed
`player::movement::Outcome` supplies its touchdown requests to Contact and the
graphics opportunity to Appearance. The installed figure used by the next
Movement turn includes the completed pose and sprite. The completed
Movement outcome always supplies `AppearanceMoves::Moved`, including when
its graphics permission is held. The movement, sound
transport and landing atmosphere rules belong to their respective domains.

| Exchange | Receiver and type |
| --- | --- |
| Contact | `types::SoundRequest` from `player::movement::Outcome`, resolved by the sender into `sound::Offer`. Contact receives the selected `sound::frame::FrameCadence`. |
| Landing graphics | `player::appearance::AppearanceMoves` and `player::appearance::Air`, yielding `player::appearance::LandingAtmosphereCleared` when cleared |

## Entries

### TouchdownPublication

- kind: mechanic
- summary: publish the landing's Contact requests before publishing the landing graphics.
- switch: none
- Selected completed Movement → visit Contact once, preserving the generated
  request order, then visit Landing Graphics once using the completed figure
  [R-soft-57, R-soft-124, C-both].
- An empty Contact request list leaves Landing Graphics eligible. A missing
  Landing Graphics opportunity leaves Contact eligible. Eligibility is the
  receiving owner's rule [C-graphics-only, C-contact-only].
- A refused visit returns its fault and prevents later visits. State
  installation on refusal remains with the surrounding production transaction
  [C-contact-refuses, C-graphics-refuses].
- checked: oracle (R-soft-57, R-soft-124); constructed (C-both,
  C-graphics-only, C-contact-only, C-contact-refuses, C-graphics-refuses).

## Order that matters

The visits execute against one mutable context so their effects and reported
publications appear in visit order. The Contact visit takes the selected
cadence even if it has no offers. It reports zero or more ordered offers.
The sender decides queue admission. Demo suppression can leave the queue
unchanged while retaining the Contact offer in the frame report.

The Landing Graphics visit may publish zero or one clear. A graphics
refusal arrives after the Contact visit has already acted on the supplied
context. Selected production discards that candidate context on refusal.
It installs the completed figure from the current Movement result after
both visits succeed.

The schedule's port passes control to the receiver for each visit and
propagates the receiver's refusal. The receiver supplies the requests,
permissions and outputs to its own owner.

## Source references

- [Play touchdown publication](../../../crates/clean/play/src/touchdown.rs).
