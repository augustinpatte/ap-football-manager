# Squad dynamics and match psychology (DYNAMICS27): validation

*Written 17 December 2026.* Branch `apfm/main`. Start `c64204f2d2e3309606663653b0e2718877e0b129`;
first frozen model `b6d41cd2`, final model `545e3748`; protocol committed before any result
(`cb81a797`, [squad-dynamics-protocol.md](squad-dynamics-protocol.md)) and amended once, after the
holdout, for the long horizon (`70dea0b6`). World revision 11 (unchanged); save schema
v079; match engine pin `apfm-match-lab` `06d59fb1` → `ca04f05d`.

Evidence levels: **unit** (Rust or vitest), **backend** (the real Tauri command or application function
on a real or generated career), **study** (paired, seeded simulation), **browser** (headless Chrome on
the page harness, mocked IPC answering with what the backend answered for a copy of a real save),
**native** (the macOS window). **Nothing here is native evidence: the window was not operated.**

## Verdicts

| Area | Verdict | Why |
|---|---|---|
| A. ANALYTICS26 closure | **GO** | Findings fixed and tested; analysis buttons rendered in a browser |
| B. Dressing room | **GO** | Hierarchy, cohesion, partnerships, newcomers, concerns, events; sparse and bounded |
| C. Sporting consequence | **CONDITIONAL GO** | Both engines, before and at half time; modest and measured in the classic engine; goal effect not detected in the 2D engine; the model was changed once after the holdout |
| D. Persistence and interface | **CONDITIONAL GO** | Additive, old saves neutral, 12 locales; browser only, native window not operated |
| E. Acceptance | **CONDITIONAL**: seven of ten predeclared long-horizon cells pass (the table below; corrected from "eight" in GAMEPLAY28); three tenth-season cells inconclusive | Paired studies, ten-season careers |
| F. Gates and package | **GREEN, native GUI NOT VERIFIED**, one push decision open | See Gates and Package |
| Native acceptance | **NOT VERIFIED** | No native window was driven; owner checklist below |
| Public release | **NOT AUTHORISED** | Private engine licence and data rights are untouched |

## Requirements

| Requirement | Where | Evidence | Verdict |
|---|---|---|---|
| A1 one percentile definition, sample stated | `ofm_core/src/analysis/percentile.rs`, profile card | unit, command tests (449 minutes, ten peers), browser | GO |
| A2 dismissals mean the same everywhere | `domain/src/stats.rs` (`is_dismissal`, `dismissal_total`), `turn/post_match.rs` | unit | GO |
| A3 honest pass and tackle figures | coverage in `analysis/players.rs`; engine exports passes | unit, engine tests, browser | GO |
| A4 pre-match and post-match analysis buttons, accented search, focus, headings, compact tables | `OpponentReportButton`, `MatchAnalysisButton`, `slices/search_text.rs` | unit, browser | GO |
| A5 baseline frozen and criteria declared before results | protocol, mission ledger | commit order | GO, with one disclosed amendment |
| B1 influence tiers, not personalities | `dynamics/influence.rs` | unit | GO |
| B2 cohesion and partnerships from recorded matches | `dynamics/{familiarity,record,room}.rs` | unit, post-match and rollover tests | GO |
| B3 transfers, loans, a new captain, a manager leaving | `dynamics/mod.rs`, `familiarity.rs` | unit, long careers | GO |
| B4 Dressing Room destination, welcome, inbox without repeats | `DressingRoomTab.tsx`, `dynamics/{actions,notices}.rs` | unit, vitest, browser | GO |
| B5 nothing hidden about other clubs; no potential | the room is the manager's club only; comparison rules unchanged | unit | GO |
| C1 words reach classic instant, classic live and managed 2D | bridge and `application/interactions/match_effect.rs` | backend tests on real sessions | GO |
| C2 half time journaled, once, replayed | `interactive_match/mod.rs` | backend save/reload/resume tests | GO |
| C3 neutral is the old match | `with_mindset`, `skip_serializing_if`, engine factor | 0 of 1,520 mismatches; serialisation tests | GO |
| C4 atomic and idempotent | recorded under the game lock; engine command id | repeat and late-talk tests; no thread-barrier test of a talk racing a save | CONDITIONAL GO |
| C5 analysis records facts; nothing retrofitted | `analysis/match_review.rs` | unit | GO |
| D additive persistence, old saves neutral | v079, `#[serde(default)]` | upgrade and round-trip tests, two real saves from copies | GO |
| D stale reads, typed answers, 12 locales, accessibility, 960×640 | `useKeyedQuery`, services, locales | locale gates, vitest, browser | GO |
| E paired effects and non-inferiority | studies below | seeds, margins and deviations stated | CONDITIONAL GO |
| E long careers, performance, sizes | career runner | below | CONDITIONAL |

## What was built

A player carries a **mindset** into a match, from -100 to 100, neutral 0. It is the sum, held to
±100, of:

| Part | Range | From |
|---|---|---|
| Morale | ±15 | morale outside 45–80 (full at 15 and 100) |
| Cohesion | 0 to -45 | unsettled starters beyond the first (-15 each); a settled eleven earns no bonus |
| Words | +35 or -70 | how the player took the pre-match talk, or the half-time talk which replaces it; only the manager's club hears talks |

It moves decisions and composure (and teamwork in the classic engine) by at most 8 %. A neutral
player is passed to the engine exactly as before.

A player is **unsettled** when they have fewer than eight competitive appearances for the club and a
recorded arrival (transfer, loan or free signing) within 150 days, dated after the career began
keeping these records. An old save therefore starts with no newcomers.

**Influence** (leadership 40 %, teamwork 15 %, time at the club 20 %, appearances 15 %, age 10 %, plus
captaincy) sorts the squad into leaders (at most three), influential, established and newcomers.
Leaders hear a talk first and, when their reaction is one-sided, the others lean one step their way,
once. Trust is not part of influence, and nothing reads potential.

The **Dressing Room** destination shows mood, cohesion, the hierarchy, newcomers (with a one-time
welcome), serious concerns, partnerships and recent events. A weekly note reaches the inbox when
something changes; the same note is not sent twice.

Relationships are sparse: at most 200 partnerships and 30 events, for the manager's club only. No
friendships or personalities are invented.

## Where each match mode reads it

| Mode | Before the match | At half time | After the match |
|---|---|---|---|
| Classic, instant (includes every background match) | Yes, both clubs: morale and cohesion; the manager's club also its talk | No: there is no half-time stop | Talk and press move morale, which the next match reads |
| Classic, live | Yes | Yes: a talk replaces the pre-match words for the second half | as above |
| 2D (M12), managed | Yes | Yes: a journaled engine command, replayed identically after save and reload | as above |
| 2D (M12), quick simulation and viewer | Yes | No: the match is computed before it is watched | as above |
| 2D replay of a finished match | Shows what was played | No | none |
| Dormant tier (scoreline only) | No: no engine runs | No | none |

A talk says on screen whether it reaches the pitch, and its record says what it reached. A half-time
talk that arrives after play has resumed, or a second one, is refused or answered without being
applied again. Words are recorded and applied under the game lock.

**Source locations.** `ofm_core/src/dynamics/` (model, hierarchy, room, notices),
`ofm_core/src/turn/squad.rs::apply_mindsets` and `live_match_manager.rs` (bridge to both engines),
`crates/engine` (`PlayerData.mindset`, `MINDSET_SPAN`), `ofm_core/src/interactive_match/mod.rs`
(managed half-time), `application/interactions/match_effect.rs` (talk to pitch).

## Match engine change

Revision `06d59fb1` → `ca04f05d` (branch `dynamics27/mindset` of the private engine). The interface
change, described without source:

- each player's match condition accepts an optional mindset; absent and zero mean the old behaviour;
- the engine's span multiplies decisions and composure;
- a new journaled session command sets mindsets for named players, all or none;
- per-player passes are now exported (they were all zero before).

The engine has its own tests for the change (neutral identity, direction, the command and its
journal). Its repository declares itself unlicensed for distribution; the licence position for
RELEASE28 is unchanged by this mission.

## Figures corrected from ANALYTICS26

| Problem | Now |
|---|---|
| Profile and Data Hub used two percentile definitions | One: same competition, season and broad position, 450 minutes, 10 peers including the player, midrank; the profile states the sample |
| Passing was ranked although the engines count passes very differently (about 26 against 330 attempts per side) | Never ranked; a note says why |
| 2D matches exported no tackles, and they counted as zero | Sides without recorded tackles are left out of tackle figures; the match analysis says "not measured" |
| A second yellow was not a dismissal in the classic engine | One rule everywhere, including the morale penalty |
| Passes no engine recorded read "0 / 0" on the profile | Shown as absent |
| A friendly was analysed as "a competition that no longer exists" | Named a friendly |
| Latin accents kept a name from being found in search | Folded |

## Experiments

### Trials before the freeze (development seeds only)

| Trial | Model | Result |
|---|---|---|
| Protocol model | morale ±50, settled bonus +15 | Rejected: goals +0.097 [0.066, 0.127] per match, matches won by three or more +1.29 points, league-point spread +4.6 % |
| A | no settled bonus | Inconclusive on the three-goal margin share |
| **B** | no settled bonus, morale ±25 | **All metrics pass; selected** |
| C (diagnostic) | no morale part | All pass |
| Talk value, first | ±50 | Failed: a random choice was worth +0.132 |
| Talk value, second | +35 / -70 | Pass: random +0.008, apt +0.168, plain +0.102, misjudged -0.370 |

Deviations from the protocol: development study 2 was extended from 8 to 32 seeds because 8 were
inconclusive, and holdout study 2 from seeds 901–908 to 901–932, decided before reading it, with the
same margins.

### Holdout, run once on `b6d41cd2`

**Aggregate football** (generated worlds, classic engine, 32 seeds × 3 seasons, candidate minus
`c64204f2`, seed-paired, 95 % interval). All 11 judged metrics pass; 64 of 64 runs keep their
invariants.

| Metric | Baseline | Difference [95 % CI] | Margin |
|---|---|---|---|
| Goals per match | 3.149 | -0.003 [-0.036, +0.030] | ±0.10 |
| Home win share | 43.8 % | -0.04 [-0.68, +0.60] points | ±2.0 |
| Draw share | 20.5 % | +0.52 [-0.03, +1.07] points | ±2.0 |
| Won by three or more | 19.9 % | +0.18 [-0.31, +0.67] points | ±1.5 |
| Shots per match | 25.88 | -0.005 [-0.084, +0.075] | ±0.78 |
| Yellow cards per match | 2.50 | +0.007 [-0.015, +0.028] | ±0.125 |
| Dismissals per match | 0.292 | +0.002 [-0.005, +0.008] | ±0.044 |
| Injuries per match | 0.604 | +0.008 [-0.003, +0.019] | ±0.060 |
| League-point spread | 9.22 | +0.016 [-0.126, +0.158] | ±0.74 |
| Senior morale above 80 | 12.1 % | -0.17 [-0.74, +0.41] points | ±5 |
| Senior morale below 45 | 26.8 % | +0.25 [-0.22, +0.72] points | ±5 |

The probe counts the matches a world still holds at season end, 422 or 802 depending on whether a
380-match league on another calendar has been renewed by then, in both arms; the figures above are
per match.

**Direct effect, classic engine** (4,000 fixture-sides, common random numbers, one side changed):

| Arm | Goal difference per match | Win probability |
|---|---|---|
| every player +100 | +0.261 ± 0.049 | +3.7 ± 1.3 points |
| every player -100 | -0.201 ± 0.050 | -4.4 ± 1.3 points |
| talk taken well | +0.152 ± 0.037 | +2.2 ± 1.0 |
| talk taken badly (every player -50) | -0.076 ± 0.036 | -1.9 ± 1.0 |
| highest-standing starter only | +0.036 ± 0.019 | +0.5 ± 0.5 |
| lowest-standing starter only | +0.018 ± 0.015 | +0.2 ± 0.4 |
| reference: starters 25 points less fit | -0.973 ± 0.072 | -17.0 ± 1.7 |
| reference: starters +8 mental and technical | +0.867 ± 0.074 | +16.6 ± 1.8 |

Neutral identity: 0 mismatches in 1,520 fixtures. Psychology is a fraction of fitness or ability, as
intended. These arms set mindsets directly, so the later change of morale weight does not move them;
it lowers how much mindset a given morale produces.

**Direct effect, 2D engine** (600 fixture-sides): goal difference up +0.08 ± 0.18, down +0.02 ± 0.18:
**not detected** at this sample, and reported as such (the protocol forbids growing it). Shots are
detected in the expected direction (+0.65 ± 0.41 up, -0.63 ± 0.40 down). The claim for the 2D engine
is that the mindset changes what players attempt, not that a goal effect has been measured.

### After the review fixes

The freeze was then broken by two review fixes: the second-yellow morale penalty, and the rule that
an arrival before record-keeping is not a newcomer (old saves only). The three-season study was run
again on fresh seeds 933–964 with the model still at ±25: all 11 metrics passed and 64 of 64 runs
kept their invariants.

### The long horizon changed the model

Three seasons were not long enough. Over ten seasons of the imported world (the Bayern club managed
by the harness, seeds 1–8, paired against `c64204f2`) the ±25 model drifted: a weaker mind loses
more, and losing lowers morale.

| At the tenth season | ±25 (first model) | D: ±15 | E: ±25, calm band from 35 |
|---|---|---|---|
| Senior morale below 45 | +4.8 [+1.7, +7.9] points | +0.7 [-1.1, +2.5] | +2.5 [-0.7, +5.6] |
| Mean senior morale | -1.8 [-2.7, -0.9] | -0.4 [-1.2, +0.4] | -1.0 [-1.7, -0.3] |
| Won by three or more | +1.2 [+0.3, +2.0] points | +0.5 [-1.3, +2.3] | +0.8 [-0.2, +1.8] |

**D was chosen.** Under the amended criteria it is not a clean pass: matches won by three or more
(upper bound +2.3 against a margin of 1.5) and goals (±0.15 against 0.10) at the tenth season alone
were inconclusive, because one season's figure over eight seeds is noisier than the margin; both
pass as the mean of ten seasons, as do all the other criteria. The criteria were recorded in the
mission's ledger before the variants ran and committed while they ran, before any result was read.

### Confirmation of the chosen model

Run from the committed tree `545e3748`, on seeds not used to choose between the variants.

**Ten seasons, seeds 9–16** (eight seeds, paired against `c64204f2`; 16 of 16 runs kept their
invariants). Senior morale below 45 moved -1.6 points at the tenth season (95% interval -7.1 to +3.9)
and -0.9 as the mean of ten seasons (-4.4 to +2.5); morale above 80 moved -1.8 (-3.9 to +0.2) and
-0.8; mean morale +0.2 and +0.1 points. Matches won by three or more moved +0.4 points at the tenth
season (-1.8 to +2.5) and +0.5 as the mean (-0.4 to +1.5); goals per match +0.04 (-0.05 to +0.13)
and +0.02 (0.00 to +0.04); the spread of league points +0.07 and +0.04.

| Predeclared criterion | Tenth season | Mean of ten seasons |
|---|---|---|
| Senior morale below 45 (margin 5 points) | INCONCLUSIVE | PASS |
| Senior morale above 80 (margin 5 points) | PASS | PASS |
| Won by three or more (margin 1.5 points) | INCONCLUSIVE | PASS |
| Goals per match (margin 0.10) | INCONCLUSIVE | PASS |
| Spread of league points | PASS | PASS |

Seven of ten cells pass (corrected in GAMEPLAY28: the report first said eight; the table above holds seven PASS and three INCONCLUSIVE). The three inconclusive cells are one season over eight seeds: the interval is wider
than the margin although it contains zero and its point estimate is a fraction of the margin. The same
three were inconclusive on the development seeds, and no further seeds were added to resolve them.
Outside the criteria, injuries per match were higher at the tenth season by 0.028 (0.009 to 0.047;
0.59 to 0.62) and not as the mean of ten seasons (+0.005, -0.009 to +0.018); injuries are not in the
criteria and no mechanism in the model touches them, so this is recorded as an observation, not a
finding, and it is not tuned.

**Three seasons, fresh seeds 965–996** (64 of 64 runs clean): all eleven metrics pass. Goals per match
-0.019, home share +0.002, draws 0.000, won by three or more -0.004, shots -0.04, yellows +0.02,
dismissals +0.002, injuries -0.001, senior morale above 80 +0.001 and below 45 -0.002, the spread of
league points +0.21 (0.08 to 0.34, inside its margin of 0.73). The champion's points rose by 0.56 and
the bottom club's fell by 0.29 over the study; those two have no margin and are shown for sight.

## Long careers

Six careers of ten seasons each, run by the harness on copies, on the final model (`545e3748`): a copy
of the Bayern save (switched to another club mid-career), three clubs of the imported world (Real
Madrid, Lincoln, Athletic Club) and two generated worlds (seeds 23 and 57). Real Madrid and the second
generated world also ran the full delegation cycle. Each season the manager gave a talk before
matches, held the Monday meeting and welcomed newcomers, alternating apt and misjudged words.

All six exited cleanly with **0 violations** of what the runner checks at every season end: the cash
journal reconciles; no club is over 30 registration commitments; the partnership list, event list and
interaction ledger stay inside their bounds; reading the Dressing Room changes nothing in the game;
a save and reload reproduces the game, the dressing-room state and the familiarity record exactly;
and every season completes.

| Career | Senior morale <45 / >80 at season 10 | Unsettled at season 10 | Partnerships | Talks / meetings held (ten seasons) |
|---|---|---|---|---|
| Athletic Club | 24% / 15% | 5.5% | 151 | 426 / 510 |
| Bayern copy | 49% / 29% | 4.6% | 159 | 358 / 487 |
| Real Madrid | 29% / 10% | 5.8% | 145 | 539 / 510 |
| Lincoln | 17% / 16% | 6.4% | 169 | 483 / 507 |
| Generated 23 | 34% / 21% | 1.9% | 172 | 398 / 436 |
| Generated 57 | 32% / 20% | 2.8% | 144 | 404 / 437 |

No career drifted: morale shares are flat from season 4 to season 10 (the Bayern copy stayed between
49% and 53% below 45 and between 27% and 29% above 80 throughout; its squad is the largest, and many
of its seniors have little playing time, which is what the morale record already penalised). The
careers run only the final model, so they carry no paired comparison; the paired evidence is above.

## Performance and size

Measured on a copy of a Bayern save: the Dressing Room read takes a median 0.54 ms (p95 0.71 ms,
3 KB); a profile overview about 7 ms; a team meeting offer 0.16 ms. 

At the tenth season the saved game is 49 MB (generated worlds) to 174 MB (the Bayern copy), 121–133 MB
for the other imported clubs; saving takes 0.9–3.4 s and loading 0.6–2.0 s while other jobs ran. The
Dressing Room payload is 6–9 KB, the dressing-room part of the career memory 11–22 KB, and the
interaction ledger holds its 80-record cap; partnerships stay at 129–180 against a bound of 200. A season of
the harness takes 12 s (generated) to 150 s (the Bayern copy) with the room in use, none of which is
the room itself: reading it costs a median 0.2–4.1 ms (p95 1–5 ms) in a debug build.

## Persistence

Additive only. v079 adds one column (matches whose tackles were not counted). The room's state is a
new career-memory part; familiarity lives in the player's existing morale record; a talk's reach is
in its interaction record. New fields default, so an older save loads neutral: no newcomers, no
partnerships, no retrofitted history. Saving and reloading a half-time talk and resuming the match
is tested.

## Interface evidence

Browser only. Dressing Room, team meeting, pre-match, half-time and press dialogs, profile, Data Hub,
pre-match opponent report and post-match analysis, in English, French and German, light and dark, at
960×640 and 1440×900: no leaked keys or placeholders, no horizontal overflow, Escape closes each
dialog and returns focus to its button, and a 45-stop keyboard walk of the Dressing Room shows a
focus ring and a name at every stop. Long surnames are cut on the existing pre-match pitch drawing,
which this mission did not change.

Limits: the half-time dialog was captured refusing (the harness has no live half time); a successful
half-time talk has backend evidence only. Native window, screen reader and native save dialog:
**NOT VERIFIED**.

## Gates

Run on the committed tree `3f4b18b6`. Later changes: one added test (`bf015047`; the mindset tests pass, `ofm_core` clippy is clean) and this report. Every row is a
run of this mission, with its log kept.

| Gate | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --locked --workspace --all-targets -D warnings`, default and `--features mcp` | clean, both |
| Rust workspace tests, default features | 185 suites, 6,577 passed, 0 failed, 178 ignored |
| Rust workspace tests, `--features mcp` | 185 suites, 6,643 passed, 0 failed, 178 ignored |
| FM24 adapter and season harness suites, release, on a copy of the source database | 91 suites, 437 passed, 0 failed, 104 ignored; no skipped line |
| FM24 ignored (source-backed) tests | 7 suites, 16 passed, 0 failed |
| FM24 reload and imported-world calendar studies | both pass |
| Fresh revision-11 world install from the source copy | installed, 31 checks, revision 11, 7,347 history players |
| Frontend tests (`npm test`, includes the 12-locale coverage and key gates) | 449 files passed, 2 skipped; 3,921 tests passed, 10 skipped |
| `npm run build` (tsc and vite), `lint`, `format:check`, `knip`, `check:docs` | all pass (lint runs with warnings as errors; knip reports two configuration hints) |
| Real M12 replays regenerated from this tree and read by the viewer tests | managed match and viewer match: 10 of 10 each |
| Engine repository, test suite at the new commit against its parent | 64 suites: 652 passed, 2 failed; parent: 63 suites, 646 passed, the same 2 failed |
| Upgrade: a copy of each of the owner's two saves opened, played one season, saved and reloaded | 0 violations on both |
| Ten-season careers (above) | 6 of 6, 0 violations |

Two engine tests fail identically before and after this mission's engine change, to the digit: the
pinned F4.3 match digest (`ca5cbbb31a06b69b` against the pinned `91d61058e30fea73`) and a
fewer-men shot comparison (`0.16, -0.8125354504717257, 1.1325354504717258`). They are older than the
change. The first is also direct evidence of the neutral identity: the engine, given no mindset,
plays that match to the same state digest as the parent commit.

Not run, and not claimed: the display-driven MCP end-to-end suite (no display here); the replay
export of the harness career's own match was exported, but the two real-document viewer tests are
written for documents whose player ids match their roster conventions, and four of their checks
fail on it, so it is not counted as evidence (the two other documents pass). The native window is
**NOT VERIFIED**.

## Reviews

Five reviewers read the integrated diff.

| Reviewer | Outcome |
|---|---|
| Architecture | Fixed before release: old saves showing every past signing as a newcomer; an over-long weekly function; the pre-match swap not re-reading the sides; a classic half-time record claiming more than happened; a second yellow not costing morale |
| Duplication | Eight of nine findings fixed; the duplicated arrival scan is left for epic #589 |
| Accessibility | Seven findings fixed (focus, headings, status messages, container layout) |
| Internationalisation | All findings applied across the locales |
| Tests | The rules were held but the wiring into the engines was not: it could be deleted with every test green. Tests were added for each surviving mutation; the 36 mutations (32 backend, 4 frontend) now each fail a named test |
| Re-review of the morale-weight change (tests) | The four tests that hold the weight fail at 0.25 and at 0.20. The edges of the calm band were tied to the constants, so moving them survived; a test with literal edges and slopes was added and kills all three boundary mutants. Pinning the board's content every delegated day in the journey test hides board consequences from that one test, which is stated in its comment; firing has its own tests |

## Package

Built from the committed tree `bf015047` (clean for `src`, `src-tauri` and the manifests), arm64, on this
machine only; it is not distributed.

| Check | Result |
|---|---|
| Disk image | 18.7 MB, SHA-256 `8f6afc259fc5a53d848bd318987a0a65279fadfa646e7236458625a8e1c14e30`; `hdiutil verify`: checksum valid |
| Application | 35 MB, arm64, ad-hoc signature (no team identifier); `codesign --verify --deep --strict` passes on the build and on the copy inside the disk image |
| Contents | the executable, the default names and nations, the icon and the signature resources; no world database, no save and no private engine file are inside |
| Engine | the application statically links the engine at `ca04f05d` (the pin in `Cargo.toml` and `Cargo.lock` of the built commit); the commit is not embedded as text, so the pin is read from the tree that was built |
| Paths | the build remaps the home directory; no owner path appears in the binary's strings |
| World | revision 11, unchanged; a fresh install from a copy of the source database reports revision 11 |
| Isolated launch | started with an empty home directory: the window loaded, the settings and active-game commands answered, the application created its own data folder and stayed running; it was then stopped |
| Original data | the owner's two saves, the save index, the installed world and the source world database have the same SHA-256 as before the mission |

The ANALYTICS26 installer (`AP-Football-Manager_0.3.0_arm64.dmg`, 18.6 MB, in its own release folder) is
kept as the rollback. A save opened by this build is upgraded to v079 and an older build will not read
it back: copy `saves/` before the first run.

A manual native run, a screen reader, and a native save dialog were not performed: **NOT VERIFIED**.

## Open items

| Priority | Item |
|---|---|
| P1 (before any push) | The engine commit `ca04f05d` exists only in a local clone of the private engine repository. The application's `Cargo.lock` names it, so a clean checkout of this branch cannot build until the commit is pushed to the private repository, which needs the owner's decision. Nothing from the engine's source is in this repository |
| P2 (pre-existing) | A career at a club whose country has no league in the world (for example a Dutch club in the imported world) can never end its third season: the completion rule then waits for every league table, World Cup qualifying included. Found by the Ajax career; the rule is unchanged by this mission |
| P2 | The 2D engine's goal effect of mindset is not detected at 600 fixture-sides |
| P2 | A slow morale drift remains possible beyond ten seasons; three seasons of study had not shown the first one |
| P3 | A save racing a talk, and a talk on a stored match that is then discarded, are not proven by a test; the words are not re-applied |
| P3 | The arrival scan used for "unsettled" duplicates two other readers of the movement history (epic #589) |
| P3 | Figures ranked over zeros (a goalkeeper's tackles) read as the 50th percentile |

## Owner checklist (native)

1. Open a copy of your career: the Dressing Room shows your squad and no newcomers from before today.
2. Hold a team meeting, then give a pre-match talk and read what it says about the pitch.
3. Play a 2D match and give a half-time talk; save, quit, reload, finish the match.
4. Open the opponent report before a match and the match analysis after it.
5. Switch to French or German and check the Dressing Room at the smallest window.
6. Keep the ANALYTICS26 installer until this one has been played: a save opened by this build is
   upgraded to v079, so go back using your backup copy of the save.
