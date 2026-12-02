# FINAL15.1 — regression closure (PARTIAL: stopped at an owner decision)

Baseline `751afb892d641dd8e4d746b55f6305a7a6c39cf8` on `apfm/main`. **This mission is not finished.** Mission A is diagnosed and its
lifecycle repaired; one assertion needs an owner decision (§A.5). Missions B and C are partly or wholly undone (§B, §C), the final gates
(§E) were not run as a set, no reviewer was run, and **no `.app` or DMG was rebuilt**. Nothing was pushed. No 3D, no gameplay module, no
production Rust was changed: every change below is a test, a harness, or a document.

## 0. Verdicts

| Area | Verdict | Reason |
|---|---|---|
| Squad and population sustainability | **CONDITIONAL — owner decision** | the four failures are one fixture defect, repaired on the production lifecycle with every threshold unchanged; the strict "no emergency top-up ever fires" assertion is not a property the game keeps (§A.5) |
| AI financial integrity | **NOT SETTLED** | `WageWatch::after_day` now has direct tests and the acceptance command exits non-zero on a systemic failure; the decision-level instrumentation of the signing path was **not built** (§B) |
| Transfer commitments | **GO** | the 20 % ceiling beside a carried deal, and no compounding after a failed deal, are tested and mutation-checked (§D) |
| Post-match experience | **NOT DONE** | `PostMatchScreen` was not mounted (§C) |
| Automated acceptance | **NOT RUN as a set** | only the targeted suites below were run |
| Local macOS packaging | **unchanged from FINAL15** | nothing rebuilt; no production code changed since `dd74e638` |
| Native owner acceptance | **NOT VERIFIED** | the window was not operated |
| Combined 2D product readiness | **no change from FINAL15: CONDITIONAL GO for the owner's local playtest** | nothing here makes it worse; the open P1 is now understood |

## A. The four squad-floor failures

### A.1 One cause, one assertion

Reproduced in 16 s (`cargo test -p ofm_core --release --test squad_floor_seasons`): the same four tests fail, all at the common
assertion in `play_seasons_watching` ("below the floor after season N", seed 7, season 10, one forward short). That assertion aborts the
run, so I evaluated every other assertion of the four tests on the old lifecycle without aborting (five seeds, twelve seasons):

| seed | floor assertion fails in seasons | population band | free-agent band | senior band | youth rule | AI emergencies |
|---|---|---|---|---|---|---|
| 7 | 10, 11 | ok | ok | ok | ok | 3 |
| 19 | none | ok | **fails (season 11)** | ok | ok | 0 |
| 42 | 11 | ok | ok | ok | ok | 8 |
| 5 | 10, 11 | ok | ok | ok | ok | 3 |
| 11 | 11 | ok | ok | ok | ok | 12 |

So the common floor assertion is the failure on four of five seeds, an independent population assertion (free agents flooded) also fails on
a fifth, and the youth rule passes only vacuously (every club was in debt both times, which the rule excuses).

### A.2 The fixture's lifecycle was not a career (the cause)

The fixture builds a `Game` by hand with one legacy league, advances 365 days and calls only `apply_season_end_squad_turnover`. The production
rollover (`advance_to_next_season` → `process_end_of_season`) also pays prize money, runs the annual AI wage-budget review, regenerates the
competitions for the new season, rebases wage budgets and renews every transfer envelope. Measured on the same world (seed 7), AI clubs' cash by
kind, millions:

| season | fixture lifecycle | production rollover on the same hand-built world |
|---|---|---|
| 0 | matchday +166.5, wages −159.1, sponsorship +52.0, upkeep −23.5 → **+36** | matchday +160.3, prize +12.4, wages −88.4, sponsorship +29.0 → **+91** |
| 1 | **matchday 0, prize 0**, wages −160.8, sponsorship +52.0 → **−109** | matchday +181.6, prize +12.5, wages −168.3, sponsorship +56.8 → **+57** |
| 2, 3 | −92, −46 | (not captured) |

After season 1 the legacy league had `done=240 scheduled=0` and was never renewed: **no club had a match in seasons 2–12**, so none had matchday or
prize income. By season 2 all 16 AI clubs were in debt (−117 M in all, −194 M at the worst).

### A.3 Forward depletion, season by season (fixture lifecycle, seed 7)

| season | senior fwd | academy fwd | market-free fwd | solvent AI clubs | free-agent signings | expiries | renewals |
|---|---|---|---|---|---|---|---|
| 0 | 81 | 12 | 13 | 15/15 | 7 | 5 | 1 |
| 1 | 83 | 11 | 11 | 5/16 | 4 | 0 | 6 |
| 2 | 76 | **1** | 22 | **0/16** | 3 | 2 | 3 |
| 4 | 56 | 0 | 26 | 0/16 | 26 | 6 | 5 |
| 6 | 46 | 0 | 16 | 0/16 | 17 | 15 | 0 |
| 8 | 48 | 0 | 4 | 0/16 | 19 | 13 | 5 |
| 9 | 47 | 1 | **0** | 0/16 | 21 | 14 | 3 |
| 11 | 39 | 0 | 0 | 0/16 | 21 | 21 | 6 |

Mechanism: insolvent clubs cannot renew, cannot take an academy intake beyond the floor (academy forwards 12 → 0 by season 3) and cannot sign
except through the floor's waiver; expiries (6–22 a season) and retirements outrun the signings the waiver allows, and the free-agent forwards
that sat unsigned for years age out of the pool (market-free forwards 26 → 0 by season 9). The club that fails holds −15 M with a 14 610-a-week
bill: it is the debt of ten years of no income, not of a wage decision. The ~15 M figure is therefore explained by the fixture, not by the strict law.
(The same run's national-pool fillers, 650–1 300 `np-` free agents the world-cup machinery creates, are excluded from the market by
`Player::is_national_pool_filler` and are not supply; they are excluded from the census.)

### A.4 What does and does not change the result

| run (seed 7, twelve seasons) | free-agent supply | clubs in debt | forwards short at a season end |
|---|---|---|---|
| old fixture lifecycle | 40–176 market-free | 11 → 16 of 16 | seasons 10, 11 |
| **same hand-built world, production rollover** | **44 → 28–68 market-free (unchanged)** | **0** | **none** |
| `begin_career` world, production rollover | 26–70 market-free | 0 | none |

Supply was not enlarged: the middle row keeps the fixture's own free-agent pool and differs only in the lifecycle. The old AI wage grace was not
reintroduced. The strict renewal law exposed a defect in the **fixture's lifecycle**, not in the development model or the production financial lifecycle.

### A.5 Corrective changes, and the one open decision

`crates/ofm_core/tests/squad_floor_seasons.rs`:

* `career_world(seed)` opens the same seeded compact world the way the app does (`career::begin_career`); `play_one_season` plays days until
  `is_season_complete`, then `advance_to_next_season`, holding the manager's seat as the season harness does. The censuses count only the club world
  (`is_in_the_club_world`: not retired, not a national-pool filler; free agents are `is_on_free_market`).
* Every threshold is unchanged. Measured under the new lifecycle on eight seeds: active players 442–528 from 432 (band 389–605), 23–75 free agents
  (band 16–192), 16–29 seniors a club (band 15–30).
* The old lifecycle survives as `an_income_starved_world_runs_short_without_making_players_or_money_up`: every day finishes, nobody is created but by a
  season end's intake, the cash journal still matches every club's cash, and a club the market cannot fill is *reported* by the floor.
* Negative control `the_sustainability_check_notices_when_the_supply_is_cut`: with the season's intake removed and the market emptied, twelve seasons fail
  on the floor message.
* `the_same_properties_hold_on_independent_seeds` (23, 31, 64, 101, 2026, none of them used in the diagnosis): floor, population and no *unfilled* emergency.
* Result: **all 12 tests pass** (83 s release). Not yet re-run as one gate in debug.

**The open decision.** On fresh seeds the strict assertion "no emergency top-up ever fires" (kept, unchanged, in the three tests that carried it) is not
true of the production lifecycle: seed 2026 had one on 2034-07-05, and on 16 further seeds (401–416) five runs had one (the other five came from a first sweep of twelve seeds). All 11 events I caught share a shape:
a **one-player group gap on or just after 30 June / 1 July**, filled the same day from the market (`unfilled: []` every time), the season-end floor held on
every run. Mechanisms seen: two contracts of one group ending the same day (two keepers on 5 Jul), an expiry plus a loan return (forward, 30 Jun), and a
loaned-in player going home (the planner's horizon reads the parent contract's end, not the loan's end). The planner cannot pre-sign when the board's policy
refuses the wage until the club is actually below the floor, which is when the waiver applies. That is by design, not a supply failure, but it means the three
strict assertions can fail on about a quarter of runs (the full file passed on both whole-file runs, and one fresh seed failed it). I proposed restating them to
"no emergency goes unfilled" (the assertion `an_income_starved…` and the independent-seeds test already use) and was blocked from editing existing assertions
without your say-so, which is the right call under this brief. **Choose one:** (a) restate to "no unfilled emergency" and record the rate; (b) keep them strict and fix
planning's look-ahead (loan end dates; cover for same-day expiries), which touches AI market behaviour and would need a long-career re-validation; (c) leave them
red/flaky and decide later.

## B. The signing path

Done: `WageWatch::after_day` now has nine direct two-day `Game` tests (`economic_health::wage_watch_tests`): a signing by a club at its budget and in debt is
reported with the books it decided under and is a breach; a signing within budget is not; a replacement signed the day a contract ends is not a rise; the manager's
club is never judged; a budget rebased during the day is not the one the club decided under; a signing on the day of a floor top-up is an emergency, not a breach;
a renewal raise past budget is a breach; a rise is reported on its day only; the historical collapse is a systemic failure and a healthy run is not.
**Mutation-checked:** dropping the net-bill filter fails the replacement test; reading today's budget fails the rebase test. `career10` now exits with status 3 when
the economic-health verdict fails (it only printed before); the per-decision breach lines are deliberately not in that status until they are known to be genuine.

**Not done:** the decision-level instrumentation (pre-decision bill, budget, cash and pending commitments, the authoritative verdict and the emergency authorisation
for free-agent signings, permanent transfers, loans, graduations, floor repairs and renewals) was not built, so the 830–970 signings a season remain unclassified and the
hard invariant is **not demonstrated** for the signing path. One reading from this mission's evidence, unconfirmed: in the starved fixture clubs in debt still signed
15–26 free agents a season while only 3 floor top-ups were recorded, so planning's `required` path (the floor waiver applies when the club is below the floor "now") signs
without a top-up record, and the observer's ±1-day top-up window would call those routine signings. That is a candidate false-positive source, not a finding.

## C. Post-match visual acceptance — not done

`PostMatchScreen` was not mounted and no replay with a substitution was exported. It remains covered by its component tests and the Rust `playable_journey` tests (FINAL15 §3.2).

## D. Acceptance gaps

1. **20 % ceiling beside a carried deal:** `the_revenue_ceiling_binds_the_discretionary_envelope_and_not_the_carried_reservation` (new budget = 20 % of recurring income + the
   reserved fee; the fee charged once; exactly the ceiling left). Fails when the ceiling is removed from `envelope()` (mutation run, restored).
2. **No repeatable exploit:** `a_deal_that_falls_through_does_not_carry_its_reservation_into_the_next_rollover` — the leftover reservation of a failed deal is released at the
   next renewal, so the cost stays at most one fee once per rollover.
3. **`docs/MCP_SERVER.md`:** already lists all 95 catalog tools in 15 categories (a test, `tools.rs:2476`, reads it); only the index line in `CLAUDE.md` said 89, now 95.
4. **Linux MCP e2e:** not run: no authorised Linux CI environment is available here. The limitation stands (needs an X server, FINAL15 §4.3).
5. Release-data protections untouched: no production code, database or save was changed or opened; the source `world.db` was not touched.

## E. Gates actually run on the working tree

| gate | result |
|---|---|
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | clean |
| `cargo clippy --locked -p ofm_core -p season-harness --all-targets -- -D warnings` | clean |
| `cargo test --locked -p ofm_core --release --test squad_floor_seasons` | 12 of 12 (twice: 11 of 11 before the independent-seed test was added) |
| `cargo test --locked -p ofm_core --lib envelope_rollover` | 13 of 13 |
| `cargo test --locked -p season-harness --lib wage_watch_tests` | 9 of 9 |
| full default / MCP Rust workspace, source-backed, frontend, build, lint, knip, i18n, visual | **not run in this pass** |
| reviewers (`ofm-test-reviewer`, `ofm-architecture-reviewer`, …) | **not run** |
| `.app` / DMG | **not rebuilt**; FINAL15's artefacts at `dd74e638` stand, and no production code has changed since |

Unavailable here: the Linux MCP e2e (X server). Not run for want of capacity, not for want of an environment: everything else in the table.

## F. Evidence and reproduction

The diagnostic that produced §A is kept outside the repository, with its logs: `~/apfm-scratch/final15_1/squad_floor_diag.rs` (ignored tests: `forward_population_by_lifecycle`,
`forward_flows`, `cash_by_kind_per_season`, `which_assertions_fail_on_the_old_lifecycle`, `catch_emergencies`; `FLOOR_LIFECYCLE=fixture|fixture-rollover|career`, `FLOOR_SEEDS=…`).
To run it, copy it to `src-tauri/crates/ofm_core/tests/` and `cargo test -p ofm_core --release --test squad_floor_diag -- --ignored --nocapture`.

Owner launch commands are unchanged from FINAL15 §7 (`open "src-tauri/target/release/bundle/macos/AP Football Manager.app"`).

## G. Remaining

P1: §A.5 decision. P2: §B decision-level instrumentation; §C post-match page; the planner's loan-end look-ahead; the final gates, reviewers and a rebuild once those settle.
