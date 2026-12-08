# CALENDAR8 — Intelligent domestic and continental scheduling

> **Historical report.** Moved from `docs/APFM_CALENDAR8_INTELLIGENT_SCHEDULING_AUDIT.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent source auditor of DATA8 + CALENDAR8.

**Verdict: see section 11.** The mechanism behind the 40 to 80 day postponements of the top leagues was found in the
game's own move traces, and it is not the one ALPHA6.1 named. A targeted correction was measured against a
baseline of the same code, over twelve seeds. Its limits are stated in section 10 with fixture-level evidence.

## 0. Baseline and safety

* Baseline `4a8191d7d9a3dd40cdbf181b10135abdd9eb51fb` on `apfm/main`, clean tree. DATA8 commits sit between it and
  CALENDAR8 (`a90504d1`, `f4e9d195`); the calendar commit is `0543d0ba`.
* Source FM database SHA-256 `36b6908c…439f7` before and after (section 12). The scratch world JSON and the scratch
  copy of `world.db` were read only; no installed database or save was opened.
* Not touched, as instructed: the M12 engine, the 2D viewer, valuation scales, the competition formats, the minimum
  rest (`MIN_GAP_DAYS = 3`), the forward-only guarantee of published postponements, the hard shadow rules of the
  domestic cups.

## 1. The mechanism, reproduced

### 1.1 What ALPHA6.1 said and what the traces show

ALPHA6.1 attributed the tail to forward-only earliest-slot placement cascading through league fixtures. The first
experiment of this mission put that diagnosis to the test instead of building on it:

| planner (3 seeds × 3 seasons, FM24, same code) | moved | delayed ≥ 30 d | ≥ 50 d | max |
|---|---|---|---|---|
| the baseline planner (greedy, in date order) | 4 740 | 108 | 9 | 81 d |
| "stayers first": every fixture that can keep its date is booked before any displaced one is placed | 1 558 | 453 | 178 | 112 d |
| stayers first + pushing up to two later league matches to open a slot | 1 671 | 429 | 134 | 106 d |

Removing the cascade **made the tail much worse** (and the third variant broke an invariant of the property suite and
was discarded). The baseline's cascade is what *spreads* a congested club's lost slot across several short moves;
withholding it parks one match until the congestion ends. A club that plays every three or four days (league, cup,
Europe) has no gap of six days anywhere in February and March, so a match that cannot take a slot waits for the end
of the knockout run. The cascade is the lesser evil, so it stays.

### 1.2 The ladder

`measure_fixture_delays` now traces, for every fixture delayed 40 days or more, each day on which the sweep moved it
(`CHAIN` lines). The long postponements are **ladders**: one match moved three to six times, each time on the day of
a knockout draw.

```
Everton v Crystal Palace (md22, generated 2027-02-03, played 2027-04-03, +59 d)
  2027-01-10: 02-03 -> 02-17   2027-01-29: 02-17 -> 02-21   2027-02-01: 02-21 -> 03-17   2027-02-26: 03-17 -> 04-03
Real Betis v Real Sociedad (md25, +64 d)
  01-14: 02-20 -> 02-23  01-28: 02-23 -> 03-14  01-29: 03-14 -> 03-16  02-25: 03-16 -> 04-02  02-26: 04-02 -> 04-09  03-19: 04-09 -> 04-25
```

The days are those of the European draws (play-offs in mid-January, round of 16 in late February, quarter-finals in
mid-March, semi-finals in April). The match is moved to the earliest legal date, which is a date the *next* draw
then claims, and again. The windows of every knockout round are published in the edition's template from the day the
edition opens (`league_phase::calendar::edition_dates`) but the calendar knew nothing of them until a round was
drawn: `has_knockout_bracket` is false for a league-phase competition before its play-offs exist, so no shadow was
booked.

## 2. The correction

* `calendar_reconcile/shadows.rs::book_league_phase_windows`: for a league-phase competition, the windows (first and
  second leg dates) of the **next two undrawn knockout rounds** are booked for the clubs still in it: every
  participant before the league phase has an outcome, then the clubs that qualified, less the losers of ties already
  decided.
* They are booked as **windows**, a new soft booking (`Occupancy::book_window`), not as shadows. A league or friendly
  fixture that must move (`Settling::earliest_from`) takes the first legal date, or, if a date within
  `WINDOW_HORIZON_DAYS = 28` after it is also clear of the club's windows, that one. When none is near, the first
  legal date stands, so caution costs at most 28 days and a match is never left unscheduled for it.
* The hard shadows, the rest rule, the layers, the forward-only move, the idempotence and the order independence are
  untouched; the property suite (`calendar_reconcile_properties`, 4 properties) and all 133 calendar unit tests
  pass unchanged.

### 2.1 How the design was chosen (all in the same code, windows switched by environment variable during the study)

Twelve seeds × three seasons, FM24, 18 league-seasons per division and seeds 1–6 / 7–12 as two independent sets.
Fixtures delayed 30 days or more / 50 days or more:

| windows | five top leagues, seeds 1–6 | Championship, seeds 1–6 | all leagues, seeds 1–6 | all leagues, seeds 7–12 |
|---|---|---|---|---|
| none (the baseline planner) | 189 / 21 | 43 / 1 | 247 / 22 | 291 / 38 |
| every undrawn round, a hard barrier | 60 / 5 | **148 / 33** | 215 / 38 | – |
| every undrawn round, soft, 7 days | 81 / 9 | 24 / 3 | 133 / 13 | 204 / 20 |
| every undrawn round, soft, 14 days | 72 / 11 | 95 / 8 | 189 / 20 | – |
| every undrawn round, soft, 28 days | 65 / 6 | 147 / 32 | 235 / 39 | – |
| next two rounds, soft, 14 days | 99 / 8 | 29 / 1 | 145 / 9 | – |
| **next two rounds, soft, 28 days (adopted)** | **65 / 11** | **18 / 0** | **94 / 11** | **162 / 19** |

The hard barrier cured the top leagues and wrecked the Championship (a 46-match league that has taken several
relegated European clubs): reserving every round for every club left a club with no legal week. Reserving only the
next two rounds, and only softly, kept the gain and removed the damage.

## 3. Results (twelve seeds × three seasons, the baseline planner against the adopted one)

| division | moved | ≥ 14 d | ≥ 30 d | ≥ 50 d | max |
|---|---|---|---|---|---|
| | baseline → adopted | | | | |
| Premier League | 4 243 → 4 444 | 928 → 950 | **241 → 144** | **37 → 27** | 93 → 84 |
| LaLiga | 2 104 → 2 025 | 259 → 143 | **41 → 14** | **5 → 0** | 62 → 46 |
| Serie A | 2 415 → 2 300 | 202 → 103 | **43 → 9** | **4 → 2** | 80 → 63 |
| Bundesliga | 1 317 → 1 342 | 203 → 174 | **29 → 4** | **4 → 0** | 56 → 37 |
| Ligue 1 | 856 → 983 | 61 → 38 | 8 → 6 | 1 → 0 | 52 → 38 |
| **five top leagues** | | 1 653 → 1 408 | **362 → 177 (−51 %)** | **51 → 29** | |
| Championship | 6 979 → 6 410 | 1 105 → 548 | **137 → 50** | 9 → 1 | 60 → 51 |
| League One | 4 882 → 4 810 | 604 → 501 | 37 → 29 | 0 → 0 | 41 → 44 |
| 2. Bundesliga / LaLiga 2 / Serie B / Ligue 2 / Ligue 3 | 1 777 → 1 824 | 11 → 16 | 2 → 0 | 0 → 0 | ≤ 35 → ≤ 29 |
| all divisions | 24 573 → 24 138 | 3 373 → 2 473 | 538 → 256 (−52 %) | 60 → 30 | |

(Per-division figures for each season and seed are in the logs listed in section 12.) The number of rescheduled
fixtures is unchanged to within 2 %: the correction moves matches *once* instead of several times, it does not move
more of them.

Fixtures lost or not completed: **0** in every run. Pairs of one club's matches closer than the rest rule in the final
calendar: **0** in every season of every run. Planner failures (no legal date): **0**. Seasons that did not roll over: 0.


## 4. The requested comparison: baseline commit against HEAD, seeds 1–3 × 3 seasons, quiet machine

`measure_calendar8` built in a worktree of `4a8191d7` (with measurement-only planner counters added to its planner,
no behaviour change) and in a worktree of HEAD, run back to back. The per-division, per-season table is
[`docs/validation/scheduling-audit-per-division-appendix.md`](scheduling-audit-per-division-appendix.md); totals over the nine league-seasons:

| division | rescheduled | ≥ 14 d | ≥ 30 d | ≥ 50 d | max | longest cascade |
|---|---|---|---|---|---|---|
| Premier League | 885 → 1 166 | 173 → 249 | **40 → 31** | **10 → 8** | **84 → 63** | 68 → 139 |
| LaLiga | 488 → 480 | 58 → 27 | **10 → 1** | 0 → 0 | **49 → 36** | 67 → 45 |
| Serie A | 628 → 565 | 62 → 19 | **13 → 2** | 2 → 1 | **61 → 50** | 77 → 49 |
| Bundesliga | 325 → 382 | 47 → 59 | **7 → 2** | 2 → 0 | **65 → 32** | 38 → 42 |
| Ligue 1 | 208 → 266 | 19 → 10 | **4 → 0** | 0 → 0 | **43 → 22** | 14 → 35 |
| five top leagues | 2 534 → 2 859 | 359 → 364 | **74 → 36 (−51 %)** | **14 → 9** | | |
| Championship | 1 733 → 1 455 | 368 → 88 | **69 → 10** | **10 → 0** | **88 → 49** | 421 → 312 |
| League One | 1 197 → 1 295 | 149 → 116 | 10 → 5 | 0 → 0 | 46 → 38 | 355 → 274 |
| 2. Bundesliga, LaLiga 2, Serie B, Ligue 2, Ligue 3 | 474 → 447 | 11 → 6 | 1 → 0 | 0 → 0 | ≤ 35 → ≤ 22 | |
| **all divisions** | 5 938 → 6 056 | 887 → 574 | **154 → 51 (−67 %)** | **24 → 9** | | |

* **Rest rule:** 0 pairs of one club's matches closer than three days, in every season of both builds (all
  competitions, played matches included). **Scheduling failures:** 0. **Lost or not completed league fixtures:** 0.
* **Planner runtime:** 363 plans, 0.74 s over nine seasons → 367 plans, 0.76 s.
* **Weekday distribution** (five top leagues, every league match): Saturday 28.5 → 29.8 %, Sunday 38.7 → 37.5 %,
  Wednesday 13.5 → 13.9 %, Friday 8.2 → 8.0 %, Monday 3.2 → 2.9 %: unchanged to within 1.3 points. Among the *moved*
  matches Mondays fall from 14.0 to 10.6 %.
* **Competition completion:** the date of a league's last match differs from the baseline by at most 16 days earlier
  and 14 days later (the Championship, one seed's season 2, is the 14; the appendix lists every one), and by a week or less
  in 33 of the 36 division-seasons (latest of the three seeds); no season failed to roll over.
* The cascade length is a property of the chain definition used (matches linked when one landed inside the rest
  window of another's generated date); it does not fall because the moves are not meant to disappear, only to stop
  being repeated. The Premier League's longest chain grew (68 → 139) with 31 % more of its matches moved once.

**Against the stated targets.** At least 50 % fewer fixtures delayed 30 days or more across the affected top divisions:
**met in aggregate** (−51 % here, −66 % and −35 % on two independent sets of six seeds, −51 % over twelve), **not met
by the Premier League alone** (−22 % here, −40 % over twelve seeds). Elimination of avoidable 50-plus-day cascades:
**not met** (9 remain in the top leagues here, 29 over twelve seeds against 51); what remains is explained in section 10.
A material reduction of the worst Premier League and LaLiga delays: **met** (84 → 63 and 49 → 36 days here; 93 → 84 and 62 → 46
over twelve seeds). No material deterioration elsewhere: the Championship improves markedly (max 88 → 49), League One and the
small divisions are level. No lost fixture, no new rest violation, no rollover failure: **met**. The worst delays did not move to another
division (the 12-seed table in section 3 lists them).

## 5. Season identity and the transfer window (B4)

`season_context::derive_season_context` is run every day and read the season's start from the **earliest current date**
of the user's league fixtures; the transfer window is `[start − 30, start + 30]` and MARKET7.1's academy-reassignment
allowance counts from its opening. A postponement of the whole opening round (an international window can take it) would
therefore have moved the window and handed every club its allowance back.

* The start is now the earliest **published** date: a postponed match counts from `Postponement::original_date`, kept
  from its first move, so moving it again cannot change it; a save with no record reads as it always did. No second
  clock, no stored field, no migration.
* There is **no winter window** in this model (one window per season, around its start): the brief's winter case
  does not exist and nothing was invented for it.
* Tests: `season_context::a_postponed_opening_round_does_not_move_the_season_or_its_transfer_window`,
  `the_next_windows_dates_do_not_follow_a_postponement_either`, `a_league_without_postponement_records_starts_on_its_earliest_date`;
  `room_making_limits_tests::a_postponed_opening_round_does_not_give_a_club_its_allowance_back` (a July reassignment, the
  opening round moved from 10 to 30 August, the club still has no second one), `an_unmoved_opening_round_leaves_the_same_allowance_spent`,
  `the_allowance_resets_at_the_next_seasons_boundary`, `a_reload_after_a_postponement_keeps_the_seasons_boundary` (JSON; the SQLite
  writer of `postponement` is covered by the existing `save_manager` fixture tests).
* Mutation: the fix removed (`season_start` following the postponed date) turns the two season tests and the allowance
  tests red.

## 6. Tests and evidence

| Scenario | Test (`calendar_reconcile/window_tests.rs` unless stated) |
|---|---|
| a postponed match keeps clear of the knockout windows of its club | `a_postponed_league_match_keeps_clear_of_the_knockout_windows_of_its_club` |
| a club outside the edition is not held | `a_club_outside_the_european_edition_is_not_held_clear_of_its_windows` |
| a knocked-out club, a club that did not qualify, a club eliminated in the league phase | `a_club_knocked_out_is_no_longer_held_clear_of_the_remaining_windows`, `a_club_that_did_not_qualify_is_not_held_clear_of_the_windows` |
| the ladder: a match placed before a draw is not displaced by it | `a_match_placed_before_the_draw_is_not_displaced_by_it` |
| European knockout progression, international break | `a_displaced_match_clears_an_international_window_and_the_knockout_dates` |
| no clear date near: first legal date, never a month-long wait; the horizon | `a_match_with_no_clear_date_near_takes_the_first_legal_one`, `caution_about_the_windows_costs_at_most_the_horizon` |
| only the next two rounds | `only_the_next_two_rounds_are_held_clear` |
| save and load of a congested calendar, idempotence | `a_congested_calendar_survives_a_save_and_is_settled_already` |
| unchanged: the 133 calendar tests, the four properties (invariants, order independence, idempotence, forward-only, rest rule) | `calendar_reconcile/tests.rs`, `tests/calendar_reconcile_properties.rs` |
| no legal date at all: a typed error, never a hang | `a_search_past_the_cap_fails_loudly_instead_of_hanging` (unchanged) |

**Mutation evidence** (`~/apfm-scratch/data8/mutation/cal_results.txt`, all killed): windows not booked; every round
reserved; windows a hard barrier (two survivors at first, then two tests written, then killed); knocked-out clubs
still reserved; the league-phase outcome ignored; season start following the postponed date (two tests).

**Not tested at the scale of the real calendar by a unit test**: the 12-seed study is the evidence for the *size* of
the effect; the unit tests establish the *mechanism* and its guards.

## 7. Adversarial scenarios (B5)

Covered by tests: a club in domestic and European competitions at once; two clubs both in the edition (the two-club
placement uses the same occupancy for both); a late domestic cup draw and the dormant-cup draw (unchanged tests); a
postponement that previously laddered; European knockout progression; an international break; save and reload of a
congested calendar; no legal slot nearby; input reordered (the order-independence property). Covered by the study
(every run is an integrated multi-season check): promotion and relegation, season rollover, generated and
source-backed worlds, 12 seeds × 3 seasons, all domestic divisions and the three European competitions, exact fixture
counts, completion, no lost fixture, no rest violation.

## 8. Integrated validation, gates and reviewers

The gates are those of the DATA8 document (section 9) at the same HEAD; the combined regression is the market study at
HEAD (nine FM24 seasons with both missions on, `Invariants` suite 0 violations, 0 crossings of 30 by full commitments,
cash equals journal everywhere) and `measure_calendar8` at HEAD (0 rest pairs, 0 failures). DATA8's acceptance
conditions were re-checked at HEAD: `oracle-head.log` (0 clubs over the list, 0 players lost, 0 moved, 0 top-ups, 0 adult
academy players). Reviewer findings are in the DATA8 document (section 9); those touching this mission: the
`PlannerStats` statics (accepted: measurement only), the season-phase question (`phase` is derived from played
matches, not from `season_start`; only the transfer window and `days_until_season_start` read the published start).

## 9. Files changed (CALENDAR8)

`ofm_core/src/calendar_booking.rs` (the window map), `calendar_reconcile/{mod.rs,shadows.rs,window_tests.rs}`,
`season_context.rs`, `transfers/room_making_limits_tests.rs`; `season-harness/src/calendar.rs`,
`tests/{measure_calendar8.rs,measure_fixture_delays.rs}`; this file and its appendix.

## 10. Known limitations, with the evidence

1. **The Premier League keeps a tail** (31 matches ≥ 30 days and 8 ≥ 50 in nine seasons; over twelve seeds 144 and 27
   against 241 and 37). Its worst chains after the change still run, for example:
   `Manchester City v Newcastle md26: 02-27 → 03-20 (day 01-31) → 04-16 (day 02-26)`; `Liverpool v Coventry md20:
   01-10 → 01-12 (10-28) → 02-03 (11-08) → 03-03 (01-10)`. The second is an *early-season ladder driven by
   domestic cup draws* (October and November), not by Europe: the domestic cups' own predicted rounds are hard shadows
   but their actual dates can differ from the prediction, so a match placed clear of the prediction can still be claimed
   by the draw. I did not change the domestic-cup shadow rules ("do not weaken shadow reservation without
   demonstrating that cup progression remains safe"), and did not model the cups' actual dates.
2. **A saturated club has no slot.** A club playing league, a cup and Europe every three or four days has no
   six-day gap for weeks; the matches it cannot place wait for the end of the run. The experiments of section 1
   show the alternatives (stayers first, pushing later matches) make the tail worse, not better; moving
   published matches *earlier* would help but is a player-facing policy (a new notice, i18n) that was not authorised.
3. **No opening-time (generation) strictness.** A league match authored within the rest window of a knockout date
   is still moved once, in season, when the draw makes the tie firm; moving it at generation, where nothing has been
   shown to the player, would remove that one postponement. Not built: it needs `retained`-aware plumbing through
   `place_club_calendar` and was not needed for the measured gain.
4. The horizon (28 days) and the number of rounds held (2) were chosen from twelve seeds; both are named constants.
   Their effect varies from league to league by tens of fixtures between seed sets (the Championship went from 18 to
   32 at the same setting on different seeds), so single-league conclusions from nine league-seasons are weak and the
   aggregate is the figure to trust.
5. `PlannerStats` are process-global counters (measurement only).

## 11. Verdict

**CALENDAR8: CONDITIONAL GO.** The mechanism is identified from traces, the correction is targeted, deterministic,
explainable and fully guarded (all mutants killed, every invariant and property intact), the aggregate target is met
(−52 % of the matches delayed 30 days or more over twelve seeds, −67 % on the requested three, the top leagues −51 %),
the worst delays of LaLiga, Serie A, the Bundesliga and the Championship fall sharply, nothing is lost, no rest rule is
bent and the runtime is unchanged. Not met: the Premier League alone (−22 % to −40 %), and the elimination of 50-plus-day
postponements (9 remain in the three-seed set, 29 over twelve). Section 10 gives the fixture-level cause and what a next
step would be.

**Combined integration: CONDITIONAL GO.** Both missions pass their invariants together (nine seasons, three seeds, the
real world: 0 crossings, 0 rest pairs, 0 losses, cash equals journal, 0 harness violations; the generated world unchanged
in every count). The conditions are the two owner decisions named in the DATA8 document: the youth-share threshold of
`measure_club_strategies`, and the Premier League's remaining tail.

## 12. Reproduce, and the source database

* `APFM_WORLD_JSON=… APFM_SEEDS=1,2,3 APFM_SEASONS=3 cargo test --release -p season-harness --test measure_calendar8 --
  --ignored --nocapture`; the chain trace: `--test measure_fixture_delays` (prints `CHAIN` lines).
* Logs: `~/apfm-scratch/final/cal8-{baseline,head}.log` (the comparison above); `~/apfm-scratch/calendar8/exp*.log` (the
  design experiments: `exp1` = greedy / stayers / push, `exp4` windows hard/off, `exp5` soft horizons, `exp6`–`exp7` the
  adopted design and the independent seeds), `summ8.py` (the aggregation).
* Baseline binary (never rebuilt in place): `~/apfm-scratch/calendar8/cal8_BASELINE_4a8191d7`.
* Source database `~/apfootballmanager/data/world.db` SHA-256 `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7`
  before and after; scratch world JSON `41b36c0b…2ea8`.
