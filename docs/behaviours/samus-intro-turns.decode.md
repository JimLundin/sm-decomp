# Samus's turns in the intro fight

Companion to [Samus's turns in the intro fight](samus-intro-turns.md). The
recorded-controls owner's BattleLocksOnLeft determines when the handoff occurs.
These notes cover what Samus does with it.

## Sources and mapping

| Entry | Original source and projection |
| --- | --- |
| IntroSamusCreated | $91:E00D creates her. $E013..E01E clears $0A02..0E0B bytewise, so the previous centre $0B10..0B16 and the radii $0AFE/$0B00 are zero, as are the centre $0AF6..0AFC. $E12F..E13E stores zero to the current, prior and older pose and their facing/movement words $0A1C..0A26: pose 0, standing facing the screen, movement type standing. The original writes zeros, not copies of the centre and pose; they agree with "where she is made" and "how she stands" because every creation in the intro is at (0, 0) px facing the screen. The spec takes the pose samus-movement's NewlyCreated makes (its `made` input) and the creation's centre, and C-created-left pins that it copies them. $E147 clears the selection $09D2, which is world-intro-rooms' quantity, not this domain's. $8B:8E10 skips the actor turn while $1A57 is zero, so nothing rewrites these words until the fight's room start. |
| SampleIntroBody | $90:E6FA calls $EC22 before $E700 pose input, $E70A weapons/item controls and $E833 motion and pose update. $EC25..EC39 stores x radius 5 and the entry pose's y radius from $91:B62F in $0AFE/$0B00. The locked current update $90:E713 has no radius writer. |
| RememberIntroPose | $90:E6CF..E6E1 clears prospective choices on a controlled turn. $91:8000 dispatches pose input, including the running chooser $8066. $91:EB88..EC15 resolves the animation-end, special or ordinary proposal. An admitted proposal reaches $EBF8..EC0D, which moves $0A20/$0A22 into $0A24/$0A26 and remembers the resulting pose and facing/action. A turn without a proposal exits at $EC10. The proposal words are $0A28/$0A2A/$0A2C. |
| RememberIntroPose, handoff | $91:8739..8773 explicitly remembers the standing-left placement, moving $0A20/$0A22 into $0A24/$0A26. The clip decision at $91:FB5C..FB8D is samus-appearance's PlacedStandingLeft (see [its decode](samus-appearance.decode.md)); it compares against $0A20 before this shift. |
| RememberIntroPose, room starts | The fight start at $8B:AECF..AEF2 and the discovery start at $8B:AF8F..AFB2 set the standing-left pose and shift the pose history the same way, on a cut with no actor turn ([world-intro-rooms](world-intro-rooms.decode.md) names the same ranges). |
| FinishIntroControlTurn | The handoff installs $90:E713 for future current updates. The $E6C9 call already underway still returns from $E91D through the neutral sample's ordinary pose chooser and runs $E70A. Future $E713 turns call $AECE for existing projectiles and $EB02 for transient travel and aim reset. $EB02 leaves the three prospective pose words alone. $E833 remains the later call and continues motion, animation, reactions, pose and palette. $8B:8E0D still ticks hit timers. The output's item controls: the $E6C9 path runs $E70A, so they run; the $E713 path never calls it, so they are skipped. That is samus-appearance's `ItemControls` input (`Ran` with interface-hud's answer, or `Skipped`), which game now builds from its own `controlled` flag (played/intro_rooms.rs `State::actor_turn`). The shots' update is weapons-projectiles' `UpdateMode` (`CannonAndShots`, `ShotsOnly`). |
| Scene phase at entry | The current update word $0A42 projects the turn's authority: $E6C9 under recorded control, $E713 locked. The battle handoff installs $E713 (screens-playback's BattleLocksOnLeft, phase Battle Locked). The discovery start at $8B:AF8F..AFB2 installs $E6C9 again (`any-intro-2219:1298`), and it stays through cut 2,103, across Approach and Watch. After the creation `any-intro-0568:1` holds $E8CD, neither value; no turn reads it before the fight start, which installs $E6C9. The spec reads screens-playback's `ScenePhase` instead of holding this word. Game's discovery turn (front_end/intro_discovery.rs) samples the body and runs a controlled turn in Approach and Watch, and on the release turn (`Authority::Releasing`) runs no turn of this domain's. The spec's release turn begins in Watch and runs under recorded control, as screens-playback's Order says (it completes the controlled pose decision and weapons work and skips movement and appearance), so game's wiring differs from a stated rule there. The body sample before it ($EC22) is not visible in the record, since the radii are (5, 21) across all of discovery. |
| Previous centre, room starts | Room entry at $8B:AEF5..AF04 (fight) and $8B:AFB5..AFC4 (discovery) writes the whole words $0B10/$0B14 and leaves the fractions $0B12/$0B16; world-intro-rooms' PlaceSamusInIntroRoom states the value. This domain holds $0B10..0B16 and takes the placement's value in at the start's cut. The handoff at $91:8739..8773 does not write it. The actor path bypasses the camera mirror writer $90:956E..9583. In the witnessed fight and discovery no placement or reaction rewrites $0B10..0B16 between starts. |

[Bank 90](https://patrickjohnston.org/bank/90) · [Bank 91](https://patrickjohnston.org/bank/91) · [Bank 8B](https://patrickjohnston.org/bank/8B)

The resolved choice is samus-movement's `recorded_choice` output (game reads it from the
turn's outcome in played/intro_rooms.rs `State::actor_turn`). A same-pose choice can advance
the history, so the history cannot be inferred from two poses. The inherited standing proposal
on the locked movie path resolves to the already remembered standing pose.

The recorded demo turn calls the HUD and projectile work at $90:E700 → $90:E70A before
the later movement resolver. Inside $90:DCDD, $90:DCEA advances the weapon cooldown,
$90:DCED runs HUD switching and supplies the appearance delay outcome, $90:DCF8 handles
selection-dependent weapons, and $90:DD00 advances shots.

In game's ordinary battle turn, `Battle::actor_turn` prepares cannon inputs before the room's
movement and full appearance turn. It advances the cannon and shots after the room turn returns.
The release rule below the spec's turn order applies to Discovery. Moving the wider battle
sequence out of the adapter needs its own comparison.

## Witnesses

| Vector | Cut in any-intro-2219 unless named | Observation |
| --- | --- | --- |
| R-intro-created | any-intro-0568:1, movie 569 | Her creation. Previous centre (0, 0) px with zero fractions, prior and older pose standing facing the screen, radii (0, 0). |
| R-room-after-creation | 0, movie 2,219 | The room start places standing left. The prior pose is standing left, the older pose is still the creation's facing the screen, and the radii are still (0, 0). The previous centre goes from the creation's (0, 0) px to the placement's (155, 115) px, fractions zero. The clip (step 0, 10 frames) is samus-appearance's R-place-room-start. |
| R-first-fight-turn | 1, movie 2,220 | The first turn samples radii (5, 21). Standing left is chosen again, so both remembered poses are standing left. |
| R-recoil-to-fall | 181, movie 2,400 | The left recoil gives way to falling left. The cached y radius is still 21 px. |
| R-fall-reselected | 182, movie 2,401 | The radius becomes 19 px. Falling left is selected again and replaces recoil in the older pose. |
| R-run-carries | 256, movie 2,475 | Holding Left moves Samus and advances her clip. The three proposals are absent. Running left remains current and standing left remains older. |
| R-lock-handoff | 396, movie 2,615 | `phase = "Battle"` is the phase screens-playback's step began this turn in, before BattleLocksOnLeft moved it; $0A42 is still $E6C9 through the turn and turns $E713 at its end. The handoff places the standing-left pose she already has. The last ordinary selection leaves the standing proposal. Both remembered poses are standing left. |
| R-discovery-room-start | 1,298, movie 3,517 | The discovery start places standing left over a history already standing left; both remembered poses stay standing left and the radii (5, 21) carry. The previous centre goes from (155, 115) px to the placement's (376, 147) px, fractions zero. |
| R-locked-stands | 397, movie 2,616 | The proposal and radius carry, with standing left still older. Item controls are skipped and only shots update. The clip's hold going 14 → 13 is samus-appearance's ordinary animation; no samus-appearance vector checks this locked turn (its intro vectors are R-place-room-start, R-place-handoff and R-place-discovery-start), so it is on samus-appearance's next round queue. |
| R-discovery-turn | 1,389, movie 3,608 | Approach, timeline place 91 (screens-playback's R-approach-keeps-left). Holding Left, running left is chosen: prior pose running left, older standing left, radii (5, 21). $0A42 is $E6C9, so item controls run and the cannon and shots update. |
| R-discovery-release-turn | any-intro-4323:128, movie 4,451 | Watch at entry. The pose, both remembered poses and (5, 21) px radii carry. The previous centre stays at (376, 147) px with zero fractions and the clip holds. Item controls and the cannon run on the neutral current pad. |

At `any-intro-4323:127` the three prospective-pose slots are absent and the ordinary
command is clear. At 128, $0A28 holds the running-left pose and $0A2E holds its command.
The animation and special slots stay absent. All three slots and the ordinary command carry
at 129. The ordinary proposal agrees with the movement owner's
[PadChart](samus-movement.md#padchart) running let-go row. Positive base speed entering the
release agrees with its deceleration command. The cached trace has no watch at the chooser
branch. The movement resolver does not run on the release, so the proposal is no resolved
choice for this domain. The oracle comparison belongs with the movement publication.
Compare this domain's cached radius, both pose history entries and previous centre separately.

The scoped reference imports pose radii and reads proposal presence and final pose
as movement observations. It uses the observed current-update authority at entry.
Across row cuts 1–648 the radius, pose history and previous centre match all 644
owner turns, including 393 controlled turns and 251 already locked turns. Four cuts
before actor work hold the mirrors. The previous centre remains (155, 115) px with
zero fractions. The reference plays the imported standing clip for all 252
handoff and locked turns. This checks the projections and owner opportunities. Movement's
choice and collision still need joined production proof.

Sampling the final pose first differs at movie 2,400. Always shifting history first differs at
2,475. Shifting only on a different pose first differs at 2,220, when standing is selected again.
Holding the clip across locked turns differs at 2,616; that clip is samus-appearance's. The
constructed body case gives the locked actor a carried radius different from the pose's body. It
distinguishes retention when the movie's radius holds 21 px.

The constructed handoff starts in left-facing recoil. The standing placement
records standing before the ordinary standing choice records it again. Both
history entries become standing. Skipping the placement's history write leaves
recoil as the older pose. The clip's restart is samus-appearance's
C-place-from-recoil.

C-released-turn is constructed: no recorded turn of hers begins in Off or Released ($0A42 stays
$E6C9 on every discovery cut through 2,103, after the release too), and the spec reads them as
phases that play their timeline, so the model stays total.

C-locked-choice gives a locked turn a resolved standing choice over a history of recoil and
falling. The history shifts as on any turn, which R-locked-stands cannot show since every pose
there is standing left. The 19 px body is not sampled on a locked turn.

The creation's reference ($TEMP/collab/samus-intro-turns-1064-ref/turns_reference.py, log
`reference-1064.log` beside it) plays every vector, 13 of 13. Over `any-intro-0568` cuts 1 to 1,650
(movie 569 to 2,218) the model's previous centre, both remembered poses and radii agree on 1,650 of
1,650 cuts. A do-nothing model also agrees on 1,650, because the power-on State before the creation
is zero as well. A model holding a fight's State agrees on 0. The constructed C-created-afresh
separates making these values from keeping old ones. A model that keeps the old history and radius
at the creation fails R-intro-created and C-created-afresh. A model that writes the intro's
constants at the creation instead of copying it fails C-created-left (12 of 13). At
`any-intro-2219:0` the older pose is still the creation's, which a model seeding the history with
standing left would miss.

The #1003 reference ($TEMP/collab/samus-intro-turns-1003-ref/turns_reference.py, log
`reference-1003.log` beside it) plays every vector, 16 of 16; a do-nothing model plays 2. It reads
the authority from the scene phase input. A room start that leaves the previous centre fails
R-room-after-creation and R-discovery-room-start (14 of 16). A locked turn that never shifts the
history fails C-locked-choice (15 of 16). Reading Approach and Watch as locked fails
R-discovery-turn (15 of 16), and reading Off and Released as locked fails C-released-turn (15 of
16). Over `any-intro-2219` cuts 0 to 1,650 the previous centre taken in at each start agrees on
1,651 of 1,651 cuts; a do-nothing model from the creation agrees on 0, and one keeping the fight's
placement on 1,298. Over the 806 discovery cuts 1,298 to 2,103, $0A42 is the controlled word on
all 806 (a model keeping the battle's lock would be wrong on all 806), the radii are (5, 21) on
all 806, and each of the 7 history changes moves the old pose into the older one. On every
finished cut the parity of $1A51 after the frame equals that of $05B6 after it (1,644 of 1,644):
the encounter's beat is the opposite of the finished-frame parity her turn reads, which game
supplies by flipping it.
