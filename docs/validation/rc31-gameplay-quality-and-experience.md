# RC31: gameplay quality, experience and final acceptance

Written for: the owner, who plays the game next; and whoever has to decide whether to hand it to anyone else.

Branch `rc31-gameplay-quality` (pushed as `audit/rc31-gameplay-quality`), from the audited head
`24a82df2bf1e5baacbf1ee1822a0b61f454c6627` (RC30.1, `audit/rc30-1-signoff`). No merge, no tag, no force push.

## 0. Verdicts

| | Verdict | Why |
|---|---|---|
| **Owner's own serious playtest** | **GO** | The packaged app (hash in section 1) was driven natively through creation, day-by-day play, Auto-Save on and off, a 90-day run, Dock Quit and reload, a real free-agent signing with registration and the CSV export; no serious defect was found that is not fixed or listed in section 9. Saves are stable (every automatic save re-read from the file). Two things the owner should know before relying on it: **Dock Quit, logout and shutdown still bypass the unsaved-changes guard** (Auto-Save and the 30-second checkpoints bound the loss; they cannot be intercepted), and **the match-heavy memory figure (about 1.3 to 1.75 GB) is unchanged and not improved**. |
| **Public distribution** | **NOT READY** | Ad-hoc signed only (no Developer ID, no notarisation); remote CI has never been green on this line because `APFM_ENGINE_READ_TOKEN` is not set (0 secrets in the repository; the owner declined to set it); no visual (screenshot) acceptance exists because Screen Recording was not granted; the private engine pin and data-rights checks are those of RC30.1; three RustSec advisories are open (section 7). Nothing was published. |

What this mission changed for a player, in order of how much it matters:

1. The assistant no longer buys a player and sells him a few weeks later at a loss (Real Madrid, Total authority: a 45.5 M goalkeeper sold for 35 M a month later; the same pattern in three more cells). Fixed, with tests.
2. A long fast-forward is saved while it plays (every 30 seconds) and Auto-Save saves only when a day was actually completed. The settings text now says what is true, in 12 languages. The day recap says "Saved automatically".
3. A real deadlock between a save and the end of a watched match is gone (one lock order, proved by barrier tests that fail on the old order).
4. The Players list pager was unusable by keyboard or screen reader (four unnamed buttons).

What was **investigated and deliberately left alone**, with the reason: the loan-return place hold (a replacement policy doubled transfers and improved nothing; rejected by criteria written before the run), the exchange feature (still off), the five-zone width dial (one-way, needs a study before a constant moves), the 28 MB per-day screen payload (a rewrite).

## 1. Baseline, candidate, provenance

| item | value |
|---|---|
| Audited baseline | `24a82df2bf1e5baacbf1ee1822a0b61f454c6627` (`audit/rc30-1-signoff`); runtime of release-H `ac5e412a` |
| Candidate (source of the final package) | `6748a221db42d141f9e6bd6175a18d8154aa8e1b` |
| Private engine pin | `e950fd95548f3ffdf699891dbdc15f6b8c62d223` (unchanged; `apfm-match-lab`, branch `rc30/aggregate-tie`); no engine change in this mission |
| Save schema | v081 (unchanged); no migration |
| World for studies | FM24 rev 11 `apfm-fm24-2026.json` sha256 `fb3204e7c27db03312a5ce059d2b4be5830bb71b04b54a3ff29e10d29f73e354`; database copy `world-copy.db` sha256 `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7`; installed-world record (`fm24-install.json`) sha256 `678718d7ad4e694d8e38f041703f8e4973696b929850a3400d09c83675425e72`. None published; originals not touched; studies read the JSON and a byte-identical copy |
| Generated-world controls | Demo (generated) world for the native session; shipped 440-club generated world for `perf_baseline` |
| Hardware / toolchain | Apple M4, 16 GB, macOS 27 (Darwin 27.0.0), rustc 1.95.0, node via `npm ci` |
| Rollback artifact (kept) | `~/apfm-scratch/rc301/release-H/AP-Football-Manager_0.3.0_arm64.dmg`, sha256 `f96ce8814402748ee730fc8dd764075c564af2455b13a5d3f230c8780fe15b88` |
| **Final artifact** | `~/apfm-scratch/rc31/release-J/AP-Football-Manager_0.3.0_arm64.dmg`, sha256 `eba88777845d12d755027dbf1b1700cd0081d6991fd54c0fe5fa3a680b4b1ebd`, size `19071662` bytes, arm64, ad-hoc signed (`codesign --verify --deep --strict` ok), schema v081, built from a clean worktree of `6748a221db42d141f9e6bd6175a18d8154aa8e1b` with `--locked` dependencies; the running executable `.../release-J/stage/AP Football Manager.app/Contents/MacOS/openfootmanager` has sha256 `dfa36200371d73c0d71e9984a34a94a62f60102fb49b552dabd4038b0b20b4bf`; the window title reads `v0.3.0-nightly · 6748a22` |
| Previous packages kept | H (rollback), `release-I` (build of `0d3d6bd8`, superseded by J: J adds only the recap line) |

How the work was organised: the five workstreams are implementation, with the existing harnesses (`measure_ai_market_volume`,
`delegated_club_squad_study`, `p61_dials_both_engines`, `perf_baseline`, the native AX driver). Studies state seed, mode and scope; the
acceptance criteria of A2 were written before any candidate result and not retuned.


## 2. Workstream A: recruitment and squad construction

### 2.1 What was measured (baseline = release-H source, no market change)

Study: `season-harness/tests/measure_ai_market_volume.rs` (existing ALPHA6.1 harness, extended with `HOLDS`,
`RETURNS`), rev-11 world, the full AI world (309 AI clubs), seeds 1, 2, 3, three seasons, release build.
Log: `evidence/a2_baseline_h_none.log`; table builder `a2_table.py`. Deterministic: two runs of seed 1 gave
identical lines.

| seed / season | permanent AI-to-AI | cross-border | places held for loaned-out seniors at window open | AI club-days blocked only by those holds (per window day, clubs) | loans ended / came home off the list | AI top-18 rating before rollover | AI clubs in debt |
|---|---|---|---|---|---|---|---|
| 1 / 1 | 304 | 199 | **1,056** | 22,813 (219, 243 clubs) | 139 / 9 | 73.07 | 9 |
| 1 / 2 | 187 | 121 | 12 | 3,570 (34, 75) | 1,906 / 502 | 75.37 | 15 |
| 1 / 3 | 221 | 124 | 15 | 2,711 (26, 61) | 252 / 0 | 76.11 | 15 |
| 2 / 1-3 | 310, 193, 211 | | 1,056, 13, 25 | 22,714, 3,850, 2,614 | | 73.08, 75.41, 76.18 | 9, 14, 16 |
| 3 / 1-3 | 314, 213, 232 | | 1,056, 13, 16 | 22,971, 3,635, 2,501 | | 73.07, 75.41, 76.14 | 8, 10, 14 |

Zero invariant violations, zero clubs over the 30 limit by registration or by commitments, zero refusals at
execution, zero cash/journal mismatches, zero duplicate same-day movements in all nine seed-seasons.

**The ignored historical test is out of date, and the hold is a first-season effect.**
`the_market_reaches_its_historical_targets`, run as a diagnostic on the baseline (scoped season, seed 7):
**272** permanent AI-to-AI transfers (bar 120: met; ALPHA6.1 had recorded 63 to 90, before MARKET7), **175 of 272
(64 %)** across a border (bar under 55 %: fails). The cross-border bar is about the geography of buying and is
not touched by senior places. Test and thresholds are unchanged. The hold costs 219 club-days a window day in
season 1, because the imported FM24 world lends 1,056 seniors out, and 25 to 34 a window day afterwards. That is
an imported-data peculiarity, not a simulated failure.

### 2.2 Policy comparison for the loan-return hold (A2)

Predeclared in `evidence/a2_criteria_predeclared.md` (written before any candidate result): accept only if
invariants, floor, best-18 rating, returnees off the list, and debt all hold, with the horizon fixed at 60 days
and not retuned.

* **A (shipped)**: the parent holds a loaned-out senior's place from the day the loan begins.
* **C (candidate)**: hold it only once his loan ends within 60 days (`set_return_hold_horizon_days`, a study
  switch, default unchanged). The return rule is the existing one: he comes home registered if a place is free,
  unregistered if not.
* B (a new return plan that frees the weakest registered senior on return) was **not built**: it needs a new
  model of "the weakest senior" inside `process_loan_returns`, and C's result below shows the cost of any policy
  that makes returns arrive at full lists.

| | A (baseline) season 1 / 2 / 3, seed 1 | C season 1 / 2 / 3, seed 1 |
|---|---|---|
| permanent transfers | 304 / 187 / 221 | **646** / 190 / 249 |
| AI top-18 before rollover | 73.07 / 75.37 / 76.11 | 73.10 / 75.35 / 76.12 |
| loans ended, came home off the list | 9 / 502 / 0 | 30 / **815** / 28 |
| mean rating of those off the list | 52.8 / 63.5 / n.a. | 68.1 / 66.6 / **77.0** |
| club-days blocked only by the holds | 22,813 / 3,570 / 2,711 | 15,947 / 2,351 / 1,714 |
| AI clubs in debt | 9 / 15 / 15 | 7 / 10 / 13 |

Verdict: **rejected, policy A stays.** The mechanism works (blocked club-days fall 30 to 40 %), turnover doubles
in season 1, but the AI clubs' best-18 rating does not move (+0.02) and 57 to 62 % more returning loanees come
home off the list, including 77-rated players in season 3. That is turnover without need fulfilment, which the
brief forbids. All three seeds agree; the untouched confirmation seeds were not run because the candidate failed
the iteration set. Evidence: `a2_baseline_h_none.log`, `a2_candidate_h60.log`, `a2_decision.md`.

### 2.3 Decision loop audit (A1)

The three needs the brief asks for already exist and are formation-specific: `squad_intelligence::needs` reads
the club's own formation slot by slot and returns **Starter**, **Cover** and **Succession** needs in expected
rating points (`needs_report` exposes the totals for studies). Succession and returning loanees are read through
`horizon`/`plan`. Per the brief, no rewrite of a feature that already exists. What the funnel says about why a
club does not buy (baseline, seed 1, pair evaluations over the whole season; they count candidate pairs, not
purchases):

| outcome of the buyer's evaluation | season 1 | season 2 | season 3 |
|---|---|---|---|
| buyer turns | 4,784 | 6,240 | 7,094 |
| found nothing worth buying | 3,226 | 5,618 | 6,595 |
| list full when a target was found | 22,117 | 12,973 | 4,607 |
| blocked by the spending cap | 638,145 | 300,985 | 291,970 |
| no case for the player (does not improve the side) | 3.15 M | 6.75 M | 7.82 M |
| no interest from the player/seller | 3.28 M | 7.32 M | 6.97 M |
| price refused | 550 k | 1.09 M | 1.20 M |
| spending guard | 57 k | 717 k | 1.32 M |
| books (wage/cash) | 136 k | 166 k | 84 k |
| deals completed | 238 | 187 | 219 |

So in this world a club with money and a weak XI mostly meets "no case" or "no interest", not a place or a
budget; senior places matter in season 1 only. Gross volume (completed deals) and useful recruitment are now
separate in the study output (`ROOM_CASE`: swaps whose signing would start, rating points added to the side).

### 2.4 Archetypes and delegation signatures (A3)

`delegated_club_squad_study`, seed 1, 365 days, rev-11 world, Total authority, buying stance Manual / Balanced
/ Ambitious / Economical. Clubs: Real Madrid (elite), Burnley (promoted/mid-table), Sheffield Wednesday
(lower budget), Getafe (selling/mid club). Substitution: **Ajax is not a playable club in this world**
(`be.error.clubNotPlayable`), so Getafe stands in for the development/selling club; no club in the playable
set is loan-heavy enough to serve as a separate loan-heavy archetype, so that archetype is covered by the A2
tables (first-season holds), not a single club. One seed only: XI differences of about 0.1 are noise.

Baseline (first-eleven rating at start to end; net transfer spend; same-player bought-then-sold in the year):

| club / stance | XI start to end | net spend M | bought and sold again |
|---|---|---|---|
| Real Madrid manual | 90.09 to 90.09 | 0 | 0 |
| Real Madrid balanced | 90.09 to 90.36 | 44.3 | **2** (Chevalier, Blanco) |
| Real Madrid ambitious | 90.09 to 90.55 | 40.1 | **2** (Del Castillo, Saelemaekers) |
| Real Madrid economical | 90.09 to 90.18 | -1.4 | 0 |
| Burnley manual / balanced / ambitious / economical | 78.18 to 78.64 / 79.00 / 78.91 / 79.09 | 0 / -7.1 / -6.3 / -8.1 | 0 |
| Sheffield Wed manual / balanced / ambitious / economical | 72.64 to 73.73 / 74.09 / 74.09 / 73.82 | 0 / -0.5 / -0.5 / -0.8 | 0 (one name collision, not a loop) |
| Getafe manual / balanced / ambitious / economical | 79.18 to 79.73 / 80.45 / 80.27 / 80.00 | 0 / 15.0 / 20.3 / 3.9 | 2 / 0 / 2 |

The stances leave distinct decision signatures in the history (Burnley: ambitious accepts 22 sale offers and sets
tactics 11 times, balanced and economical 9 and 3; Sheffield Wednesday's ambitious equals balanced because the
budget binds). At Burnley the ambitious assistant's XI (78.91) did **not** beat economical (79.09) under the same
books, so no improvement is claimed for the ambitious stance.

**Defect found and fixed: the assistant sold on, at a loss, what it had just bought.** At Real Madrid (balanced)
goalkeeper Chevalier was bought from PSG for 45.5 M on 19 July and sold to Barcelona for 35 M on 20 August "to
fund" the side; midfielder Saelemaekers (ambitious) was bought for 43.85 M and sold for 30.33 M two weeks later;
Del Castillo was bought for 7.25 M and sold for 4.73 M three days later. The sale test (`delegation_offers::judge`,
`delegation_listing::may_list`) judged the player by what the money could buy and what the side would lose, and never
by what the club had just paid.

Fix: a player the club signed by transfer within 180 days is not sold, and not listed, for less than the club
paid (`paid_for_recently`; new log key `delegation.log.offerRecentSigning` in 12 locales). A sale at or above the
fee, an older signing and a transfer into another club are judged as before.
Tests (red then green, plus a mutation control on the listing guard):
`delegation_recent_signing_tests` (5). After, same seed and stances:

| club / stance | XI start to end (before to after) | net spend M (before to after) | bought and sold again |
|---|---|---|---|
| Real Madrid balanced | 90.36 to 90.45 | 44.3 to **13.5** | 2 to **0** |
| Real Madrid ambitious | 90.55 to 90.45 | 40.1 to 40.9 | 2 to **0** |
| Getafe balanced | 80.45 to 80.36 | 15.0 to 13.9 | 2 to **0** |

Real Madrid balanced ends with 122 M cash instead of 91 M, with a first eleven that is no worse. Single seed, so
the XI changes (+0.09, -0.10, -0.09) are inside noise; the loss-making flips are gone in all three cells.

Not done, stated plainly: the six red/green scenarios of the brief that this change does not touch (the 29/30
loan-return room plan, the elite CB gap, the funding of a starter at a poor club, the succession plan,
injuries/suspensions, the transfer-state graph after reload) were not re-implemented: the existing suites cover
registration, delegation, room-making and reload (`registration`, `room_making_tests`, `delegation_scenarios`,
`fm24_reload`) and pass; no new weakness in them was demonstrated. `EXCHANGE_ENABLED` stays `false` (asserted by
`delegation_replacement_tests`).

## 3. Workstream B: tactical and managerial depth

### 3.1 Control map (UI to authoritative state to both engines)

All nine dials are stored in `TacticsPhaseSettings` (plus the play style) and reach both engines:

| Dial (UI) | State | Five-zone engine (`ofm_core::turn` to `engine`) | M12 (`spatial_adapter::tactics`) |
|---|---|---|---|
| Play style | `team.play_style` | style modifiers | `mentality` 30 to 70 |
| Pressing | `pressing_intensity` | foul rate (`tactics_foul_modifier`), press phase | `pressing` 25/55/85 |
| Defensive line | `defensive_line` | defensive conversion (`tactics_defensive_conversion_mod`) | `line_height` 10/35/60/85 |
| Width | `width` | cross probability 0.45/0.60/0.72 | `width` 25/50/75 |
| Build-up | `build_up_style` | pass success 1.08/1.0/0.88 | `directness` 25/50/75 |
| Marking | `marking_style` | fouls 1.0/1.05/1.15 | `pressing` +0/+3/+6 |
| Tempo | `tempo` | extended phase dials | `tempo` 30/70 |
| Defensive shape | `defensive_shape` | width-versus-shape matchup | `width` -8/0/+8 |
| Counter-press | `counter_press_duration` | rewin and exposure | `pressing` -8/0/+8 |
| Break speed | `break_speed` | break distance | `tempo` and `directness` -10/0/+10 |

No dial is disconnected. Four of them (marking, shape, counter-press, break speed) are folded into the six M12
numbers at small weights (a few points of a 100-point scale), so in the watched engine they are weak separate
controls: reported, not changed (a change belongs with the private engine, outside this mission).

### 3.2 Paired five-zone read (existing study, frozen expectations)

Expectations were frozen in `evidence/b_expectations_frozen.md` before the table was read. `p61_dials_both_engines`,
3,000 paired matches per setting, uniform clubs, change against the neutral side (points per match, goals for,
shots for, possession points), standard error of the points column about 0.03:

| setting | points | goals | shots | possession |
|---|---|---|---|---|
| Defensive | +0.008 | -0.033 | -0.20 | -0.02 |
| Attacking | +0.017 | +0.064 | +0.32 | +0.46 |
| Possession | **+0.086** | +0.081 | +0.37 | **+2.18** |
| Counter | +0.031 | +0.008 | +0.04 | -1.63 |
| HighPress | -0.027 | -0.006 | -0.08 | -0.04 |
| VeryLow line | +0.064 | +0.048 | -0.04 | -2.01 |
| HighLine | -0.047 | +0.026 | +0.27 | +0.67 |
| Passive | +0.001 | +0.023 | +0.25 | -0.32 |
| Aggressive | +0.002 | -0.007 | -0.22 | +0.51 |
| Narrow | **+0.083** | +0.067 | +0.32 | +0.04 |
| Wide | -0.054 | -0.047 | -0.25 | +0.10 |
| Patient | +0.002 | -0.020 | -0.17 | +0.24 |

Directional expectations met: Possession raises possession (+2.18), Counter and a very low line lower it,
Attacking and Possession raise shots, Defensive lowers them, no setting changes points by more than about
2.5 standard errors. **One expectation is at risk:** Narrow (+0.083, about 2.4 standard errors) beats Normal and
Wide (-0.054) beats nothing in uniform-quality matches, i.e. in the five-zone engine width looks like a one-way
dial against a neutral opponent (the matchup term against a compact shape exists but the neutral opponent is
Normal). Not changed: it needs a width-versus-opponent study across opposition styles before a constant is
touched, and the five-zone engine is the AI-world and quick-simulation path; M12 (the watched, managed match)
was not part of this run (`P61_M12_MATCHES=0`). Recorded as a residual P2, not a fix.

Selection and rotation (fatigue, rest thresholds, a manager's disposition to rotate) already exist
(`turn::squad::ai_select_starting_xi*`, ROTATION_DISPOSITION_RANGE) and were not changed. Training, dressing-room
and manager-profile studies were not rerun: no code in those paths changed, so the earlier calibrations
(GAMEPLAY28.1, DYNAMICS27) stand. **No concrete tactical improvement is claimed in this mission.**

## 4. Workstream C: ergonomics and information quality

Method and limits: **Screen Recording was not granted** (checked: `CGPreflightScreenCaptureAccess() = false`) and
the owner declined to grant it, so **no screenshot or visual-quality acceptance is claimed**. What was done is
native accessibility-tree inspection of release-H (executable sha256 `2504d9f8392c2c6a2fea73b644087cd1e6520c8f8283b81d8bc680518ac3c0fd`, the audited baseline) in an isolated data
root: all 21 sidebar screens were opened and their trees read for unnamed controls. Evidence:
`evidence/ax/*.txt`.

| # | defect (task, steps, visible problem) | severity | fix | evidence |
|---|---|---|---|---|
| C1 | Players list > page through the 12,007 players: the four pager buttons (first, previous, next, last) have no accessible name (no label in the tree; a screen reader says "button"), no focus ring, raw gray palette | P2 (a11y; unusable by keyboard/VoiceOver) | named in 12 locales, role tokens, shared focus ring; test `names every pager control and pages forward` (red first) | `ax/Players.txt` |
| C2 | Auto-Save works but nothing says so; the SAVE button never reacts to an automatic save | P2 (no feedback; the owner cannot tell Auto-Save is on) | backend emits `autosave-saved`; the SAVE button flashes "Saved" exactly as after a manual save; `useAutoSaveSaved` test | n/a |
| C3 | Settings said "Automatically save your game after each day", which is false during a multi-day run and for changes between days | P2 (false promise) | text states the real contract in 12 locales (see E2) | |

The other screens showed no unnamed buttons (a heuristic scan of 176 disabled controls found the surfaces that
matter already print the reason beside the disabled button, e.g. the sign button in the global market). Not
verified, and so not claimed: layout at 1280x800, light/dark, German long-text rendering (the 12-locale key and
placeholder gates and the earlier 144-case layout matrix pass, but cannot see a screen), keyboard order on the
real window, VoiceOver. **Quantified step counts for three tasks were not produced: no step was removed, so no
reduction is claimed.** The Transfers screen already explains a closed window, who holds the senior places and
why nobody new is being approached.

## 5. Workstream D: performance and storage

`commands::perf_baseline` (existing harness, extended with `autosave_cost`), shipped 440-club world, seed 1,
three rounds, release, Apple M4 / 16 GB / macOS 27:

| measure | median of 3 | note |
|---|---|---|
| world: 440 clubs, 13,865 players | build 233 ms | |
| screen copy of the world | 28.4 MB, serialize 25 ms, clone 6.5 ms | per day, per command |
| one day, as the screen calls it | 543 ms (481, 543, 683) | the simulation itself is 95 ms a day |
| 30-day fast-forward / the same days one by one | 10.2 s / 9.4 s | |
| full save, new file / load | 149 ms / 239 ms, 27.2 MB | |
| **update of an existing save (an automatic save)** | **202 ms** (138, 203, 202) | |
| 30-day fast-forward, checkpoint at **every** day | 14.9 s vs 8.7 s without | +6.2 s for 30 saves = 207 ms each |
| AI market sweep on a window-open day | 70 ms | |

Largest hotspot, not fixed: roughly 80 % of a single day's cost is not the simulation but producing and sending
the 28 MB screen copy. Removing it means delta updates to the webview, a rewrite the brief excludes without profiling
of the webview side, so it is **left as a measured residual**; the 20 % hotspot target is not met and no regression
is claimed against it. Checkpoint cost: 0.2 s per save on this world, so one every 30 s is under 1 % of a run (largest
careers, about 1 s a save: about 3 %). No unrelated journey was changed, so no p95 regression is expected, but a
clean release-H versus candidate repeat of the startup/load/navigation journeys was **not run**. The 60 to 90 minute
native memory session was not repeated either; the RC30.1 figures (0.9 to 1.95 GB RSS, 634 MB after reload) are the
only memory evidence and are not confirmed as unchanged by this mission.

## 6. Workstream E: persistence, concurrency and gates

### 6.1 The lock-order hazard was real and is fixed

Lock graph (all call sites read, app and MCP):

| path | order before | order now |
|---|---|---|
| manual save, exit to menu, close, load, new career, select team, MCP bootstrap and MCP interval save | save manager, then gate | same |
| automatic save after a day (`after_completed_day`) | save manager, then gate | same |
| **replay finalisation** (`simulate_spatial_match_gated`, `finish_spatial_replay_gated`) | **gate, then save manager** (`persist_replay`) | save manager, then gate |
| fast-forward checkpoint (new) | n/a | save manager (taken by the caller), then the gate the run holds |

Opposite orders on two locks allow a cycle: a save holding the save manager waits for the gate while a finalisation
holding the gate waits for the save manager. Fix: the replay paths take the save manager first, so the replay is
written under the same career identity the gate protects; no timeout, no lock released blindly.

Tests (`commands::save_lock_order_tests`, 5, barrier-controlled with a pause seam just before the replay write,
bounded waits, no sleeps): manual save during a simulated finalisation, manual save during a prepared-replay
finalisation, save-and-close during a finalisation, automatic save during a finalisation, and a double finish.
**Red control:** with the old order restored exactly (save manager locked after the pause hook) three tests failed
at their 20-second bound with "a lock cycle" and the other two never ended because the leaked deadlocked threads
hold the process-wide gate, so the run was killed; with the fix all five pass in 4.5 s. (A first mutation that
locked before the hook passed and was discarded as not faithful.) Existing coverage kept: dirty guard, snapshot
race, save-and-close outrun, save failure then retry, double close.

### 6.2 Auto-Save is truthful

* A command that completes no day writes nothing (`Outcome::NoNewDay`, driven by `StateManager::day_completed_since_save`:
  date moved or a fixture finished). A refused advance still advances the state revision, so revision alone was
  the wrong signal. Tests (3 red against a mutation, plus a career-switch test).
* A long fast-forward writes a durable checkpoint at a day boundary every 30 seconds when Auto-Save is on, under
  the gate it already holds (`fast_forward_with_checkpoints`, tests: durable at day 5, none without checkpoints,
  paced by time, a failed checkpoint does not stop the run; mutation control red). **Contract stated honestly:** a
  Dock Quit can still lose up to about 30 seconds of a long run and any change made between two days.
* A successful automatic save flashes "Saved" on the SAVE button; a failed one still opens the error dialog.
* Quit from the Dock, logout and shutdown remain uninterceptable (`forbid(unsafe_code)`); documented in
  `SAVE_SYSTEM_DESIGN.md`, not claimed fixed.

### 6.3 CI

`tauri-smoke` in `build-check.yml` had no private-engine access step, so it failed at `cargo fetch`; it now runs
`./.github/actions/private-engine-access` before the build, like `backend`. The two release workflows
(`tauri-action.yml`, `nightly-tauri-action.yml`) have the same gap and were **not** changed (publishing paths,
outside this mission). The repository secret `APFM_ENGINE_READ_TOKEN` is **still not set** (0 secrets in the
repository) and the owner declined to set it, so **remote CI cannot go green and was not dispatched**; the local
gates below are evidence, not a substitute.

## 7. Gates

The workspace test, FM24 and frontend runs were made on `e2bf670a` and `6748a221` respectively; between `e2bf670a` and the final `6748a221` the only Rust change is the 30-second interval constant in `commands/fast_forward.rs` (a `cfg(not(test))` value) and the only other change is the frontend recap line, so `ofm_core`, `db` and `season-harness` are byte-identical for the source-backed runs. On the final head `6748a221` the following were re-run: `cargo fmt --check` clean; `clippy -D warnings` clean (default and `mcp`); `cargo test --lib` **812 passed, 0 failed, 26 ignored** (default) and **878 passed, 0 failed, 26 ignored** (`mcp`); the whole frontend suite.

| gate | result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | both clean |
| `cargo test --locked --workspace --no-fail-fast`, default | 194 binaries, **6,836 passed, 0 failed, 181 ignored** |
| same with `--features mcp` | 194 binaries, **6,902 passed, 0 failed, 181 ignored** |
| source-backed FM24 suites, release, `APFM_WORLD_JSON` + `APFM_WORLD_DB` set, `fm24-adapter` + `season-harness` | 94 test binaries, **449 passed, 0 failed, 104 ignored**, no `SKIPPED` output (the same counts as the RC30 closure) |
| explicitly ignored source-backed suites run (`fm24_global_market`, `fm24_reload`, `integration5_europe`, `opening_registration`, `foreign_calendar`; `data2_named_players`, `real_world_hierarchy`, `realism3_value_scale`; `--include-ignored`, `thirty`/`stress` skipped) | 8 suites run: `fm24_reload`, `integration5_europe`, `opening_registration`, `foreign_calendar`, `data2_named_players`, `real_world_hierarchy`, `realism3_value_scale` exit 0; `fm24_global_market` exit 101 with 3 passed and **1 failed, the historical-target test below, as expected and unchanged** (the other three, including the five-season wage-drift test and the save/reload test, pass). 30 passed, 1 failed in all |
| `the_market_reaches_its_historical_targets` (kept ignored, run as a diagnostic) | 272 transfers (bar 120: met); 175 of 272 cross a border (bar under 55 %: **fails**, 64 %); thresholds untouched |
| `npm test` | 463 files passed, 2 skipped; **4,053 tests passed**, 12 skipped, 0 failed (one regression I caused, a hook importing `isTauri` that 16 Dashboard tests mock out, was found by this run and fixed before the commit that carries it) |
| `npm run build` (tsc and vite), `npm run lint`, `npm run format:check`, `npm run knip`, `npm run check:docs` | all pass (lint reports 6 pre-existing infos) |
| 12-locale gates (`src/i18n`, 10 files, 37 tests) | pass after each of the five string changes |
| `npm audit --omit=dev` | 0 vulnerabilities |
| `cargo audit` | **3 vulnerabilities, open**: `libsqlite3-sys` 0.30.1 (RUSTSEC-2026-0459, C SQLite CVE, 6.8 medium; the app opens SQLite files the user chooses, so an untrusted save or backup is the exposure), and `rmcp` 2.1.0 (RUSTSEC-2026-0457, -0462; MCP feature only, absent from the default build). Plus 18 unmaintained/yanked warnings. Not upgraded: dependency churn was out of scope and none is reachable from normal play |
| 144-case layout matrix, real-replay release gate | **not run in this mission** (no code touched them; the real-replay gate needs the engine build and was last run at RC30.1) |
| remote CI | **blocked**: `APFM_ENGINE_READ_TOKEN` is not set, the owner declined to set it; not dispatched, no green claimed |

Tests added (all red before the fix or mutated to red after it): `save_lock_order_tests` (5), `autosave` (4 new), `fast_forward`
checkpoints (4), `delegation_recent_signing_tests` (5), `useAutoSaveSaved` (2), `DashboardSimulatingModal.autosaved` (2),
`PlayersListTab` pager (1). Mutation controls run: old lock order (red), autosave guard off (3 red), checkpoint off (1 red),
listing guard off (1 red).

## 8. Final native matrix

Method: the packaged app was launched from the staged bundle in an isolated data root (`APFM_TEST_DATA_ROOT`), with the AX tree read and
pressed through the existing `axd`/`axinput` tools; the save file was read back with `sqlite3 -readonly` to check what the file
really holds. Owner originals, the installed world and the previous DMGs were not touched. **Not a visual acceptance.**

Two packages were exercised: **I** (`0d3d6bd8`, full session) and **J** (the final one; `6748a221db42d141f9e6bd6175a18d8154aa8e1b`). J differs from I only by the
recap line "Saved automatically" (one component, one string, two tests); the J rows are listed separately.

| row | package | result |
|---|---|---|
| launch, window title shows the commit | I, J | pass (`0d3d6bd`, `6748a22`) |
| new career, generated world, first dashboard | I | pass (`world created in 1 s`, dashboard ready) |
| Continue: file moved by exactly the day played, no manual save | I | **pass**: file date 2026-06-01 to 06-02 to 06-03 after each CONTINUE |
| 90-day run with Auto-Save on: file written while the run plays | I (the machine was busy with test builds, 121 s) | **pass**: file date moved at t+32 s (07-10), t+63 s (07-29), t+94 s (08-16) and t+121 s (09-01, the end): a checkpoint about every 31 s |
| same 90-day run on an idle machine | I | 13 s, one end-of-run write only (shorter than the interval), as designed |
| Dock Quit after a completed run, then Load | I | **pass**: reloaded date Nov 30 = file date Nov 30, nothing lost |
| Dock Quit **in the middle of** a run | I | **not exercised**: an idle machine finishes 90 days in 13 s, shorter than the 30 s interval; the mid-run durability is shown by the three checkpoints above, not by a kill |
| Auto-Save **off**: a day advances, the file is not written | I | **pass** (recap shows the day, file date and modification time unchanged) |
| Auto-Save **on** again: the file is written | I | **pass** (file date 12-02 after the day of 12-01) |
| the recap says "Saved automatically" | J | **pass**: the recap of a Continue reads "DONE / Saved automatically / 1 Jun" and the file moved 2026-06-01 to 06-02 |
| Players pager has four named controls | J | **pass**: the tree lists `First page`, `Previous page`, `Next page`, `Last page` |
| **Data Hub CSV** to a writable folder, contents parsed | I | **pass**: `Brussels-FC-–-Analysis-2026.csv`, 2,181 bytes, UTF-8 with BOM, 53 rows, the title row names the selected club and the season, "Figures as of December 2, 2026" equals the in-game date, blank cells for unknown values with the explanatory note. First two attempts targeted the read-only root (`/`, the panel's default under the isolated HOME) and the app answered with its localized "could not be written" notice, no file, no crash (the failure path is therefore verified natively too). The file was chosen through the panel's own folder menu |
| **real accepted transfer**: free agent Andrej Brozovic (RW, 20): offer 22,000 a week for 3 years sent on Dec 2 with the projected impact shown (wage bill 167,627 to 189,627, budget use 94 % to 106 %); answer due Dec 5; 5 days played | I | **pass**: in the file he is a Senior at Brussels FC, wage 22,000, contract to 2029-12-05; the club's wage bill in the file is 24 players, **189,627 = the projected figure exactly**; the Squad list shows him ("FWD 21 Brozovic 72, 100 %"). No selling club (a free agent), so one side of the finances only |
| genuine rejected or stale offer, no change | | **not exercised** natively |
| selecting him into the lineup by hand | | **not exercised** (he is listed in the squad and bench candidates; lineup picking was left to the assistant) |
| 4-minute loop over days, a managed match, the post-match talk, tab sweeps and SAVE | I | pass, 49 iterations, 2 matches (one managed), 0 unrecognised screens; RSS 1.28 to 1.76 GB |
| delegated acquisition, job switch, replay from the schedule, continental return leg, 60 to 90 minute session, VoiceOver | | **not run** in this mission |
| both owner copies loaded and advanced from the final package | | **not run** (the owner copies were not touched; RC30.1's run on package H stands for unchanged code, and no migration was added) |

## 9. Residual risks, rollback, guidance

Open, ranked:

* **P1 (known, not fixed, cannot be): Quit from the Dock, logout and shutdown skip the unsaved-changes guard.** Auto-Save writes after every completed day and a long fast-forward writes every 30 seconds, so the loss is bounded to about half a minute of a run and to anything changed between two days (a lineup edit, a bid). Do not rely on it as a guarantee; press SAVE after anything you care about.
* **P2: no visual acceptance.** Screen Recording was not granted; layout at 1280 by 800, light and dark, German text, and keyboard order on the real window were not looked at. Expect cosmetic defects the AX tree cannot show.
* **P2: memory.** 1.28 to 1.76 GB during a 4-minute match-and-days loop, same order as RC30.1's 0.9 to 1.95 GB; not improved, not re-measured over 60 to 90 minutes.
* **P2: per-day cost is dominated by the 28 MB copy of the world sent to the screen** (about 80 % of a day). A delta protocol is the fix; a rewrite, so left.
* **P2: five-zone width dial is one-way** (Narrow +0.083 points a match, Wide -0.054, uniform clubs, 3,000 paired matches). It is the AI-world and quick-simulation engine. Needs an opposition-style study before a constant moves.
* **P2: first season of an imported FM24 world.** 1,056 loaned-out seniors hold places and block recruitment at 243 of 309 clubs; the first season records 544 squad-floor breaches (identical in all three seeds, so a property of the opening data, against 0 to 3 a season afterwards). It is the imported data, and the hold policy that would relax it was measured and rejected.
* **P2: the two release workflows (`tauri-action.yml`, `nightly-tauri-action.yml`) lack the private-engine access step** that `tauri-smoke` now has.
* **P3: three open RustSec advisories** (section 7).
* Selling at a profit within 180 days of a signing is still allowed (by design); the single seed per archetype means XI changes of about 0.1 are noise.
* Not done from the brief, and not claimed: tactical improvement (B), step-count reductions and before/after screenshots (C), a hotspot gain and repeated clean H-versus-candidate journeys (D), the six red/green squad scenarios beyond what the existing suites cover (A), CI proof and a native deadlock reproduction (E: the deadlock was proved by the barrier tests, never seen natively).

Rollback: reinstall `release-H` (sha256 `f96ce8814402748ee730fc8dd764075c564af2455b13a5d3f230c8780fe15b88`); the schema is unchanged (v081), so a career saved by this build opens in H. The branch is local and pushed under a new name; nothing is merged.

Playtest guidance: play normally; leave Auto-Save on; watch for the "Saved" flash or the recap's "Saved automatically"; if a delegated club (Total authority) buys a player, he is now not resold below his fee for 180 days. If something loops (buy, sell, buy), the assistant's history in the Staff screen says why; send that.

## 10. Evidence index (private owner data stays local)

`~/apfm-scratch/rc31/evidence/`: `a2_baseline_h_none.log`, `a2_candidate_h60.log`, `a2_criteria_predeclared.md`, `a2_decision.md`, `a2_table.py`;
`a3/`, `a3_after/` (the archetype runs, `a3_table.py`); `b_expectations_frozen.md`, `b_p61_five_zone.log`; `d_perf_candidate_shipped.log`;
`rust_gates.log`, `gate_fm24_rc31.log`; `ax/` (the 21 screen trees of release-H); `native_session.log`; `csv-out/rc31-analysis.csv`
(the exported table). Scripts: `run_market_baseline.sh`, `run_a2.sh`, `run_a3.sh`, `run_a3_after.sh`, `rust_gates.sh`, `fm24_gates.sh`, `nlib.sh`.
