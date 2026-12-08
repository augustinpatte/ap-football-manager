# FINAL15 — final corrective pass and 2D release acceptance

> **Historical report.** Moved from `docs/APFM_FINAL15_2D_FINAL_ACCEPTANCE.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Baseline `8759887528ce20f163958932384dfc9ff33be21f` on `apfm/main` (BETA13 + RELEASE14). Source FM database
`~/apfootballmanager/data/world.db` SHA-256 `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7`, identical at the start and at the end of
this mission (checked again after the MCP session and the packaging launch, §4.3–4.4). No personal save and no installed world was opened: every career ran from the scratch world JSON
`~/apfm-scratch/alpha6-world/apfm-fm24-2026.json` (read-only) or from a generated world, and every application launch of this mission (the MCP session, the e2e attempts, the packaging smoke test) ran inside an
isolated data root. Hardware: Apple M4, 10 cores, 16 GB; the careers ran 8–10 at a time, so **every timing below is a loaded-machine figure unless it says
otherwise; the economic results are deterministic and unaffected**.

**No 3D work was done, researched, designed or discussed.** The M12 engine and the 2D match architecture are untouched; no gameplay module was added.

## 0. Verdicts

| # | Area | Verdict | Reason |
|---|---|---|---|
| 1 | Full-world financial equilibrium | **GO** | the root cause (one guard that applied its law only when the scope sets were non-empty) is isolated by a same-world experiment and a mutation, and fixed; three generated seeds × ten seasons end with **0 of 440 clubs in debt**, median wage ÷ budget 1.00 and **+16.9 … +17.2 B** of cash (baseline: 288–297 in debt, 2.96–3.24×, −6.5 … −7.3 B); FM24 with every competition simulated no longer drifts. Residual P2: the signing path (§1.5) |
| 2 | Default-world financial equilibrium | **GO** | generated and FM24 default scopes are unchanged (0 in debt / 5–16 of 310, 1.00, cash rising, same squad quality) |
| 3 | Pending transfer integrity | **GO** | reproduced red, corrected, 11 tests incl. instalments, several deals, lost cash, cancellation, save/load; one bounded cost documented and pinned |
| 4 | Frontend error handling | **GO** | the 28 failed cases are gone (252 of 252); one shared, localized, accessible notice on 8 screens; two justified exemptions; unit coverage of the per-screen wiring is thin (P2) |
| 5 | Visual coverage | **CONDITIONAL GO** | 428 audit cases + 11 live-match cases + 16 layout cases clean on real projections; five of the six missing surfaces are now mounted; **the post-match report is not** |
| 6 | Career creation | **CONDITIONAL GO** | 99.5 % of the time was one world-cup search, fixed with an identical result (123 s → 2.9 s, fingerprint equal); honest feedback added; the application's installed-database path and the native window were not timed |
| 7 | Management journeys | **CONDITIONAL GO** | pages rendered with real data, backend journeys and an MCP session pass; **no complete browser journey was driven** (§3.4) |
| 8 | Scouting | **CONDITIONAL GO** | same |
| 9 | Transfers | **CONDITIONAL GO** | same; the rollover case and the projection are covered by tests |
| 10 | Interactive 2D matches | **CONDITIONAL GO** | the live viewer on a real engine replay verified in a browser (names, pause/resume, layout, failures); orders against the real engine from the UI and the post-match page not driven |
| 11 | Real M12 replay | **GO** | a genuine 77 MB document from the actual engine; 10 real-replay tests pass and reject 14 tampered copies; no substitution or tactical transition in it |
| 12 | Persistence | **GO** | reloads identical 10 of 10 in six careers; MCP save → exit → list; no saved shape changed |
| 13 | MCP integration | **CONDITIONAL GO** | the e2e suite cannot run on macOS (X display); a hand-driven session of the built binary passed; in-process suite: see §5 |
| 14 | Performance | **CONDITIONAL GO** | the one large avoidable cost found and removed; per-day transfer measured and not the bottleneck; fast-forward and whole-season times were not re-measured; the native window never timed |
| 15 | Local macOS packaging | **GO** (local acceptance only) | arm64 `.app` with a valid ad-hoc bundle signature, valid DMG, checksums, no personal data, no home path; **not** Developer-ID signed, not notarised, Gatekeeper rejects it |
| 16 | Native owner acceptance | **NOT VERIFIED** | owner acceptance required |
| 17 | **Combined 2D product readiness** | **CONDITIONAL GO — for the owner's local acceptance** | no known P0. Conditions: four older integration tests are red on the corrected law and need an owner decision (P1, §1.8); the signing-path invariant is not demonstrated (P2); the post-match page and the browser journeys were not driven; the native window was never operated |


## 1. Mission A — the full-world economic collapse

### 1.1 What the source audit said, and what is confirmed

The audit's finding is **confirmed at source and by experiment, with one correction to its framing.**

* `ofm_core/src/ai_contracts.rs::renew` applied the strict AI renewal guard (`affordable_renewal_wage`: a renewal raises a wage by no more than the room under the club's
  wage ceiling; a club in debt raises none) only `if !game.active_competition_ids.is_empty()`. `Game::competition_in_active_scope` and `Game::active_team_ids` define empty
  scope sets as "everything is simulated", so a game whose sets are empty fell through to the board's legacy per-decision grace (`max(3 %, 25 000)` a week at every
  decision) — `ai_finance_guard.rs` documents exactly how repeated use of that grace compounds. In the failing configuration the guard was bypassed.
* **Correction:** the real new-game screen can never produce empty sets. `resolve_simulation_scope` always inserts the manager's own competitions, and the club-selection
  screen's "simulated regions / competitions" panel writes explicit lists (see the screenshot of the harness's career-creation page,
  `~/apfm-scratch/final15/matrix-c2/teamSelection_populated_960x640_light_fr.png`). Empty sets reach the game only through the harness's `--everything` shortcut
  (`career10 … --everything` clears both sets), a legacy or test world, and a hand-built game. RELEASE14 §8 attributed the collapse to "the simulated regions
  choice of the new-game screen"; that attribution was wrong — the collapse is a property of the **empty-set representation**, not of simulating many competitions.

### 1.2 The experiment that isolates it (same world, same seed, only the scope representation differs)

`generated` world, seed 59, 440 clubs, every competition simulated in full; `career10_final15b_mutated_guard` is the current tree with the **scope-conditional guard restored**
(the required mutation), `career10_final15b` the corrected tree; `--explicit-everything` lists every competition and region as the new-game screen would, `--everything`
leaves both sets empty.

| season | old guard, **empty** sets: debt / wage÷budget p50 / p95 | old guard, **explicit** all-scope: debt / p50 / p95 | corrected, **explicit** all-scope: debt / p50 / p95 |
|---|---|---|---|
| 1 | 0 / 1.00 / 1.09 | 0 / 1.00 / 1.06 | 0 / 1.00 / 1.06 |
| 2 | 0 / **1.12** / 1.50 | 0 / 1.00 / 1.04 | 0 / 1.00 / 1.04 |
| 3 | 2 / **1.30** / 2.06 | 0 / 1.00 / 1.05 | 0 / 1.00 / 1.05 |
| 4 | 37 / **1.49** / 2.64 | 0 / 1.00 / 1.04 | 0 / 1.00 / 1.04 |

(`~/apfm-scratch/final15/scope/`; `scripts/final15/economy_table.py`.) The old guard with explicit sets reproduces the corrected build to the digit — **the same world, the same code,
differing only in how the scope is written, collapses in one representation and not in the other**. The first column is also the baseline `87598875` binary's own trajectory
(reproduced independently: 297 of 440 clubs in debt, median 3.16, system cash −6.7 B at season 10; `~/apfm-scratch/final15/base/`).

Minimal deterministic regression (unit level, `ai_contracts.rs`): one club exactly at its wage budget, one unhappy player asking a raise, the identical game written four ways
(empty sets; competitions only; regions only; both) plus an indebted club in the empty-set game. **Red on the old code**: the empty-set cases raised the wage `1000 → 1300`
(the indebted club too), the explicit controls did not. **Green** after the correction.

### 1.3 The correction

`renew` now applies the strict guard unconditionally (`ai_contracts.rs`, a net change of removing one `if`): simulation scope selects how much of the world is simulated in full,
not which law of finance applies. Human-manager negotiation is untouched (the guard is in the AI path only). One pre-existing test,
`a_club_does_not_pay_a_floor_player_beyond_its_pay_scale`, asserted the empty-set path's *incidental* outcome ("he is left to go"); the scoped game already renegotiated to his
current wage. It now pins the property its name states (his wage is never raised past what the club pays). No other test depended on the legacy grace (the full `ofm_core` lib
suite, 2 838 tests, passes).

Audit of every other production use of `active_competition_ids.is_empty()`, `active_region_ids.is_empty()`, `active_team_ids()` and `competition_in_active_scope` (architecture
reviewer, confirmed by grep): **no financial or gameplay law remains scope-selected.** The remaining sites choose *detail and cost*, as intended: dormant (scoreline) versus full
engine matches (`turn/mod.rs`), the fixture-congestion look-ahead (`turn/squad.rs`), the assistant's next-match window, market shopping cadence and ordering
(`transfers/market.rs:675,716,760`), fixture selection (`matchday.rs`), and scope bookkeeping (`world_cup.rs`, `end_of_season`, `world/foundations.rs`). One observation
the reviewer could not prove either way: with no scope the market's buyer order is not shuffled, and the daily cap on AI transfers scales with the shopping clubs; a bias
would only appear if the cap binds in a full-world game. Not measured, not changed.

### 1.4 The five scope representations (A2)

| representation | what it is | financial law applied to AI renewals |
|---|---|---|
| empty competition and region sets | the harness's `--everything`; a legacy save or test world; a hand-built game | **was**: legacy per-decision grace (bypass). **now**: strict |
| explicitly selected competitions | scope names competitions, no regions | strict (before and after) |
| explicitly selected regions | scope names regions, no competitions | **was**: legacy grace (the guard looked at the competition set only). **now**: strict (unit test, red → green) |
| a normal default career scope | the player's competitions and the regions they need | strict (before and after) |
| a legacy unscoped career | empty sets, one league | same as the first row |

Career-level evidence exists for the first and the "every competition listed" form (§1.2); the other rows are the unit tests (one per representation) because a career cannot be started in them without the rest of the scope machinery. **The strict renewal guard was bypassed in exactly the failing configuration**, and the first decisions that created unaffordable growth are the renewal raises of clubs already past budget: in season 1 of the old-guard run **91 renewal raises by clubs over budget** (`+265 151` a week) against **0** in the corrected run, 947 → 0–1 in season 2 (`+5.3 M` a week → `+388`), and the old-guard series grows 1 951 and 2 443 raises in seasons 3–4 (`+14.5 M`, `+21.3 M` a week) while the corrected one stays at 4 and 2 (`+15 k`, `+9 k`). Measured as *net* weekly commitments per club per day, not the final bill (`net/` runs, `career10 generated 4 59`).

### 1.5 Every AI wage-changing path (A4)

| path | guard | observed in the corrected full-world run |
|---|---|---|
| contract renewal (`ai_contracts::renew`) | **now unconditional** `affordable_renewal_wage` + no raise in debt, then the board verdict | net raises past budget: 0 / 1 / 4 / 2 a season (was 91 / 947 / 1 951 / 2 443) |
| free-agent recruitment (rival talks, squad planning) | `SigningBooks::can_add_wage` (cash ≥ 0, bill + extra ≤ budget) **plus** the board verdict; a club that needs a player for its floor may sign the cheapest who will do (`best_signing`, `required`) | see "residual" below |
| permanent transfers (AI → AI) | `buyer_can_pay_standard_wage` (board verdict) and, for every AI-owned target, `SigningBooks::can_carry` (cash, ceiling, a season of the weekly loss) | in the residual count |
| loans and wage contributions (`try_ai_loan`) | `books.can_add_wage(loan share)` | in the residual count |
| academy graduation, youth intake | `youth_intake` books guard (existing) | counted as "other": 0–3 a season |
| squad-floor repairs and emergency signings | the floor waiver: at most 150 % of the club's median senior wage, only where the club would be below the floor without him; recorded in `squad_floor_top_ups` | 0–1 a season in a 440-club world |
| contract replacement and release | no new money | — |
| promotion and relegation | wage budgets rebased (`division_move`); no contracts touched | — |
| delegated recruitment | the assistant's own limits and the same board verdict | not exercised (AI clubs only here) |
| pending wage commitments | `pending_wage_commitments` is part of the bill the *manager's* purchases are judged on (`BuyerWageFacts::of_committed`); AI sweeps do not read it | not measured |

No legitimate emergency waiver repeats uncontrolled: the floor waiver is bounded per contract by the club's own pay scale and logged, and in the corrected 440-club worlds fires 0–1 times a season. Existing contracts are never reduced or cancelled; no cash injection, no debt cancellation, no revenue change and no wage-budget change was made, and the 20 % revenue ceiling is untouched.

**Residual (not fixed, measured):** the observer's *net* count of routine rises by clubs that were already at or past their start-of-day budget is, in the corrected full-world runs, about **830–970 signings a season (`+3.3 … +4.0 M` a week across 440 clubs)** from season 2 on, essentially all free-agent signings, loans and a few permanent transfers; in the FM24 default scope **20–70 a season** (`+3 k … +292 k` a week, mostly 100–214-a-week free agents signed in batches at one club on one day, which is the floor-required path). The same count in the old-guard run is of the same order (951 / 566 / 553 signings in seasons 2–4, against 973 / 828 / 877 corrected), so it is **not what collapsed the world and not new**, but it means the hard invariant *"no unauthorized increases in AI wage commitments"* is **not met for the signing path**, and I cannot say whether these are all legitimate floor-required signings: the observer compares end-of-day commitments with the previous day's close and the budget the club held then, and cannot see a same-day budget rebase or a same-day squad-floor decision. The weekly world wage bill they add to is about 60–80 M, p95 wage÷budget stays ≤ 1.06 and at most 7 clubs ever exceed 110 %. A same-day, in-process wage ledger (the decision, its authorisation and the books it saw) would settle it; **P2**.

### 1.6 The independent economic-health oracle (A5)

`season-harness/src/economic_health.rs`, wired into `career10` as a `SeasonObserver` that is independent of `career10`'s own books:

* **Hard invariant** (the daily wage watch): an AI club whose bill grew that day, net of what left, and which was already past its wage budget or in debt, by a routine decision (a renewal raise or a signing) that is not a recorded squad-floor emergency, is a breach; each is logged with its cause (`via=Renewal|FreeAgentSigning|LoanStart|PermanentTransfer`) and the first 25 of a run are kept whole. A `C10_VIOLATION` line per season states the count. Cash-journal reconciliation, population flow, registration limits and reloads stay with `career10` (all clean in every run, §1.7).
* **Model-health indicators** logged every season: median and p95 wage ÷ budget, clubs in debt and their share, aggregate cash, wages ÷ recurring income, clubs with a loss two seasons running, and the wage-watch breaches by kind.
* **The systemic condition** (constants fixed before the corrected build was ever run): the median club pays more than 1.25 × its budget for 3 consecutive season ends; or at least 15 % of clubs are in debt for 2 consecutive season ends; or aggregate cash falls for 4 consecutive season ends or is negative at a season end. One club in debt, or one bad season, fires nothing. `C10_ECON_HEALTH` is printed on failure.
* **The historical run fails it** (`the_historical_full_world_collapse_fails_the_economic_health_check`, the series copied from the BETA13 log: all three rules fire), and so do the matched baselines of seeds 71 and 83 (median 1.3 from season 3, 25–60 % of clubs in debt, cash negative from season 9). Healthy and one-bad-year series pass; boundary tests pin each threshold's exact run length. All six corrected full-world and control runs **PASS**.
* **Honest limits:** the observer has no unit test of its own (only its pure rules do); the test review found that a mislabelled cause or a wrong filter would turn it silently green, which is exactly the original failure. The positive control is the committed result of the old-guard build (`breaches` 91 → 2 996 a season), kept in `~/apfm-scratch/final15/net/` but not in the repository; a two-day `Game` test of `WageWatch::after_day` is the missing piece. The model-health `FAIL` prints a line and does not change the harness's exit status.

### 1.7 Results (A6)

Staged as asked: (1) minimal deterministic regression — §1.2; (2) short paired simulation — §1.2 (4 seasons) and `net/` (4 seasons, net accounting); (3) matched multi-season baseline and corrected comparison — ten seasons, same seeds and worlds, baseline = the preserved `87598875` binary
(`~/apfm-scratch/final15/bin/career10_baseline_87598875`, SHA-256 in `baseline.sha256`); (4) independent ten-season evaluation — seeds 71 and 83 were never used for any decision.

**Acceptance targets, generated full-world configuration (three seeds, ten seasons each):**

| target | seed 59 | seed 71 | seed 83 |
|---|---|---|---|
| no systemic economic collapse (the oracle) | **PASS** | **PASS** | **PASS** |
| positive aggregate cash at season 10 | **+16.9 B** (baseline −6.7 B) | **+17.2 B** (−6.5 B) | **+16.9 B** (−7.3 B) |
| no sustained median wage near 3× budget | **1.00 every season** (baseline 3.16) | 1.00 (2.96) | 1.00 (3.24) |
| no widespread persistent debt (baseline 297 / 288 / 292 of 440) | **0 of 440 every season** | 0 | 0 |
| registration, population, quality, competition integrity | `invariants_clean`, `lifecycle_clean`, cash identity 30 of 30, reloads identical 10 of 10, 0 clubs over the limit, senior ovr p50/p95 69 / 77 (baseline 69 / 77–78) | same | same |

Controls (corrected vs the same seed on the baseline binary): the generated **default scope** (seed 59): **identical to the digit in all ten seasons** (clubs in debt, wage ÷ budget p50 and p95, system cash 4.4 → 16.4 B, permanent transfers): the correction changes nothing where the guard was already active; **FM24 default scope** (West Bromwich, seed 55): **also identical to the digit in all ten seasons** (clubs in debt 5–15 of 310, ≤ 5 %; median 1.00; system cash 12.2 → 51.2 B; senior ovr p50/p95 74 / 84); **FM24 every competition simulated** (West Bromwich, seed 55): before the correction the median was 1.07–1.13 and the 95th percentile **3.87 × budget** with 57 of 310 clubs in debt by season 9, after it the median is 1.00, p95 ≤ 1.05 and clubs in debt peak at 16 (season 3) and fall to 6 by season 8.

The complete per-season before/after tables for all six configurations are in Appendix A (§10). **Residual instability:** the signing-path count above; in the FM24 configurations a handful of clubs are always in debt (5–16 of 310, the same order as before, falling over the run); permanent transfers per season rise late in the FM24 careers (to 560–610, as in RELEASE14) and are an order of magnitude healthier than the collapsed baseline's 7–13; nothing else moved. **The root cause is isolated to the scope representation of one guard** (the scope-representation experiment is the control for the single-seed objection), but the economic *model* of full-simulation worlds was only exercised through this harness and three generated seeds plus FM24 — the owner's native game never ran one.

**Mutation evidence.** The old condition restored in the current tree (`career10_final15b_mutated_guard`, `career10_final15d_mutated_guard`) reproduces the baseline trajectory to the digit in the empty-set configuration (1.12 / 1.30 / 1.49) and fails 3 of the 5 scope unit tests; the unit-level mutation was re-run by the test reviewer in a disposable worktree (old condition restored: 3 failures, 4 passes; the `affordable_renewal_wage` call removed: 4 failures; the `finance < 0` return removed: 1 failure).

### 1.8 A finding of this mission: four older integration tests fail under the corrected law (open)

`crates/ofm_core/tests/squad_floor_seasons.rs` — `ai_clubs_stay_at_the_floor_for_seasons_without_an_emergency_top_up`, `no_solvent_ai_club_goes_without_youngsters_two_seasons_running`, `the_worlds_population_stays_stable_over_twelve_seasons`, `a_club_with_an_empty_academy_keeps_its_floor_through_the_market` — **fail, deterministically, on the corrected code and pass (9 of 9) with the old guard restored** (disposable worktree, three runs each). They play seeded compact worlds that are unscoped by construction, so they ran on the legacy grace and asserted that no AI club is ever below the squad floor at a season end and that the emergency top-up never fires in twelve seasons. Under the corrected law one club (the same one, seed 7) is one forward short at the end of season 10.
A diagnostic showed why: that club holds a −15 M balance with a tiny bill, and **there is no free-agent forward left in the whole world** (the compact fixture's pool is one free agent per club per position group), so the floor — which signs only players who exist — cannot fill it, and from seasons 10–12 four more forward-only emergencies follow. A full-size career shows no such drain (free-agent pool 2.6–4.5 k generated, 2.7–6.7 k FM24; `floor_top_ups_total` ≤ 1 a season; senior group minimums *higher* than before the correction: defenders and midfielders 5 against 4).
**I did not change these tests.** I first adapted them (allow a short club if the world has no free agent left in the group; bound emergencies at two per hundred club-seasons) and then reverted that: it fitted a threshold to the observed result, which the brief forbids, and the choice between *changing the fixture's supply* (a larger free-agent pool for twelve seasons), *investigating why the corrected law drains forwards in that fixture* and *accepting a bounded emergency rate* belongs to the owner. The strict-guard behaviour itself is what every shipped career has run since the scope was introduced. **They remain red in the default Rust gate (§5).**


## 2. Mission B — agreed transfers across the annual rollover

### 2.1 Reproduced, then corrected

RELEASE14 §8 recorded the case without a test. It is real: `transfer_envelope::renew_envelopes` replaced `Team::transfer_budget` with the new allowance
(`min(15 % of cash not reserved by pending deals, 20 % of recurring revenue)`), netting only the *cash* of agreed deals. A purchase agreed in the closed window had
reserved its fee and bonus against the *budget* (`transfers::pending_fee_commitments`, read by every bid, `fund_block_after`), but registration judges the raw budget
(`transfer_buyer_can_register → fund_block`) and then deducts the whole fee from it (`terms::apply_budgets`). A new envelope smaller than the fee made the deal fail
at registration for budget alone.

Six new in-crate tests (`transfers/envelope_rollover_tests.rs`) drive the game's own steps — the stored `PendingRegistration` offers the bid path produces, then
`renew_envelopes` for the rollover, then `process_pending_transfer_registrations` on the registration day. **Red on the old code**: the deal ended `Withdrawn`
(`InsufficientFunds`) in every rollover case; the no-rollover control, the insufficient-cash case, the cancellation case and the no-deal control passed.

The correction keeps the three quantities apart:

| quantity | where it lives after rollover |
|---|---|
| cash promised to agreed deals | excluded from the cash the new allowance is planned on (unchanged) |
| transfer budget promised to agreed deals | **carried: new budget = discretionary envelope + `pending_fee_commitments.budget`** |
| new discretionary budget | `min(15 % of free cash, 20 % of recurring revenue)` — the 20 % ceiling, unchanged, bounds only this part |

Registration then deducts the reservation once, leaving exactly the discretionary envelope; a bid made before registration still sees `budget − reserved = envelope`, so
the reserved money cannot be spent twice. A club that has genuinely lost the cash still fails registration (`InsufficientFunds`, nothing charged) — the carry guarantees nothing
about cash, consent, registration capacity or contract validity.

Tests (11 in the file): the control (no rollover); registers after a rollover that renews below the fee; one fee charged once and the budget left at exactly the allowance;
another purchase sees only the discretionary part (`TransferBudgetTooLow` one unit above it); three deals all register; instalments (3) plus a signing bonus (cash = first
instalment + bonus, budget = whole fee and bonus, two later instalments scheduled); lost cash still fails with no charge; cancellation; save → reload → registers identically;
a club with no deal gets exactly the allowance; the bid projection names the commitment. One older test, `cash_already_promised_to_a_deal_waiting_to_register_is_not_planned_on_twice`,
asserted a whole budget of 9 M; it now asserts the 9 M allowance **plus** the 40 M the deal reserved.

**A bounded cost the review found and the design accepts.** A carried deal that later *fails or is withdrawn* leaves its reserved budget with the club until the next renewal
(exactly what a mid-season failure leaves, because that budget was never deducted): at most one fee, once per rollover, only when a deal agreed before the rollover falls through.
`a_cancelled_deal_releases_its_reservation_but_not_its_cash` pins it. Removing it would need a stored "carried" marker on the team (a save migration); not done.

### 2.2 What the owner sees

`TransferBidFinancialProjection` gains `pending_commitments_budget` / `pending_commitments_cash` (`serde(default)`, IPC-only: not a saved type, no SQL change), and the bid screen
prints "Already committed to agreed deals waiting to register: X of transfer budget and Y of cash. Both are counted in the figures above." (12 locales; a component test shows it
only when something is committed.)

## 3. Mission C — the final 2D experience

### 3.1 C1 — failed-refresh states

`useRefreshFailure` (per-source failures, a retry counter every read effect lists as a dependency) and `RefreshFailedNotice` (`role="alert"`, role-token colours, the shared `Button`,
"Could not refresh this screen — you are looking at the last information that loaded; it may be out of date; nothing was changed", an optional reference code, **Try again**) are wired into
Squad, Tactics (squad, saved library, blueprint check), Training (squad, fitness, outlook, focus attributes), Competitions, News and Staff; **Home and Youth** were found by the audit of the other
silent screens and wired too. The last valid data stays on screen under the notice; a failed read is never reported through a failed-action message.

* **Manager** makes no backend read of its own (it is drawn from the game snapshot in memory; `ManagerTab.reads.test.tsx` asserts `invoke` is never called), so there is no failed read for it to
  announce; it is the audit's one stated exception, with that test as the evidence. The new **teamSelection** page is likewise snapshot-only (its single backend call is the `select_team` write).
* Still silent by design, and recorded: Inbox, the player profile's secondary cards, Settings and the main menu degrade by omission (a warning or verdict is simply absent).
* Evidence: `NewsTab.refresh.test.tsx` (3), `readHooks.refresh.test.ts` (4 hooks: fail → notice state → retry asks again → clears), 7 notice/hook tests; **red** when the wiring is removed (2 of the 3 News tests
  fail), green restored. Visual matrix, failed state, 7 affected pages × 960×640 × 2 themes × 2 languages: **28 of 28** (was 0 of 28); Home / Youth / Inbox / playerProfile failed state 16 of 16.
  Screenshots: `~/apfm-scratch/final15/matrix-failed/`.
* Accessibility review (read-only): no blocker. Two findings fixed (the career-creation elapsed counter was inside a live region; spinners now respect reduced motion). Left, P3: focus is not
  moved after a successful retry (the notice unmounts under the focused button); a repeated failed retry gives a screen-reader user no new announcement; News renders the notice in two branches
  so it can remount.

### 3.2 C2 — missing visual fixtures (all six now mounted on real projections)

| surface | how it is fed | result |
|---|---|---|
| Staff overview, management view, candidate search, assistant recommendations | `src-tauri/src/commands/page_fixture_export.rs`, an ignored `cfg(test)` exporter in the command crate: reads the committed fixture career back and calls `staff_overview_of`, `search_candidates_of`, `assistant::recommendations` | `staff`, `staffAvailable`, `staffManagement` populated 24 of 24 (and empty / failed) |
| Player profile, advanced statistics | the same exporter calls `get_player_stats_overview_internal` for every squad player (season totals set explicitly in the exporter, since a fresh career has played no match; the percentile and peer-group logic is the command's own) | `playerProfile` 8 of 8 populated |
| Match preparation | `start_live_match_internal` prepares the club's next fixture: the engine's own `MatchSnapshot`; the real `MatchSimulation` page is mounted with it | `matchPrep` 8 of 8 (populated only: an unreadable snapshot returns to the dashboard with an error dialog by design) |
| Career creation and club selection | the real `TeamSelection` page on the fixture world with no club chosen (including the simulation-scope panel) | `teamSelection` populated / empty / loading 24 of 24; failed exempt (no read; single write) |
| Live 2D match | the real `M12ReplayViewer` mounted on a **real M12 replay of the fixture career's own next match** (`export_a_real_match_of_the_harness_career`, 94 MB, kept outside the repository) with the career's club and player names exactly as `MatchSimulation` supplies them | `scripts/final15/live-match-audit.mjs`: 8 of 8 (2 sizes × 2 themes × 2 languages) + 3 of 3 failure states |
| Post-match report | **not mounted** — see below | — |

The live-match audit checks layout (sideways scroll, past-edge elements, overlapping controls), that the pitch canvas is really drawn, that the line-ups tab names **all 38 roster players** with the
career's own names (no `home-p3` ids), accessible names on every control, no leaked translation keys, a clean console, and — with the numbers printed — that **pause freezes the replay clock and play restarts
it** (e.g. running 3 300 ms → paused 3 300 / 3 300 → resumed 5 700). Failure states (no source, an unreadable document) show an alert and no pitch. It is a real browser rendering the real component on a mocked
IPC: **not the native window.**

The typed exports found **four more frontend/backend type drifts** (the same kind RELEASE14 found): `DelegationState` bookkeeping fields (nine), `Recommendation.action`, `EnginePlayerData.fitness`,
`EngineTeamData.tactics` — each now declared on the frontend type, so `npm run build` keeps the two sides honest.

**Post-match report: not mounted.** `PostMatchScreen` needs a finished `MatchSnapshot` and a finished live session; producing one faithfully means driving a whole live match through the real command path, which this
mission did not build. It remains covered by its component tests and the Rust `playable_journey` tests, and it is the first thing the owner should look at (§7). **Layout observation (P2, not changed):** at the
supported minimum window (960×640) the match-preparation screen gives the formation and selected-player panels a one-row nested scroller under the four mode cards; usable, cramped.

### 3.3 C3 — real M12 replay evidence

The previous mission did not produce the file because the export is an *ignored* test needing `APFM_REPLAY_OUT`; nothing ran it. It was run now
(`APFM_REPLAY_OUT=… cargo test -p ofm_core --lib export_a_real_replay_for_the_viewer_validation -- --ignored`) through the actual M12 engine on the complete synthetic fixture
(**77 MB, SHA-256 `485e06501dc2f37b9297df11034dce6eee02e2a3f3f2665bb174e184f17daef4`, outside the repository, not hand-authored**): 90 minutes, 10 801 frames, 2 874 events, 30 roster ids, score 2–3, 5 goals, 4 yellow cards,
no substitution and no tactical transition (a batch-engine match has none).

* The 4 formerly skipped `replayDerived.real` tests pass; **6 new consistency tests** (`replayConsistency.real.test.ts`) pass: the score agrees everywhere it is stated (events, last frame, the document's own score, the players' goals);
  the frame score rises by exactly one, for the right side, within one frame of each goal; every named player is on the roster and on the side the event says; the timeline is forward (constant frame interval, ordered events and
  periods); cards equal the engine's own totals; eleven a side on the pitch throughout, and any recorded substitution would have to be coherent.
* They discriminate: tampering with a scratch copy (an unknown scorer; a missing goal event) turns 1 and 2 of the 6 red.
* **Not exercised by this document**: substitutions and tactical transitions (none were recorded) and post-match data. Those are covered by the 427 interactive-screen tests, which run on a faithful engine fake and on
  `liveMatch.real.generated.json` (frames recorded from the real interactive engine); they were not re-derived here.
* One engine observation, not investigated: two *different* players (`home-p2`, `home-p6`) were booked at the same millisecond and the same pitch position (t = 1 419 310 ms). It may be a legitimate simultaneous booking; it is worth a look when the owner next plays a match with cards.

### 3.4 C4 — interaction acceptance (what was and was not driven)

**Not met in full.** A complete interactive browser journey (create → select → scout → shortlist → negotiate → buy/loan → live match with orders → report → save/quit/reload) was **not** driven through a browser.
The only way to do it honestly is a browser that talks to the *real* Rust backend; the harness mocks the IPC and its writes answer "fail", and a hand-written second implementation of the game's writes would be exactly what the
brief forbids. What each step of the list rests on:

| step | verified by | not verified |
|---|---|---|
| 1 career creation, club selection | harness page rendered (24 cases); backend: `playable_journey`; **MCP session on the built binary** (`game_new`, `game_select_team`, auto-save) | the click-through |
| 2 squad selection, tactical preparation | match-preparation page rendered on the engine's snapshot; Tactics/Squad pages rendered; component tests | edits applied through the real backend |
| 3–5 scouting, shortlist, negotiation, purchase and loan registration | 14 backend journey tests; MCP tools list (`scout_*`, `transfer_*`); 11 new rollover tests; bid-projection UI test | a browser run |
| 6–8 interactive 2D match, pause/resume, substitution, tactical change, full-time report | the live viewer on a real replay with pause/resume **proved in a browser**; 427 component tests on a faithful engine fake | orders against the real engine from the UI; the post-match page |
| 9 save, quit, reload | 60 of 60 season-end reloads (RELEASE14), 10 of 10 per career again here; MCP `game_save` → `game_exit` → `game_list_saves` | the native menu flow |


## 4. Mission D — performance and release reliability

### 4.1 D1 — career creation

**Profiled by stage** (`career_start_profile`, a new measurement example that repeats the application's `select_team` steps on the imported world; it does not time the installed-database read the app uses, nor the webview):

| stage (FM24, 16 420 world players, 310 clubs) | old code, loaded machine | corrected |
|---|---|---|
| read and parse the world file | 0.43 s (0.4 %) | 0.36 s |
| `build_game_from_imported_world` (conversion, registry, **World Cup draw**) | **121.5 s (99.6 %)** | 3.3 s |
| `begin_career` (squads, competitions, continental draws, calendar) | 0.04 s | 0.04 s |
| `ui_clone` + the JSON the screen is sent | 0.02 + 0.04 s | 0.01 + 0.03 s |
| **total** | **122.0 s** | **3.8 s** loaded, **2.9 s** on the idle machine |

The same figure for three clubs of very different standing (Manchester City `fm-c-389`, West Bromwich `fm-c-439`, Thionville `fm-c-39927`): **122.0 / 123.0 / 120.4 s** loaded, and **2.89 / 2.86 / 2.89 s** after the correction on the idle machine — the cost is the world's, not the club's. RELEASE14's "9–112 s depending on the
club" was therefore load, not club (the runs overlapped). A `sample` of the running process put the time in `world_cup::group_admits`, `world_cup::place_pot` and their hashing / `memcmp`.

**Cause and correction.** `place_pot`, the World Cup group draw's backtracking search, tried every ordering of a pot that has no valid assignment under the confederation caps (twelve factorial paths for twelve groups), and the draw repeats it for up to
64 reshuffles. Feasibility does not depend on the shuffle, so failed `(group, used teams)` states are now remembered; the first assignment found is the same one the exhaustive search found and the random stream is untouched.
Evidence: red test (an impossible twelve-group pot took 66 s) → green (instant); a randomised equivalence test against the old search on 400 small pots, both outcomes well represented; **end to end, the FM24 career's season-1 fingerprint is identical
before and after (`f111766c13b2adfd`)** while creation went 20.3 s → 4.7 s in the same loaded conditions. No source data, player, initialisation or simulation detail was skipped or reduced.

**Feedback while it runs.** Creation is one backend call that reports no stages, so no percentage is claimed. The club-selection screen now shows, in a status region, what the game is doing, that a large world can take a minute or two, and the seconds that have really
passed (12 locales; the counter sits outside the live region so a screen reader is not read a tick every second).

### 4.2 D2 — the per-day state transfer

`advance_time_with_mode` returns `Game::ui_clone()` and the dashboard replaces its whole copy of the game with it (`useAdvanceTime.ts:175`): **yes, the whole state is sent on every ordinary day.** `ui_payload` (new) measured an FM24 career after 30 days:
**31.8 MB** of JSON (16 609 players, 310 clubs, 22 competitions): players 80 % (stats 30 %, attributes 25 %, morale 19 % of their content; field names alone are about a third of the players' bytes), staff 12 %, competitions 5 %, clubs 1.5 %. (RELEASE14's 44–47 MB is a later day of a longer career; the payload grows with news, messages and stats.)

| stage | cost (loaded machine) |
|---|---|
| backend snapshot (`ui_clone`: clone + history elision) | 10 ms (7 ms idle) |
| serialisation (`serde_json::to_vec`) | 36 ms (27 ms idle) |
| IPC transmission (Tauri) | **not measurable without the native window** |
| webview parse (`JSON.parse` of the real payload, headless Chrome V8) | 31–41 ms loaded, 30–36 ms idle (78 MB heap) |
| a structured clone of the parsed state (what a copy would cost) | 112–131 ms loaded, 94–116 ms idle |
| store update and component re-render | **not measured** (needs the real dashboard on a real-size state) |

The day itself costs about 87 ms (p50, FM24, RELEASE14), so the transfer costs measured here (about 50 ms in the backend, 35 ms of parsing) are the same order as the simulation and are **not** the bottleneck the 44 MB figure suggests. No narrow safe reduction exists: every player of the 16 609 is
read by some screen (global market, scouting, profiles), and a delta or paged protocol would change the state architecture and the career-token / revision guarantees, which this mission was told not to rewrite. **Left as a documented future optimisation** (the obvious first
candidates: omit the 3 000 players with no club from the per-day response; shorten field names on the wire).

### 4.3 D3 — MCP end-to-end

The supported suite (`mcp-e2e`: 19 ignored tests in `foundation`, `smoke`, `window`) **cannot run on macOS**, and this is the exact blocker, not a missing binary: its fixture connects to an **X display** (`could not reach the X display: Connection refused`) to prove the display is virtual, and
the README requires `xvfb-run -a`. There is no X server on this machine. Command tried, from `src-tauri/` after `cargo build --features mcp --bin openfootmanager` and `cargo test -p mcp-e2e --no-run`: `APFM_TEST_DATA_ROOT=<scratch> OFM_E2E_ALLOW_DISPLAY=1 DISPLAY=:99 OFM_E2E_BIN=target/debug/openfootmanager ./target/debug/deps/{foundation,smoke}-<hash> --ignored --test-threads=1`
→ foundation 2 passed / 7 failed, smoke 0 / 10 (all 17 failures are the X display; two foundation tests that need no display passed). **Affected tests: all 17 scenarios that start the app, and `window.rs` (needs a display by design).** The prerequisite is an X server (Xvfb, Linux) — the nightly Linux job
that runs them is the right place. Note too that the fixture isolates the app with `XDG_*` variables, which macOS builds do not honour; running it natively without the app's own `APFM_TEST_DATA_ROOT` would write to the real data folder. It was run only with that variable set, and the real-data fingerprint
(`find … | stat` of the app-data folder and `~/apfootballmanager`, hashed) was identical before and after, as was the source `world.db` SHA.

**What was done instead** (a real end-to-end session of the built binary, driven by hand over MCP's HTTP transport, under the isolation root, `scripts`-independent: `~/apfm-scratch/final15/scripts/mcp_probe.py`, `mcp_journey.py`):
`initialize` → server `0.3.0+d9e8894d73ac3f61`, identical to `openfootmanager --build-revision`; `tools/list` → **95 tools** (`docs/MCP_SERVER.md` says 89: the document is stale, P2); `game_is_finished` before any game → refused ("No active game session", the service survives);
`game_new` (generated world, seed 7) → `game_select_team` (London FC; auto-save) → `info_game_summary`, `info_finance_snapshot`, `transfer_market_browse` (1 113 players) → `game_save` → `game_list_saves` → `game_exit` → refused again. The save landed in the isolation root. This is not the nightly suite; it proves the binary starts, speaks the protocol and plays a short journey.

The in-process MCP tool tests (`cargo test --workspace --features mcp`) are part of the gates in §5.

### 4.4 D4 — the local macOS release candidate

Built from the final functional code (commit `dd74e638`; every later commit is documentation) with `RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo" npm run tauri build -- --bundles app` (5 min 13 s, release profile).

| item | value |
|---|---|
| Application | `~/apfm-migration/apfm-main/src-tauri/target/release/bundle/macos/AP Football Manager.app` (33.14 MiB); a copy staged for the DMG at `~/apfm-scratch/final15/release/stage/` |
| Executable | Mach-O 64-bit **arm64 only**, `Contents/MacOS/openfootmanager`, SHA-256 `c6ebe6abd8034fc3792217e80df1359c528b7475488bdf34173e6d7b236d337d` (after signing) |
| Resources | `Contents/Resources/data/default_names.json` `5a12958d551137891bd37503e464f9280ce07d2bbeed4bd04a8ade4f19476335`, `default_nations.json` `81e006f67b61a82dc971c1c4c88903a294e197539af7a68bd16d2c55adaa47c0` — byte-identical to the repository's (RELEASE14 listed the two hashes against the wrong files), plus `icon.icns` and `Info.plist` (`com.apfootballmanager.app`, 0.3.0): five files, nothing else |
| Installer | `~/apfm-scratch/final15/release/AP Football Manager_0.3.0_aarch64_final15.dmg` (17.6 MB, UDZO, `hdiutil verify`: checksum VALID), SHA-256 `a159f6b819ea970e027e5d1a6457a828b93a9faa7e67d5835da2443acc1657c6`; a plain `hdiutil create` image of the app and an `/Applications` link (Tauri's `bundle_dmg.sh` needs Finder, as in RELEASE14). All checksums: `~/apfm-scratch/final15/release/SHA256SUMS.txt` |
| Build-machine paths | **0** occurrences of `/Users/…` or the account name in the executable (RELEASE14: 594); dependency panic locations now read `/cargo/registry/…` |
| Signature | **ad-hoc bundle signature**, `codesign --force --deep -s -`, then `codesign --verify --deep --strict` → *valid on disk, satisfies its Designated Requirement*; `Identifier=com.apfootballmanager.app`, `Info.plist entries=14`, `Sealed Resources version=2 files=3` (RELEASE14: `linker-signed`, resources not bound, the strict verify failing). **Not Developer-ID signed, not notarised, not stapled; `spctl --assess` says "rejected"**, as it must for an ad-hoc build: macOS will ask the owner to approve it (right-click → Open). No signing credential was obtained, modified or published; nothing was published |
| Personal and proprietary data | none: no `.db`/`.sqlite`/`.csv`/`.jsonl`/`.xml`; the executable does not contain the SHA-256 of the owner's `world.db`; the repository tracks no database (`git ls-files`); `tests/distribution_guard.rs` is part of the default Rust gate |
| Isolated launch | `scripts/gui-validation/run-isolated.sh --binary <bundle executable> --smoke 25 --world-db ~/apfootballmanager/data/world.db`: *the game wrote its data into the isolated root; no protected folder changed; world.db is byte-identical; no write outside the isolated root.* **A launch is not a GUI test.** |
| M12 engine | statically linked (the `apfm-match-lab` git dependency pinned in `ofm_core/Cargo.toml`); a clean checkout needs access to that private repository |

Exact commands: see §8.

## 5. Gates (final code commit `dd74e638` unless a row says otherwise)

Production Rust, the frontend and the bundle are identical across the commits named; `87b5b8ab` → `dd74e638` changed only tests (one rewritten `ofm_core` test, test-file markers, harness unit tests, two frontend tests).

| gate | commit | result |
|---|---|---|
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | `dd74e638` | clean (exit 0) |
| `cargo test --locked --workspace --no-fail-fast`, `APFM_WORLD_JSON` and `APFM_WORLD_DB` set (a **byte-identical copy** of the source database, SHA-256 `36b6908c…439f7`) | `87b5b8ab` | **5 968 passed, 5 failed, 165 ignored** (182 binaries). The 5: the four `squad_floor_seasons` tests (§1.8, open) and `finance_journal::production_code_does_not_assign_finance_with_plus_equals`, which flagged my new test file (no `#![cfg(test)]`); fixed in `dd74e638` and verified by running that binary (4 of 4 pass) |
| the `ofm_core` tests touched afterwards (`ai_contracts`, `envelope_rollover`), the harness unit tests | `dd74e638` | 12 of 12; `economic_health` 11 of 11 |
| `cargo test --locked --workspace --features mcp --no-fail-fast`, same environment | `dd74e638` | **6 061 passed, 4 failed, 166 ignored** (183 binaries). The 4 are the `squad_floor_seasons` tests (§1.8); nothing else fails, which also shows the default suite is down to those 4 at this commit |
| `cargo test --locked -p fm24-adapter -- --ignored` (source-backed suites) | `dd74e638` | **14 passed, 0 failed** (`data2_named_players` 10, `real_world_hierarchy` 1, `realism3_value_scale` 3; the two registry/career benchmarks are not selected by `--ignored` here) |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | `87b5b8ab`; re-run `dd74e638` | **clean, exit 0** (both commits) |
| `cargo clippy --locked --workspace --all-targets --features mcp -- -D warnings` | `87b5b8ab`; re-run `dd74e638` | **clean, exit 0** (both commits) |
| `npm test` with `APFM_REAL_REPLAY` set (the real replay) | `dd74e638` | **415 files, 3 665 tests passed, 0 skipped** (RELEASE14: 3 638 passed, 4 skipped) |
| `npm run build` (`tsc && vite build`), `npm run lint`, `npm run format:check`, `npm run knip`, `vitest run src/i18n` | `dd74e638` | all clean (lint: four pre-existing *info* diagnostics, exit 0; knip: two pre-existing configuration hints; i18n inside `npm test`, 12 locales) |
| real-replay frontend tests alone | `dd74e638` | 10 of 10 (4 + 6) |
| screen audit, populated × 960×640 and 1440×900 × 2 themes × 2 languages | `dd74e638` | **176 of 176** (was 144) |
| screen audit, empty / loading / failed × 960×640 × 2 themes × 2 languages | `dd74e638` | **252 of 252** (was 188 of 216) |
| `scripts/page-layout-check.mjs` | `dd74e638` | 16 of 16 |
| `scripts/final15/live-match-audit.mjs` on the real match replay | `f42e8d51` (the harness files are unchanged since) | 11 of 11 |
| MCP end-to-end (`mcp-e2e`) | `dd74e638` | **unavailable on macOS** (§4.3) |
| final full-world economic runs | binaries built from `dd74e638`-equivalent production code (`career10_final15`, `…15d`) | §1.7 |

Ignored tests that were **not** run: the `mcp-e2e` suite (above), `old_saves_load_and_play_on` (needs a copy of saves a build before this one wrote; RELEASE14 ran it, and nothing in this mission changes a saved shape — the one new serialised field is an IPC-only projection), the manual measurement studies, and `export_*` (run on purpose, §3.3).

### 5.1 Reviewers (read-only agents, run on the code at `87b5b8ab` / `dd74e638`)

| reviewer | outcome |
|---|---|
| `ofm-architecture-reviewer` | no crate-boundary, layering or save-compatibility failure, no reachable correctness failure; confirmed no financial law remains scope-selected; one low-severity cost (a carried reservation of a deal that later fails stays with the club, §2.1 — pinned by a test); housekeeping: redundant scope lines in two older tests; `invoke` is used in the dev-only harness outside `src/services` (no architecture test exists yet to flag it); `StaffTab` (551 lines) and `TrainingTab` (247) were over the function ceiling before and grew; `season-harness` is not named in the crate allow-list in `src-tauri/CLAUDE.md` |
| `i18n-auditor` | no blocker; all 8 new keys in all 12 locales, real translations, placeholders match. **Fixed:** Italian term (`budget trasferimenti`), Turkish register of the retry button, Indonesian "detik" and a possessive. Left (advisory): zh-CN mixes 你/您 as its neighbours do; `errors.refreshFailedRetry` duplicates `common.retry` in meaning |
| `ui-accessibility-reviewer` | no blocker. **Fixed:** the elapsed counter was inside a live region (read every second); spinners now `motion-reduce:animate-none`. Left (P3): focus after a successful retry, no feedback on a repeated failed retry, the notice can remount in News and Staff; contrast of the dark-theme tint to be confirmed by a person |
| **`ofm-dedup-reviewer` (never run before; run now)** | nothing large re-implemented. Small duplications, none consolidated: the median wage ÷ budget computed in four harness places (a shared helper is worth it); the squad-depth fill of the transfer tests exists in three copies (`pub(super) fn add_squad_depth` would remove one); the console-error collector is copied between `tab-audit.mjs` and `live-match-audit.mjs`; the "paying clubs" loan rule exists three times (`finances::wage_bills_by_club`, `player_weekly_wage_for_team`, `economic_health::paying_clubs`); four forms of "the club's next scheduled fixture" with no canonical `(competition, index, id)` helper; the old failed-read idiom survives on Finances, Schedule, Teams, Players, Scouting, Youth review, Inbox, Transfers (for epic #589) |
| `ofm-test-reviewer` | fix-removal runs for each group (§1.7). Findings and what was done: the rewritten floor-player test could not fail → **rewritten** to assert the scenario outcome (renewed at the wage he is paid), now killed by the old guard; the economic-health thresholds were not pinned → **boundary tests added**; the bid-modal test did not discriminate budget from cash → **split**; the creation status in `TeamSelection` was unguarded → **test added**. **Not done, open:** the per-tab wiring of the notice is tested for News only (the other seven screens survive `{false ? …}` in the unit suite; the browser matrix 28 of 28 is what guards them); `WageWatch` has no unit test; the 20 % ceiling is not exercised alongside a pending deal; the real-replay tests are skipped in CI without the env var and the document has no substitution or red card |

## 6. Remaining issues

**P0: none known.**

**P1**

1. **Four `squad_floor_seasons` integration tests fail on the corrected code** (§1.8): the premise they were written under (unscoped worlds on the legacy grace) is gone and I did not bend them; the owner must choose between changing the compact fixture's free-agent supply, investigating why the corrected law drains forwards in it, or accepting a bounded emergency rate. The default Rust gate is therefore **red on 4 tests** until then. Production behaviour of shipped careers is not changed by this (every career already ran the strict law).

**P2**

* The signing path: ~830–970 net-growth routine signings a season by clubs at or just past their start-of-day budget in the full-world generated runs (+3.3–4.0 M weekly; p95 wage ÷ budget ≤ 1.06); the observer cannot tell floor-required signings from others (§1.5). The invariant is met for renewals and not demonstrated for signings.
* **Post-match report page not mounted**; interactive browser journeys not driven (§3.4); the per-tab failed-refresh wiring is unit-tested for News only.
* A carried reservation of a failed or withdrawn deal stays with the club until the next renewal (§2.1).
* Match preparation at 960×640 is cramped (§3.2). Two different players booked in the same millisecond at the same spot in the real replay (§3.3). `docs/MCP_SERVER.md` says 89 tools; the sandbox server lists 95.
* The `mcp-e2e` suite cannot run on macOS (§4.3); the nightly Linux job is its home.
* The per-day payload is the whole game (31.8 MB after 30 days of an FM24 career): measured and not the bottleneck, left as a future optimisation (§4.2).
* The bundle is arm64 only, ad-hoc signed, not notarised; the DMG is a plain `hdiutil` image.
* `npm run lint` reports four pre-existing *info* diagnostics (`useSemanticElements`, `useSemanticElements`/role, in Global Market, the Settings switch and others); knip reports two configuration hints.

**Native macOS GUI: NOT VERIFIED — owner acceptance required.** No display or assistive access to the Tauri window exists in this session. The headless-Chrome audits are not a native test.

## 7. Owner guide (one page)

What is verified, and by what:

| layer | verified by | not verified |
|---|---|---|
| **backend tests** | 5 968 Rust tests pass (4 known legacy-premise failures); economy: three generated seeds + FM24 for ten seasons, no collapse; pending transfers across the rollover; save/reload identical 10 of 10 per career; MCP in-process suite | the four legacy-premise tests; the signing-path invariant |
| **browser interaction** | every dashboard page, plus staff views, player profile, match preparation and club selection, rendered with real projections in both themes and languages (428 cases); the **live 2D match viewer on a real engine replay**: names, pause/resume, layout; failed-refresh notices; creation feedback | clicking through a whole career; orders sent to the real engine; the post-match report page; transitions between screens |
| **real replay** | the real M12 engine's 90-minute match: score, goals, cards, players, timeline consistent (10 tests, 14 tampered copies rejected) | substitutions and tactical changes (the document has none) |
| **packaging** | arm64 `.app`, valid ad-hoc signature, valid DMG, no personal data, no home path; an isolated launch writes only inside its sandbox | Gatekeeper acceptance, notarisation |
| **you, in the native window** | — | **everything about how it feels** |

Build and launch:

```bash
cd ~/apfm-migration/apfm-main && git rev-parse HEAD
open "src-tauri/target/release/bundle/macos/AP Football Manager.app"     # first time: right-click → Open (ad-hoc signature)
open "$HOME/apfm-scratch/final15/release/AP Football Manager_0.3.0_aarch64_final15.dmg"   # or install from the DMG
scripts/gui-validation/run-isolated.sh --binary "src-tauri/target/release/bundle/macos/AP Football Manager.app/Contents/MacOS/openfootmanager" --world-db ~/apfootballmanager/data/world.db   # a sandboxed run that proves your saves are untouched
```

**Priority order for the playtest (about an hour, one career):**

1. **The match** — start West Bromwich (FM24) or Manchester City (a full squad, European football). Open match preparation at the smallest window too. Play a 2D match: pause, change tactics, make a substitution, resume; understand without help when you must pause. At full time read the report (the one screen no automation has seen), and check the score is the same on the pitch, in the report, in the table and in the schedule.
2. **Tactics and the squad** — change formation and roles, set the eleven; a deliberately failed refresh is hard to provoke, but if you ever see the amber "Could not refresh this screen" notice, say what you did.
3. **Scouting** — send a scout, watch who is scouting whom and when it finishes, open a finished report: what is known and what is estimated must be obvious.
4. **Transfers** — bid within budget and above it; agree a signing while the window is closed (when does he register?) and **let the season roll over before the registration date**: the deal should still go through (this mission's fix), and the bid screen names what is committed. Sell, renew, check Squad / Finances / Inbox / Transfer centre agree.
5. **Career creation** — start a new FM24 career and watch the creation screen: it should say what is happening and count seconds, and take a few seconds, not two minutes.
6. **Overall usability** — anything slow, unclear, ugly or surprising; save, quit, reload.

Report a defect with `git rev-parse HEAD`, whether it was the release bundle or the isolated run, the world and club, the in-game date, the exact clicks from a fresh launch, a screenshot and the console (`Cmd+Option+I` in a dev build). Do not send a personal save. Sign-off: name, date, commit, platform, what was covered, defects filed; only then may a journey be called natively verified.

## 8. Reproduction

```bash
cd ~/apfm-migration/apfm-main && git checkout apfm/main && npm ci
export APFM_WORLD_JSON=~/apfm-scratch/alpha6-world/apfm-fm24-2026.json APFM_WORLD_DB=~/apfm-scratch/world-copy.db   # a BYTE-IDENTICAL COPY of world.db, never the original
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace --no-fail-fast
cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace --features mcp --no-fail-fast
cargo test --locked --manifest-path src-tauri/Cargo.toml -p fm24-adapter -- --ignored
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --workspace --all-targets --features mcp -- -D warnings
# the real replay, then the frontend gates
APFM_REPLAY_OUT=~/apfm-scratch/final15/replay/real_replay.json cargo test --manifest-path src-tauri/Cargo.toml -p ofm_core --lib export_a_real_replay_for_the_viewer_validation -- --ignored
APFM_REAL_REPLAY=~/apfm-scratch/final15/replay/real_replay.json npm test && npm run build && npm run lint && npm run format:check && npm run knip
# the visual matrix (dev server in another terminal: npm run dev)
node scripts/page-layout-check.mjs
node scripts/balance11/tab-audit.mjs --states populated --sizes 960x640,1440x900 --shots <dir>
node scripts/balance11/tab-audit.mjs --states empty,loading,failed --sizes 960x640 --shots <dir>
APFM_REPLAY_OUT=~/apfm-scratch/final15/replay/harness_career_match.json cargo test --manifest-path src-tauri/Cargo.toml --lib export_a_real_match_of_the_harness_career -- --ignored
node scripts/final15/live-match-audit.mjs --replay ~/apfm-scratch/final15/replay/harness_career_match.json --shots <dir>
APFM_WRITE_COMMAND_FIXTURE=1 cargo test --manifest-path src-tauri/Cargo.toml --lib export_the_command_answers_for_the_page_harness -- --ignored   # regenerates fixture.commands.generated.ts
# economy (release; run_career.sh copies the binary first)
(cd src-tauri && cargo build --release -p season-harness --example career10 --example career_start_profile --example ui_payload)
scripts/balance11/run_career.sh <out> src-tauri/target/release/examples/career10 <label> generated 10 59 --everything          # also 71, 83; add --explicit-everything for the listed scope
scripts/balance11/run_career.sh <out> src-tauri/target/release/examples/career10 <label> fm24:fm-c-439 10 55 [--everything]
python3 scripts/final15/economy_table.py <label>=<out>/<label>.stdout
src-tauri/target/release/examples/career_start_profile fm-c-439
src-tauri/target/release/examples/ui_payload fm-c-439 30 <dir> --seed 12 && node scripts/final15/parse-cost.mjs <dir>/payload.json
# the old-guard mutation: restore `if !game.active_competition_ids.is_empty() { … }` around the SigningBooks block of ai_contracts::renew, rebuild career10, touch the file after restoring it
# the bundle
RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo" npm run tauri build -- --bundles app
codesign --force --deep -s - "src-tauri/target/release/bundle/macos/AP Football Manager.app" && codesign --verify --deep --strict "src-tauri/target/release/bundle/macos/AP Football Manager.app"
hdiutil create -volname "AP Football Manager" -srcfolder <folder holding the .app and an /Applications link> -format UDZO out.dmg && hdiutil verify out.dmg
scripts/gui-validation/run-isolated.sh --binary "<app>/Contents/MacOS/openfootmanager" --smoke 25 --world-db ~/apfootballmanager/data/world.db
# MCP (hand-driven session; the e2e suite needs an X server): cargo build --features mcp --bin openfootmanager, then
APFM_TEST_DATA_ROOT=<scratch> src-tauri/target/debug/openfootmanager --no-gui --mcp-port 18931 --mcp-mode sandbox --auto-save-interval-days 0
```

Retained in `~/apfm-scratch/final15/`: `base/` `final/` `matched/` `scope/` `net/` (every career log), `bin/` (every binary under its own name, `baseline.sha256`), `replay/`, `payload2/`, `matrix-full/` `matrix-failed/` `matrix-c2/` `matrix-live/` (screenshots), `release/` (DMG, staged app, `SHA256SUMS.txt`), `logs/` (gate logs and the commit each ran on), `scripts/` (build, mutation and probe scripts), `economy_before_after.md`.

## 9. Initial and final SHAs, functional commits

* Initial: `8759887528ce20f163958932384dfc9ff33be21f`. Final functional code: `dd74e638d00ec4f4a45b7139ec5bd6daad295ef0`; the documentation commit that follows changes only `docs/`.
* Source database SHA-256, before and after: `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7`.
* Functional commits: `ad61ce78` (AI renewal law, scope-independent), `79daeaf8` (agreed deals across the rollover), `0a3282e0` (career creation 123 s → 2.9 s), `6c426805` + `73a1ab98` (failed-refresh notice), `fccd15e7` + `df24509f` (career-creation feedback), plus the locale fixes `699273ae`. Test and tooling commits: `f74d3a3f`, `1f6229c8`, `f42e8d51`, `5468a321`, `afd6014a`, `ab19ab0e`, `56d14148`, `dbf45462`, `fb67a927`, `87b5b8ab`, `dd74e638`, `21225b71`.
* 70 files changed, 3 956 insertions, 292 deletions between the initial and final functional commit.


## 10. Appendix A — per-season economy, baseline `87598875` → corrected, same seeds and worlds

Generated worlds have 440 clubs, FM24 310. "Wage÷budget" is the median and 95th percentile over clubs of the weekly wage bill over the weekly wage budget; "system cash" is the sum of every club's cash. Source logs: `~/apfm-scratch/final15/{base,matched,final}/`. Produced by `scripts/final15/economy_table.py`-style parsing of the `finance`, `economy` and `market` lines of each `career10` log.

#### generated everything seed 59 (historical)

| season | clubs in debt: before → after | wage÷budget p50: before → after | p95: before → after | system cash B: before → after | permanent transfers: before → after |
|---|---|---|---|---|---|
| 1 | 0 → 0 of 440 | 1.0 → 1.0 | 1.09 → 1.06 | 4.4 → 4.4 | 97 → 98 |
| 2 | 0 → 0 of 440 | 1.12 → 1.0 | 1.5 → 1.05 | 6.0 → 6.2 | 58 → 85 |
| 3 | 2 → 0 of 440 | 1.3 → 1.0 | 2.06 → 1.05 | 7.2 → 8.0 | 117 → 372 |
| 4 | 37 → 0 of 440 | 1.49 → 1.0 | 2.64 → 1.04 | 7.9 → 9.8 | 113 → 589 |
| 5 | 121 → 0 of 440 | 1.72 → 1.0 | 3.77 → 1.03 | 7.5 → 11.3 | 46 → 408 |
| 6 | 184 → 0 of 440 | 1.89 → 1.0 | 4.51 → 1.03 | 5.9 → 12.3 | 20 → 327 |
| 7 | 221 → 0 of 440 | 2.14 → 1.0 | 5.49 → 1.02 | 3.6 → 13.6 | 9 → 221 |
| 8 | 247 → 0 of 440 | 2.4 → 1.0 | 5.86 → 1.03 | 1.0 → 14.9 | 7 → 246 |
| 9 | 277 → 0 of 440 | 2.84 → 1.0 | 6.44 → 1.03 | -2.3 → 16.1 | 10 → 217 |
| 10 | 297 → 0 of 440 | 3.16 → 1.0 | 7.2 → 1.03 | -6.7 → 16.9 | 13 → 182 |

#### generated everything seed 71

| season | clubs in debt: before → after | wage÷budget p50: before → after | p95: before → after | system cash B: before → after | permanent transfers: before → after |
|---|---|---|---|---|---|
| 1 | 0 → 0 of 440 | 1.0 → 1.0 | 1.08 → 1.06 | 4.4 → 4.5 | 121 → 119 |
| 2 | 0 → 0 of 440 | 1.12 → 1.0 | 1.5 → 1.05 | 6.1 → 6.3 | 68 → 74 |
| 3 | 6 → 0 of 440 | 1.3 → 1.0 | 2.14 → 1.05 | 7.3 → 8.1 | 135 → 493 |
| 4 | 48 → 0 of 440 | 1.48 → 1.0 | 2.65 → 1.04 | 7.9 → 9.9 | 122 → 582 |
| 5 | 123 → 0 of 440 | 1.7 → 1.0 | 3.71 → 1.04 | 7.6 → 11.4 | 58 → 428 |
| 6 | 184 → 0 of 440 | 1.87 → 1.0 | 4.65 → 1.03 | 5.9 → 12.5 | 26 → 372 |
| 7 | 223 → 0 of 440 | 2.04 → 1.0 | 5.73 → 1.01 | 3.5 → 13.8 | 15 → 243 |
| 8 | 245 → 0 of 440 | 2.34 → 1.0 | 6.15 → 1.02 | 1.0 → 15.2 | 26 → 233 |
| 9 | 266 → 0 of 440 | 2.59 → 1.0 | 6.79 → 1.03 | -2.3 → 16.4 | 19 → 236 |
| 10 | 288 → 0 of 440 | 2.96 → 1.0 | 7.47 → 1.04 | -6.5 → 17.2 | 18 → 218 |

#### generated everything seed 83

| season | clubs in debt: before → after | wage÷budget p50: before → after | p95: before → after | system cash B: before → after | permanent transfers: before → after |
|---|---|---|---|---|---|
| 1 | 0 → 0 of 440 | 1.01 → 1.0 | 1.09 → 1.06 | 4.4 → 4.4 | 86 → 89 |
| 2 | 0 → 0 of 440 | 1.12 → 1.0 | 1.48 → 1.05 | 6.0 → 6.2 | 53 → 67 |
| 3 | 2 → 0 of 440 | 1.32 → 1.0 | 2.06 → 1.05 | 7.2 → 8.0 | 107 → 366 |
| 4 | 41 → 0 of 440 | 1.55 → 1.0 | 2.64 → 1.04 | 7.8 → 9.8 | 100 → 597 |
| 5 | 133 → 0 of 440 | 1.8 → 1.0 | 3.6 → 1.03 | 7.3 → 11.3 | 54 → 384 |
| 6 | 192 → 0 of 440 | 1.97 → 1.0 | 4.51 → 1.02 | 5.5 → 12.3 | 26 → 350 |
| 7 | 231 → 0 of 440 | 2.24 → 1.0 | 5.44 → 1.02 | 3.1 → 13.6 | 7 → 274 |
| 8 | 251 → 0 of 440 | 2.57 → 1.0 | 6.05 → 1.03 | 0.5 → 14.9 | 16 → 233 |
| 9 | 266 → 0 of 440 | 2.94 → 1.0 | 6.63 → 1.04 | -2.9 → 16.1 | 22 → 203 |
| 10 | 292 → 0 of 440 | 3.24 → 1.0 | 7.31 → 1.04 | -7.3 → 16.9 | 10 → 177 |

#### generated default scope seed 59 (control)

| season | clubs in debt: before → after | wage÷budget p50: before → after | p95: before → after | system cash B: before → after | permanent transfers: before → after |
|---|---|---|---|---|---|
| 1 | 0 → 0 of 440 | 1.0 → 1.0 | 1.03 → 1.03 | 4.4 → 4.4 | 54 → 54 |
| 2 | 0 → 0 of 440 | 1.0 → 1.0 | 1.05 → 1.05 | 6.1 → 6.1 | 58 → 58 |
| 3 | 0 → 0 of 440 | 1.0 → 1.0 | 1.04 → 1.04 | 7.9 → 7.9 | 253 → 253 |
| 4 | 0 → 0 of 440 | 1.0 → 1.0 | 1.04 → 1.04 | 9.6 → 9.6 | 302 → 302 |
| 5 | 0 → 0 of 440 | 1.0 → 1.0 | 1.03 → 1.03 | 11.1 → 11.1 | 244 → 244 |
| 6 | 0 → 0 of 440 | 1.0 → 1.0 | 1.03 → 1.03 | 12.0 → 12.0 | 188 → 188 |
| 7 | 0 → 0 of 440 | 1.0 → 1.0 | 1.01 → 1.01 | 13.2 → 13.2 | 106 → 106 |
| 8 | 0 → 0 of 440 | 1.0 → 1.0 | 1.03 → 1.03 | 14.5 → 14.5 | 114 → 114 |
| 9 | 0 → 0 of 440 | 1.0 → 1.0 | 1.03 → 1.03 | 15.7 → 15.7 | 115 → 115 |
| 10 | 0 → 0 of 440 | 1.0 → 1.0 | 1.03 → 1.03 | 16.4 → 16.4 | 114 → 114 |

#### FM24 default scope, West Bromwich (control)

| season | clubs in debt: before → after | wage÷budget p50: before → after | p95: before → after | system cash B: before → after | permanent transfers: before → after |
|---|---|---|---|---|---|
| 1 | 5 → 5 of 310 | 0.95 → 0.95 | 1.02 → 1.02 | 12.2 → 12.2 | 277 → 277 |
| 2 | 15 → 15 of 310 | 1.0 → 1.0 | 1.04 → 1.04 | 17.0 → 17.0 | 273 → 273 |
| 3 | 14 → 14 of 310 | 1.0 → 1.0 | 1.04 → 1.04 | 21.4 → 21.4 | 207 → 207 |
| 4 | 14 → 14 of 310 | 1.0 → 1.0 | 1.02 → 1.02 | 25.8 → 25.8 | 178 → 178 |
| 5 | 11 → 11 of 310 | 1.0 → 1.0 | 1.04 → 1.04 | 29.8 → 29.8 | 217 → 217 |
| 6 | 9 → 9 of 310 | 1.0 → 1.0 | 1.04 → 1.04 | 34.2 → 34.2 | 217 → 217 |
| 7 | 6 → 6 of 310 | 1.0 → 1.0 | 1.05 → 1.05 | 38.6 → 38.6 | 256 → 256 |
| 8 | 5 → 5 of 310 | 1.0 → 1.0 | 1.02 → 1.02 | 42.9 → 42.9 | 320 → 320 |
| 9 | 6 → 6 of 310 | 1.0 → 1.0 | 1.02 → 1.02 | 46.8 → 46.8 | 403 → 403 |
| 10 | 5 → 5 of 310 | 1.0 → 1.0 | 1.02 → 1.02 | 51.2 → 51.2 | 609 → 609 |

#### FM24 everything, West Bromwich

| season | clubs in debt: before → after | wage÷budget p50: before → after | p95: before → after | system cash B: before → after | permanent transfers: before → after |
|---|---|---|---|---|---|
| 1 | 12 → 10 of 310 | 0.96 → 0.96 | 1.13 → 1.02 | 12.2 → 12.2 | 383 → 421 |
| 2 | 20 → 13 of 310 | 1.07 → 1.0 | 1.41 → 1.05 | 16.7 → 17.0 | 327 → 405 |
| 3 | 26 → 16 of 310 | 1.09 → 1.0 | 1.65 → 1.05 | 20.7 → 21.6 | 187 → 371 |
| 4 | 29 → 14 of 310 | 1.1 → 1.0 | 1.97 → 1.02 | 24.3 → 26.1 | 141 → 338 |
| 5 | 37 → 11 of 310 | 1.11 → 1.0 | 2.25 → 1.03 | 27.4 → 30.1 | 165 → 346 |
| 6 | 42 → 9 of 310 | 1.13 → 1.0 | 2.61 → 1.04 | 30.8 → 34.5 | 207 → 348 |
| 7 | 48 → 8 of 310 | 1.13 → 1.0 | 2.86 → 1.04 | 34.2 → 39.0 | 221 → 453 |
| 8 | 51 → 6 of 310 | 1.11 → 1.0 | 3.28 → 1.02 | 37.8 → 43.3 | 287 → 562 |
| 9 | 57 → 4 of 310 | 1.08 → 1.0 | 3.87 → 1.02 | 40.9 → 47.3 | 351 → 799 |
| 10 | 64 → 1 of 310 | 1.13 → 1.0 | 3.86 → 1.02 | 44.4 → 51.8 | 412 → 1013 |
