# GAMEPLAY9 — final football realism: summer and winter market, strategic recruitment, registration lifecycle, calendar, market cost

> **Historical report.** Moved from `docs/APFM_GAMEPLAY9_FINAL_FOOTBALL_REALISM_AUDIT.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent source auditor of GAMEPLAY9 + CAREER10.

Baseline `7888b4c67512481a7a7126bcd071695ea965979e` on `apfm/main`. DATA8, MARKET7, MARKET7.1 and CALENDAR8 were not reverted or
rewritten. The source FM database `~/apfootballmanager/data/world.db` has SHA-256
`36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7` before and after; the scratch world JSON
(`~/apfm-scratch/alpha6-world/apfm-fm24-2026.json`, `41b36c0b…2ea8`) was read only; no personal save was opened.

Every measurement below was made in release mode on the FM24 world with the code of this branch unless it says otherwise. Study logs are in
`~/apfm-scratch/gameplay9/` (listed in section 9), the scripts that make and read them are in `scripts/gameplay9/`.

## 0. What was deliberately not done, up front

* **Not every pre-registered seed was run.** The strategic study and the calendar study were planned for six development and six
  evaluation seeds; each run took about 35 minutes per seed under the machine's load, so each variant was **cut at three seeds** (development
  1–3, evaluation 101–103, three seasons each). The intervals below are what three seeds give.
* **No native macOS GUI was operated.** There is no display or assistive access in this environment. Nothing here is validated from the window
  (section 8).
* The corrected prospect valuation (section 3) was **reverted** because it did not replicate on the evaluation seeds.

## 1. A1 — one schedule, two windows, one season identity

### 1.1 What was wrong

`season_context::derive_transfer_window_context` derived a single window each day from the earliest published fixture of the **user league**:
`[start − 30 d, start + 30 d]`, projected a year on once closed. There was no winter window; the MARKET7.1 academy-reassignment allowance
counted from `transfer_window.opens_on`, so any second window would have handed every club its allowance back; and a change of managed club to
a league on another calendar would have moved every window of the world.

### 1.2 The design

`ofm_core::transfer_windows` is the one schedule; every reader (AI sweep, manager negotiations, loans, delegated recruitment, deadline
screen, dashboard, MCP) reads the `TransferWindowContext` it fills.

| | rule (a **model** of a European season, not an official calendar) |
|---|---|
| summer window | opens **42** days before the season anchor (was 30), closes 30 days after it (unchanged) |
| winter window | the calendar month five months after the anchor's month (January for August), 31 days |
| anchor | pinned once (`Game::transfer_calendar_anchor`) from the user league's published start, carried a year at a time |
| season boundary | `season_started_on`: the opening of the summer window of the registration season the clock is in; moves once a year |

* Persistence: `game_meta.transfer_calendar_anchor` (migration v074, fingerprint and `EXPECTED_MIGRATION_COUNT` updated; the "released v061
  career" tests' downgrade helper drops it). `NULL` is "not pinned yet": an old save pins itself on its first refresh from its league, exactly as it
  read before. Real SQLite round trip: `game_persistence::a_careers_transfer_calendar_survives_a_save_and_load`,
  `a_save_without_a_stored_calendar_loads_unpinned`.
* Summer opening earlier: the investigation question was whether the window started unrealistically late relative to preseason. At 30 days a
  career that opens on 1 July with an August start sat outside the market for the first weeks of the close season; 42 days (about 1 July for a
  mid-August start) fixes that. The **close was kept** at 30 days: shortening it as well also cut a career's first summer by a week. **Compatibility:**
  existing saves read the new dates for their current season; pending agreements keep their registration dates.
* `TransferWindowContext` now carries `kind`, `following_opens_on/kind` and `season_started_on` (container `#[serde(default)]`); the frontend
  names the open window, the next one, and whether an agreed deal registers now or on the next opening, in all 12 locales
  (`src/lib/transferWindowText.ts`). The MCP game summary names the window and counts deadline day as open (it said "Unknown").

### 1.3 The guarantees the brief required

| # | guarantee | test |
|---|---|---|
| 1 | one summer and one winter window per season | `transfer_windows::one_summer_and_one_winter_window_per_season_and_one_boundary_per_year` (every day of three years) |
| 2 | one MARKET7.1 allowance per season; January does not reset it | `room_making_limits_tests::the_winter_window_does_not_give_a_club_its_allowance_back` |
| 3 | a postponed first match cannot reopen or shift a window | `season_context::a_postponed_opening_round_does_not_move_the_season_or_its_transfer_window` (and the allowance variants) |
| 4 | save/load cannot reset an allowance or a deadline | the db round-trip tests above; `a_reload_after_a_postponement_keeps_the_seasons_boundary` |
| 5 | changing the managed club does not reset the world market | `season_context::changing_the_managed_clubs_league_does_not_move_the_worlds_windows` |
| 6 | a genuine next season resets the allowance exactly once | `the_allowance_resets_at_the_next_seasons_boundary`; journey: the boundary moves once across a rollover |
| 7 | the next registration opportunity when closed | `between_the_windows_the_next_one_is_the_winter_window`, the deadline-day and boundary tests |
| 8 | old saves readable | v074 `NULL`, `a_released_v061_career…` family, `a_save_without_a_stored_calendar_loads_unpinned` |

Pending registrations, rejected registrations, loans and the full cycle (`ofm_core/tests/transfer_window_cycle_tests.rs`, `loans.rs`,
`playable_journey.rs`): a December agreement registers on 1 January and the fee is paid once however many days follow; an agreement
before the winter deadline registers inside the window; one on the deadline day completes that day; a buyer that cannot pay on 1 January has the
agreement withdrawn with a reason (nothing left to retry daily); a reload between agreement and window changes nothing; a loan agreed in
December registers on 1 January once. The journey test crosses the summer deadline, agrees a signing with the market shut, sends a duplicate
click, saves and reopens, plays through January (fee paid **once**), crosses the winter deadline, bids again (dated next summer, no money moved),
rolls over and checks exactly one new registration season began.

### 1.4 Winter intelligence

January is a repair window (`transfers::winter`). An AI club shops in it only for a **real hole** (the squad model's urgent needs: a long injury,
thin cover, a bare position; unchanged code) or when the **table** presses it (the top two and bottom three of a domestic league once 35% of it is
played, on 35% of days); a balanced mid-table club does nothing, and the market's daily ceiling is 0.6 of August's. Nothing raises a spending
ceiling or forces a purchase; only the table as it stands is read. Tests: `a_balanced_club_does_nothing_in_january_where_it_would_shop_in_august`
(same world, the winter gate off turns it red), `a_club_with_a_hole_still_repairs_it_in_january`.
Selling, expiring contracts and development loans use the existing AI rules unchanged; the winter gate only decides who goes looking.

### 1.5 What the careers show about the winter market (CAREER10 data, section 6)

Over the first four seasons of a career the winter window closes about a quarter of the summer window's permanent transfers (WBA: 43/281, 30/245,
52/216 in seasons 1–3). **From season 4 on the winter window converges on the summer one** (season 10: 408 against 542; Arsenal's season 5: 135
against 190) and total permanent transfers per season triple (268 → 950 for the mid-table career). See section 6.4: this is a long-career drift,
reported as an open P1/P2, not explained by the winter gate (a gate that only narrows who shops).

## 2. A2 — strategic recruitment

### 2.1 The failing test and the first answer

`measure_club_strategies::clubs_buy_and_borrow_according_to_their_strategy` asserted a ten-point youth-share gap on **one seed and one season**
(some twenty signings per group). Measured on six development seeds × three seasons (18 seed-seasons, the same mechanism as the original
failure): the gap of one seed-season has mean **+6.6 points, standard deviation 6.8 points**; only 28% of seed-seasons clear ten points. The
historical 13-point gap was one draw of 18 purchases. The assertion was poorly calibrated, not the market broken.

### 2.2 The study (before any evaluation result was read)

`tests/measure_strategy_recruitment.rs` + `scripts/gameplay9/analyse_strategy.py` (stdlib only; the club is the unit of repetition: cluster
bootstrap over clubs). Per signing: club, the youth focus the market read for the club **at the opening of that season**, means, ambition,
reputation, age, rating, ceiling, fee, value, his rank in his group, window kind (summer/winter) and whether the club also sold/registered on that day
(room-making). Per club-season: the profile, seniors, loans. Per completed deal (the market's own deal log): how many young prospects were among
the options weighed and in the shortlist. Pre-registration: `~/apfm-scratch/gameplay9/PREREGISTRATION.txt`, written 13:33 on 1 December before
any evaluation seed ran.

Development seeds 1–6 (before any change): high-youth third vs low third, young (≤22) share **+6.8 pts [95% CI +3.4, +10.1]**, mean signing age
**−0.85 y [−1.20, −0.48]**; summer +8.2 pts, winter −0.6 pts (n=534); room-making day +8.9, ordinary +6.2; wealthy +18.1, comfortable +4.9,
constrained +7.8.

Where the preference acts (deal log, 3 development seeds): young prospects are **12.6%** of a youth-built club's shortlist and **10.0%** of the
options it weighed (9.5% for the least youth-built); when its pool held one, the youth-built club chose him **48%** of the time against **26%**.
The bounded selection (first six acceptable options of each kind by appeal) is not what limits the effect; supply is (only 26% of deals had a young
prospect in the pool at all).

### 2.3 A candidate correction, and why it was reverted

The price stage loses prospects: a seller asks up to a tenth of a young player's value for his ceiling (`asking_multiplier`), a buyer's ceiling
read only his rating today (`ceiling_multiplier`). A youth-minded club valuing the premium (`youth_focus × premium`, budget still capping the
ceiling) was implemented with a paired test and mutants (commit 943cf4b0). Same binary, legacy vs corrected, three seeds each:

| seeds | legacy gap | corrected gap |
|---|---|---|
| development 1–3 | +4.0 pts [−0.0, +7.9] | +8.9 pts [+4.5, +13.5] |
| **evaluation 101–103** | **+6.8 pts [+1.5, +12.2]** | **+3.7 pts [−1.2, +8.5]** |

Mean signing age gap: legacy −0.48 / −0.77 y, corrected −0.87 / −0.48 y. The development improvement did not replicate; pooled over the six
seed sets the two mechanisms are indistinguishable (5.4 vs 6.3 points, the intervals overlap almost entirely). Signing volume 2452/2549 →
2566/2500 and fee/value 0.82–0.83 for both: no manufactured volume, but no demonstrated benefit either. The pre-registered rule ("the corrected gap
must not be lower") failed on the evaluation set, so the correction was **reverted** (`c994a292`) rather than shipped on a development-set result.
The paired tests that **do** discriminate are the existing unit tests of `ClubProfile::rank_weight` (equivalent targets, equivalent clubs, different
youth focus): neutralising `rank_weight` turns six of them red. A market-level paired test could not be made discriminating without the correction
(the appraisal already prefers a cheap prospect for every club); this is reported, not hidden.

### 2.4 The replacement assertion

Fixed before any evaluation result was read (`measure_club_strategies.rs` header and `PREREGISTRATION.txt`): pooled over **four fixed seeds × two seasons**
(`season_harness::strategy_study`, shared with the study), the youth-built third must sign **at least 4 points more players aged ≤22 and
players at least 0.3 years younger** than the least youth-built third. Four points is 60% of the development effect and about one standard deviation
of an eight-seed-season pool (6.8/√8 = 2.4); a requirement of size, not of sign. The original single-run +10 line is replaced; the single-run direction
check (`mean_age(most) < mean_age(least)`), the means/means-and-spend/loans/floor assertions and the test itself stay.

Result (source-backed, `cargo test --release -p season-harness --test measure_club_strategies`): **2 passed**. Pooled gap over 2 561 signings:
youth-built third 25.1% young (n=740), least youth-built 16.7% (n=918): **+8.5 pts**, **0.69 years younger** (25.42 vs 26.11).
The single-run table the original test prints shows 24% vs 15% in the same run.

## 3. A3 — the unregistered lifecycle

* **`registration_review`** (new): every 14 days, on its review weekday, an AI club reconsiders its senior list. At most one place changes per review:
  a free place (counting what the gate counts) goes to the best unregistered player if he is no worse than the weakest registered player of his
  group (or his group is thin); on a full list the two exchange places when he is better by **≥ 4 points of usefulness** (rating, a young player's ceiling,
  long injury, age, contract about to end). Same group only (the floor holds by construction), never the saved eleven, a loanee, a deal waiting to
  register, nor the manager's club. It is a registration change: no club, fee, ledger entry, news or academy event; the margin makes the exchange
  one-way. Tests: 14 in `registration_review.rs` (mutants `MATERIAL_GAIN = 0` and the manager's-club guard killed; the reviewer's survivors were
  then fixed: a loanee at the club, a clearly worse unregistered player into a free place, a positive control, a real pair for the oscillation test).
  "Recent progression" has no stored history in the game; the ceiling term stands in for it.
* **The sales sweep** no longer lists for sale an unregistered player the review would register (`deserves_a_place` is the review's own decision, so no
  one is shielded forever; found by the architecture reviewer).
* **Training and contracts:** training reads no squad role: an unregistered professional develops identically to a registered one (120-day
  seeded run, attributes and condition equal). The renewal path judges ceiling, age, rating and wage, not the list: a twenty-year-old with a ceiling is
  renewed, an unregistered thirty-three-year-old is not (`ai_contracts`). No defect found; the tests record it.
* **Manager experience:** one inbox notice on taking over a club with players off its list (who, places used, held, free, how to register), keyed
  through the saved sent ledger (no repeat after a reload), 12 locales; legacy saves are not normalised on load (tested). No legacy repair was
  needed.
* **Eligibility audit:** `season_harness::eligibility::UnregisteredNeverPlay` holds every match line of a season against the previous night's list;
  with six of the manager's best outfield players off the list a full season of the real turn showed 0 appearances over more than 500 checked
  and none registered behind the manager's back. Mutation: removing the filter in `match_day_eligibility` turns it red (mutation script
  `~/apfm-scratch/gameplay9/mutation/mut_eligibility.sh`).
* **`ai_formation::adopt`** saved unregistered players in an AI eleven (the known transient issue): reproduced, fixed, mutation-checked.
  The earlier attempt to narrow it to the match-day pool broke the delegated career; filtering only `Unregistered` does not
  (`delegated_career` passes).

## 4. A4 — the English cup ladders

**Cause.** The calendar sweep's prediction of an undrawn cup round dated it at `previous round's last day + gap`; the draw dates it at the later of
that and the cup's **authored date for a round of that size** (EFL Cup quarter-finals 15 December, FA Cup round of 16 20 February…). The dates
held clear were weeks before the dates the draw claimed, so a league match moved onto the first clear date could be the very day the round was
then drawn on, and was moved again. `schedule::round_start_after` is now the one statement of the rule, read by the draw and by the prediction
(`calendar_reconcile::shadows::predicted_rounds`); no published fixture moves backward, the rest rule, the hard cup priorities and the feeder
dependencies are untouched.

**Reproduction.** `calendar_reconcile/cup_prediction_tests.rs`: an EFL-style cup (the real authored dates) — the predicted rounds start
`[19 Aug, 26 Aug, 2 Sep]` under the old rule against the drawn `[15 Dec, 26 Jan, 28 Feb]`; and a league match pushed by a blackout lands on the
day the quarter-finals are then drawn and is moved again. Both go red under the old rule (mutation).

**Measurement** (one binary, `APFM_LEGACY_CUP_PREDICTION` switches the rule; three seeds × three seasons per set; calendar-only: the winter market is
in both columns). Full per-division tables: `~/apfm-scratch/gameplay9/calendar-table.md`.

| set | all divisions rescheduled | ≥14 d | ≥30 d | ≥50 d |
|---|---|---|---|---|
| development 1–3 | 6 066 → 3 854 | 595 → 114 | **70 → 12** | 6 → 1 |
| evaluation 101–103 | 6 009 → 3 833 | 686 → 115 | **59 → 16** | 4 → 1 |

Premier League ≥30 d: 33 → 7 (development), 22 → 11 (evaluation); Championship 24 → 0 and 28 → 0; League One 6 → 0 and 4 → 0; maximum delay in the
Championship 73 → 14 and 48 → 29. **LaLiga regressed in the maximum** (41 → 54 and 35 → 64 days; one ≥50 d match in each set where there was none): a
few matches wait longer for a clear date near the cup's authored windows; the totals for LaLiga fell. Not chased (one or two fixtures). Lost or
not-completed league fixtures **0**, pairs of one club's matches closer than three days **0**, planner failures **0**, planner runtime unchanged
(0.13 → 0.14 s per season). Comparison with the CALENDAR8 binary (seeds 1–4: ≥30 d 58, ≥50 d 9, max 63) is not like for like (market changes); the same-binary
legacy/corrected columns are the evidence.

## 5. A5 — market cost

`seller_can_still_spare` walked the seller's whole squad for every target a buyer scanned (rejected ones included: the scan continues until each
bucket holds six acceptable options). `SaleView` now holds each club's per-group registered seniors from the first ask until the **same calls that already
invalidate its cached squads** (completed transfer, AI loan, registration with the academy) say the club moved. Behaviour-neutral by construction:
every debug and test build compares the held depths with a fresh count on every ask (`debug_assert_eq!`), so the whole suite and every study run in
debug exercise it; unit tests cover transfer, academy registration, loan out, release and per-club invalidation (`depth_tests`); the same-day
second-buyer test (`same_day_depth_tests`) passes. 
**Measurement** (`measure_ai_market_volume`, FM24 world, seeds 1–2 × two seasons, run back to back on a machine at load ~3; old = the 7888b4c6
binary kept from the previous mission, new = this branch: so the columns include the new windows and winter gate, not the memo alone):

| | old (61 window days) | new (104 window days: summer 72 + winter 31 + 1) |
|---|---|---|
| market sweep time, season 1 (seeds 1, 2) | 7.5 s, 7.4 s | 10.9 s, 11.1 s |
| per window day | 123 ms, 121 ms | **105 ms, 107 ms (−13 to −15%)** |
| market sweep time, season 2 (seed 1) | 13.1 s | 19.5 s (187 ms against 215 ms per window day, −13%) |
| permanent transfers per season | 290, 242 / 228 | 308, 263 / 245 (+6 to +9%; **0.67 → 0.37 a window day**) |
| loans started per season | 118, 117 / 195 | 157, 169 / 280 (+33 to +44%, more window days; 1.9 → 1.5 a window day) |
| free-agent signings | 455, 485 / 1 322 | 444, 461 / 1 215 |

The annual market cost rises 45–49% because the market is open 43 more days a year (the earlier opening and the January window); each sweep is
13–15% cheaper. Volume per window day falls; the annual total of permanent transfers rises 6–9%, and loans started 33–44% (loans are the
winter window's larger share, see CAREER10 §3.1). Both are reported against the instruction not to manufacture volume: neither comes from a raised
ceiling (none was touched); it is the longer calendar.

## 6. CAREER10 — see `docs/validation/long-career-acceptance.md`

## 7. Reviewers

Architecture, i18n, test, dedup and UI-accessibility reviewers ran on the diff. Fixed: a sales shield that could shield a player forever
(`deserves_a_place`), module/function visibility, Czech and Indonesian wording, `es/fr/it` next-window sentences, contrast of the transfer summary line,
the Home/Transfers duplicated window ladders (now one helper), career10's reimplemented fingerprint hash and window classifier, the test reviewer's
surviving mutants (loanee, free place, oscillation, positive control, literal 35), the delegation sale floor (two careers of eight), a stale date in a
test header. **Accepted and listed:** `evaluate_transfer_market` is ~800 lines (it was 774; existing debt this change adds ~25 lines to; not
extracted here); two process-global measurement switches (`set_legacy_cup_prediction`; the prospect one was reverted with its mechanism), documented with
a removal condition; five duplicated predicates for #589 (prospect age/gap rule with 22 vs 23, no shared long-injury predicate, four percentile
helpers, three `format_date`s); `registration_review::usefulness` is a second small rating model next to `squad_outlook::expected_ovr_in_a_year`; the
winter activity share (0.6) is pinned only by its constant, and the pressed-club path only by unit test.

## 8. Native GUI

Not operated. Exact steps for the owner (build, launch against an isolated data root, the checklist rows that now matter): build with
`npm ci && npm run tauri build -- --debug`, launch with `scripts/gui-validation/run-isolated.sh --world-db ~/apfootballmanager/data/world.db`, then
`docs/validation/manual-gui-acceptance-checklist.md` sections 4 (fast-forward across the deadline), 7 (transfers: the badge reads "Summer window: open",
"Winter window: deadline day"; the two lines under the summary name the next window and say when an agreed deal registers), 2 (the Squad tab's
"Register on the senior list" and the new inbox notice), and a January fast-forward. Look at the badge wrapping in zh-CN and at large text.

## 9. Verdicts, gates, known issues, reproduction

### 9.1 Verdicts

| subsystem | verdict | why |
|---|---|---|
| Summer and winter market | **CONDITIONAL GO** | one schedule, one season identity, all eight guarantees tested, real-SQLite persistence, UI/i18n/MCP; condition: in long FM24 careers the winter window converges on the summer one and total volume triples (CAREER10 §3.1), unexplained and not shown to be new |
| Strategic AI recruitment | **CONDITIONAL GO** | the failing source-backed test is resolved with evidence (single-run line replaced by a pooled, size-bearing assertion, now passing at +8.5 pts / 0.69 y); the one candidate correction did not replicate and was reverted; the preference is real but moderate (+4 to +9 pts, three seeds) |
| Registration lifecycle | **GO** | review, shield, notice, eligibility audit (mutation-checked), adopt fix, training parity, renewals; nothing found broken |
| Calendar quality | **CONDITIONAL GO** | ≥30-day delays 70 → 12 and 59 → 16 (same binary), PL 33 → 7 and 22 → 11, no rest or lost-fixture violation; condition: three seeds per set, LaLiga's maximum rose in both sets, saturated tails remain |
| Long-career stability | **CONDITIONAL GO** | nine careers, invariants and lifecycle clean, cash reconciles, no insolvency, no population explosion; open: market-volume drift, free-agent pool shrinkage, cash accumulation (P1/P2) |
| Persistence | **GO** | content identical after a real SQLite save and load at every season end and mid-season; v074 round-trips and NULL loads; P2: competition list order differs on the first FM24 reload |
| Combined gameplay integration | **CONDITIONAL GO** | all gates green; the conditions above |

### 9.2 Commits (in order, `7888b4c6..HEAD`)

`56be552d` windows and pinned calendar · `f12ea0ec` strategy study + deal-pool log · `310c2995` registration review, notice, eligibility audit ·
`943cf4b0` prospect valuation (reverted by `c994a292`) · `68ff826a` calendar prediction (+ the `career10` example) · `840eaea6` depth memo ·
`8b670f4b` MCP window text · `9ad4b798` journey tests · `3fc0ed79` reviewer fixes · docs, test-tightening and launcher commits. Initial `7888b4c6`;
final SHA is the head of the push (see the final message).

### 9.3 Gates

| gate | result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | clean (exit 0) |
| `cargo test --locked --workspace` (default) | 5 896 passed, 0 failed in the run; its one failure (`the_whole_alpha_journey_runs_in_one_career`, a seeded sacking that flipped with the January window) was fixed and the 14 journey tests pass |
| `cargo test --locked --workspace --features mcp` | **5 985 passed, 0 failed**, 164 ignored (baseline 5 925) |
| source-backed: `cargo test --release -p fm24-adapter -p season-harness` with the world JSON and a scratch copy of `world.db` | **372 passed, 0 failed**, 104 ignored (baseline 366 + 1 failed); includes `clubs_buy_and_borrow_according_to_their_strategy` and the new pooled test |
| frontend `npm test` | **3 594 passed**, 4 skipped (baseline 3 588) |
| `npm run build` (tsc + vite), `npm run lint` (3 infos, no error), `npm run format:check`, `npm run knip` (hints only), i18n tests | pass |

Not rerun after the last two documentation commits: nothing but `.md` files changed.

### 9.4 Known issues

* **P0:** none found.
* **P1/P2 (open, reproducible):** market-volume drift and free-agent-pool shrinkage in FM24 careers; clubs' cash accumulating about 4–4.5× in ten
  seasons (no insolvency).
* **P2:** competition list order on the first reload of an FM24 career; out-of-scope clubs' skeleton squads in season 1; LaLiga maximum
  postponement up in the calendar study; loans started +33–44% a year from the longer calendar; the strategic study and the calendar study ran three
  seeds, not six; process-global measurement switch `set_legacy_cup_prediction`; `evaluate_transfer_market` length debt (+25 lines); five
  duplicated predicates for #589.

### 9.5 Reproduction

* A2: `scripts/gameplay9/run_a2_a4_studies.sh <out> <world.json>`, `python3 scripts/gameplay9/analyse_strategy.py <log>…`; logs
  `~/apfm-scratch/gameplay9/studies/strat-{dev,eval}-{legacy,new}.log` (the legacy runs use `APFM_LEGACY_PROSPECT`, a switch that no longer exists in
  the code: the mechanism was reverted, so the legacy column is the current code).
* A4: same script; `cal-{dev,eval}-{legacy,new}.log`; `calendar-table.md`; the legacy column uses `APFM_LEGACY_CUP_PREDICTION=1`.
* A5: `measure_ai_market_volume` old vs new binary; `market-{old,new}.log`.
* Mutations: `~/apfm-scratch/gameplay9/mutation/*.sh`.
* Careers: `scripts/gameplay9/run_career10.sh`, `summarise_career10.py`; `~/apfm-scratch/gameplay9/career10/*.stdout` (complete; the `.log`
  files of the first six runs lost their early seasons to a handle bug fixed afterwards).
* Gates: logs `ws-final-default.log`, `ws-final-mcp.log`, `source-backed-final.log`, `clippy-*-final.log` in the same folder.
