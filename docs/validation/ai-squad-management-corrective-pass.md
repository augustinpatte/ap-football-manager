# MARKET7.1 — Corrective pass after the independent MARKET7 audit

> **Historical report.** Moved from `docs/APFM_MARKET7_1_CORRECTIVE_PASS.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent source auditor of MARKET7.1.

**Verdict: CONDITIONAL GO** (section 10). The one-a-season limit, the stronger selection, the stale
captain fix and the two guard tests are in and demonstrated. What is not solved is named in section 9: in
seasons after the first the market still has almost no buyers for a surplus player, so reassignments
remain the bulk of the swaps (fewer, and never more than one a club), and the roster-count anomalies
turned out to be a measurement-denominator artefact plus an imported-data over-allocation, not a defect
this mission was allowed to change.

## 0. Baseline and safety

* Required baseline `3053df33dd45ba1f954034f3661c0c07b6ccff86`: confirmed (`git rev-parse HEAD`, branch
  `apfm/main`, clean tree) before any edit.
* Final SHAs: the last lines of this file, written at push time.
* The source FM database `~/apfootballmanager/data/world.db`: SHA-256 `36b6908c…439f7` at the start and at the
  end (unchanged). The scratch world JSON used by every source-backed run
  (`~/apfm-scratch/alpha6-world/apfm-fm24-2026.json`, SHA-256 `41b36c0b…2ea8`) was read only. No installed career,
  installed world or save was opened; the world importer, the loan-return reservation policy and `world.db` were not
  touched (mission 4 is diagnosis only).
* Not touched, as instructed: calendar generation, match simulation, M12, valuation scales, financial policy, the
  authoritative transfer executor (`execute_transfer_with_terms`), `evaluate_transfer_market`'s size.

## 1. Mission 1 — one academy reassignment a club a season

### What the code does now (`transfers/room_making.rs`)

* **Source of truth: the players' saved ledgers.** A reassignment writes a new ledger entry,
  `PlayerMovementKind::AcademyReassignment` (club on both sides, the day, no contract, no fee), through
  `Player::record_movement`, *before* the squad role changes. The limit is read back from those entries:
  `seasons_reassignments` counts the club's entries dated on or after `season_context.transfer_window.opens_on`
  (the window opens once a season; if a world does not say when it opened, every entry counts, which can only make the
  limit stricter). No process-global counter and no measurement log is read by a decision; the room-making statistics
  are still measurement only.
* **Persistence cost: none beyond a JSON variant.** `movement_history` is already one JSON column
  (`player_repo.rs`), the enum is `snake_case`, so `academy_reassignment` needs no SQL column, no migration and no
  `MIGRATION_COUNT` change; an older save has no such entry and loads with the club's allowance unspent. (A build older
  than this one reading a save written after it would drop that player's whole ledger on parse — a downgrade is not a
  supported path.) `record_movement` leaves `provenance.outside_owner` alone for this kind (no ownership change).
* **Last resort after a sale.** `make_room` tries a sale first as before. If the day's cap on completed deals leaves no
  room for a sale (a swap by a sale spends two), the club now *waits* (`Refusal::DailyCapReached`) instead of falling
  through to a reassignment: before, the cap routed the club to the reassignment without a sale having been attempted.
* **Genuinely expendable.** A reassignment candidate must still be one the squad model calls Surplus/Unwanted, outside
  the stored eleven, not on loan, not pending, not protected, floor kept — and now also
  `reassignment_keeps_the_squad_sound`: he is **not among the club's best 18 seniors** (by rating, the existing
  `PLANNING_TARGET_SENIORS`) and his group keeps the **depth the club plans for** without him
  (`group_floor + PLANNING_MARGIN_PER_GROUP`, the same arithmetic the renewal and squad-outlook code use). No absolute
  rating cutoff is used, so a division-1 and a division-4 club are judged against their own squads.
* Sales are untouched (they were already priced by the squad model). The manager's club takes no part (existing tests)
  and the manager's own academy command is not limited (new test).

### Tests (all in `transfers/room_making_limits_tests.rs`, plus domain, db, frontend)

| Scenario | Test |
|---|---|
| a reassignment is written to the ledger, club on both sides, today, contract untouched | `a_reassignment_is_written_to_the_players_ledger` |
| a club that used its season's reassignment makes no second one (signing not made) | `a_club_that_has_used_its_reassignment_this_season_makes_no_second_one` |
| the allowance is one | `the_seasons_allowance_is_one_reassignment` |
| last season's reassignment does not count | `a_reassignment_from_a_previous_season_does_not_count` |
| one made on the window's opening day does count (boundary) | `a_reassignment_on_the_day_the_window_opened_counts_this_season` |
| another club's reassignment does not count | `another_clubs_reassignment_does_not_use_up_this_clubs_allowance` |
| survives save and reload (second sweep from the reloaded game) | `the_limit_survives_a_save_and_reload` |
| sale first: with a taker and a reassignable youngster, a keeper is sold and no allowance is spent | `a_reassignment_is_not_made_while_a_sale_is_possible` |
| cap blocks the sale ⇒ no reassignment instead | `a_club_the_cap_kept_from_selling_does_not_reassign_instead` |
| planned depth: never below it | `a_reassignment_never_takes_a_group_below_the_depth_the_club_plans_for`, `a_player_the_groups_planned_depth_needs_is_essential` |
| best 18 | `a_player_among_the_clubs_best_eighteen_is_essential` |
| ledger entry survives SQLite save and load (fresh reader) | `an_academy_reassignment_entry_survives_sqlite_save_and_load` (db) |
| a reassignment does not end the source's outside owner; a transfer still does | `an_academy_reassignment_does_not_end_the_sources_outside_owner` (domain) |
| manager's command has no seasonal allowance, writes no ledger entry | `the_managers_academy_command_has_no_seasonal_allowance` |
| frontend: the new kind has a label and says "at club", not "from X to X" | `PlayerProfileMovementHistoryCard.test.tsx`, `reportKeys.test.ts` |

One existing test fixture changed, and why: `a_surplus_youngster_with_no_taker_is_reassigned_to_the_academy` had a
club with exactly three keepers (the planned depth) reassign the third. With the depth rule that is correctly refused,
so the fixture now gives the club a fourth keeper; **no assertion was weakened or removed**.

**Red evidence.** The behaviour tests cannot be run against the baseline (the ledger kind did not exist), so the
red runs are mutations of the new code, each restored (run of the `transfers::room_making` tests):

| Mutation | Red tests |
|---|---|
| limit check removed (= MARKET7 behaviour) | `…makes_no_second_one`, `the_limit_survives_a_save_and_reload` |
| ledger entry not written | the ledger test, the reload test, `…makes_no_second_one` |
| season start ignored (count every entry ever) / count nothing before the window | `…makes_no_second_one` (+ reload, previous-season) |
| `>=` → `>` at the window's opening day | `a_reassignment_on_the_day_the_window_opened_counts_this_season` |
| other clubs' entries counted | `another_clubs_reassignment_does_not_use_up_this_clubs_allowance` |
| best-18 check removed / `take(19)` | `a_player_among_the_clubs_best_eighteen_is_essential` |
| planned-depth check removed / margin removed | the two depth tests |
| reassign attempted even when the cap blocked the sale | `a_club_the_cap_kept_from_selling_does_not_reassign_instead` |
| reassignment tried before the sale (sale-first order lost) | `a_reassignment_is_not_made_while_a_sale_is_possible` (+ 8 existing swap tests) |
| `outside_owner` exemption removed | the domain test |

## 2. Mission 2 — transaction safety

### 2.1 The two uncovered guards now have discriminating tests

| Guard | Test | Mutation: guard removed | Real code |
|---|---|---|---|
| daily completed-deal cap for a swap by a sale (`completed + 2 <= max`) | `a_swap_by_a_sale_does_not_go_over_the_days_cap_on_completed_deals` — a rival that provably (hash order asserted) buys first leaves one of the day's two deals; the swap must not be made and the day ends with one deal, not three | **red** (also `+2`→`+1`: red) | green |
| `is_worth_it` before a club gives up a place | `a_club_gives_up_no_place_for_a_signing_that_adds_nothing` — a full club under the floor up front would take any striker as a body (the waiver), but a 50-rated striker adds nothing; control `the_same_club_makes_room_for_a_striker_who_improves_its_side` (60) | **red** (guard bypassed) | green |

(The second guard only matters in the waiver branches of `BuyerTurn::sporting_case` — a group under the floor, or a thin
group — which is why the first fixtures I tried, outfield or keeper signings that the model valued anyway, did not
discriminate; the striker fixture does.)

### 2.2 "A sale completes, then the signing fails" — reachable?

**Not reachable from the market as the code stands; no code was changed (the executor is unchanged, no rollback was added).**

The signing is rehearsed before the sale (`purchase_refusal_but_for_a_place`), the sale completes, then the signing is the
executor's. The sale can change the executor's verdict on the signing only through:

1. **the buyer's place** — the sale frees exactly the one place the rehearsal found missing (candidates exclude loans,
   pending registrations and players moved today);
2. **the buyer's cash and wage bill** — a departure only brings a fee in and takes a wage off;
3. **the signing's own club's squad floor** — if the taker is the signing's owner it has one *more* player, never fewer;
4. **the daily cap** — the swap is only attempted when two deals fit under it;
5. **the board's wage policy, the one non-monotone rule.** `wage_policy_allows_projection` changes regime at the wage
   budget: at or under it a contract may take the bill to 110 % of the budget; over it, only to the bill plus a grace
   (`max(3 %, 25 000)`). A club taken from over its budget to under it by the sale could in principle see a verdict
   turn round. It cannot happen because the AI buyer's own books (`BuyerTurn::can_close` → `SigningBooks::can_carry`,
   ceiling `AI_WAGE_CEILING_PCT = 100`) admit a signing only while *bill + the new wage ≤ the budget*: a club over its
   budget never chooses a signing, so never sells for one, and a club under it stays in the same regime after the sale.

Regression tests pinning the argument (the wage leg is the only leg pinned by a mutation; the cash and floor legs rest on
the reading above and on the happy-path test):

* `a_signing_that_fits_the_wage_budget_to_the_penny_follows_its_sale` — bill + the new wage = the budget exactly: the
  swap completes. Red if `can_carry`'s `<=` becomes `<` (reviewer's mutation `>`→`>=`).
* `a_club_over_its_wage_budget_sells_nobody_for_a_signing` — one over: nothing is sold or signed. **Red when the
  `can_carry` check is removed** (I ran that mutation: the test fails).
* `the_club_that_takes_the_keeper_may_be_the_club_the_signing_comes_from` — the taker is the signing's owner: both
  halves complete.

The harness logs `signing_failed_after_room` and `sale_refused_by_transfer`: **0 in every one of 27 FM24 seasons and
the generated seasons**, as in MARKET7.

### 2.3 One refused execution, and why it is not this

Seed 2, season 1 of the FM24 run shows one refused purchase, `be.error.squadFloor.wouldLeaveShort` (goalkeepers).
I traced it with a temporary print (removed): it is an **ordinary purchase with no departure**, refused because the
same seller's other goalkeeper had been bought by another club the same day (also an ordinary purchase, not a
room-making sale). The shortlist was built before the first deal; the executor refused atomically (nothing moved, no
money). It is deterministic (it reproduces in the final run), is a pre-existing class (two same-day purchases from one
seller's thin group), and it did not appear in the OFF or the MARKET7 runs because the worlds diverge. Left alone:
P2, section 9.

## 3. Mission 3 — the stale captain after the manager's academy command

`set_player_squad_role_internal` (`commands/squad.rs`) removed the player from the eleven only. It now calls the team's
existing `Team::remove_player_references` (the one cleanup the market already uses), so a player sent to the academy
cannot stay captain, vice-captain, penalty, free-kick or corner taker, nor keep a function or a training-group seat.
The rest of the squad selection and the tactics are untouched.

* `registering_a_player_with_the_academy_leaves_no_stale_squad_role_reference` — red before the fix (old line restored:
  both tests fail: `player_roles`/captain left behind), green after.
* `registering_one_player_with_the_academy_keeps_the_other_squad_roles` — red before, green after (a different
  captain and the formation are untouched).
* The MCP squad tool shares this seam (`mcp_server/tools_impl/squad.rs` calls `set_player_squad_role_internal`).
* A behaviour change worth knowing: promoted back later, he does not get his function or group back.

## 4. Mission 4 — the FM24 roster anomalies, measured

Measured by `season-harness/tests/diagnose_fm24_roster_counts.rs` (new, `#[ignore]`d, read-only): seeds 1/2/3, three
seasons, release, the scratch world JSON. Logs: `~/apfm-scratch/market71/diagnose*.log`. Identical on all three seeds
at initialization.

### 4.1 Denominators

| | |
|---|---|
| clubs in the world (`game.teams`) | **310** |
| in the player's scope (active competitions) | 18 (17 AI) |
| outside the scope (they shop on their review weekday) | 292 |
| `team_id`s carried by players that are **no club of the world** | **545** |
| players | 16 609 (seniors 12 654, academy 3 955; 3 189 with no club) |

### 4.2 Histograms (registered seniors per club, `squad_role = Senior`, not retired, `team_id` = the club)

Initialization (seniors 12 654):

| set | 0 | 1 | 2–5 | 6–14 | 15–29 | 30 | 31+ |
|---|---|---|---|---|---|---|---|
| the 310 clubs | 0 | 0 | 0 | 0 | 216 | 12 | **82** |
| 17 AI clubs of the scope | 0 | 0 | 0 | 0 | 17 | 0 | 0 |
| 292 clubs outside the scope | 0 | 0 | 0 | 0 | 198 | 12 | 82 |
| the 545 ids that are no club of the world | 1 | **307** | 217 | 20 | 0 | 0 | 0 |

First transfer-window day (seniors 12 744: about 90 academy players became seniors between the two snapshots):
310 clubs: 15–29 = 211, 30 = 17, 31+ = **82**; scope AI clubs 17 × 15–29; the 545 ids unchanged. Exact histogram of
the clubs over the limit at initialization: 31:12, 32:5, 33:8, 34:5, 35:7, 36:2, 37:8, 38:7, 39:2, 40:4, 41:3, 42:4,
43:2, 44:4, 45:2, 46:3, 47:2, 49:2 (sum 82), **all outside the scope**.

By the registration gate's own rule (registered + the places promised to seniors out on loan) **163** of the 310 clubs are
over 30 at initialization (82 by registration alone, 81 more only because of seniors on loan).

### 4.3 "≈ 95 clubs above 30" versus "307 clubs with one registered senior"

* **"307 clubs with one registered senior" is not about the 310 clubs.** It is the `1: 307` bucket of the earlier
  harness histogram, which keyed on every `team_id` a player carries: 307 of the **545 ids that match no club in
  `game.teams`** hold exactly one senior (217 hold 2–5, 20 hold 6–14, one holds none). Those are source-database clubs
  outside the imported world whose few players are in the game; they are neither shopping nor registering
  anyone. Same at initialization and on the first window day, same on every seed. **A denominator artefact in the report,
  not an import defect in the 310 clubs** (among the 310 clubs no club has fewer than 15 seniors). Whether those 545 ids
  should be in the game's player table at all is an importer/registry design question (section 9), not changed here.
* **"≈ 95 clubs above 30"**: the clean figure is **82** clubs over 30 (all outside the scope), plus 12 at exactly 30 at
  initialization (94 at-or-over; 99 on the first window day). I cannot reproduce 95 under any single classification;
  the audit's wording was a rounded at-or-over count. Cause of the 82: the importer registers every non-academy squad
  member of a source club as a senior (source squads of 31–49 players), so those clubs open over a 30-place limit the
  source does not have. **Real import characteristic, not a market bug**; the market respects it (no new violations).
* The two figures are therefore different snapshots of different sets (clubs of the world vs. ids outside it) and
  different classification rules (over 30 vs. exactly one).

### 4.4 The ≈ 40 new crossings in the second season

Crossings of 30 by any club of the world between two consecutive days (none are in the scope):

| seed | season 1 | season 2 | season 3 |
|---|---|---|---|
| 1 | 2 | **41** | 0 |
| 2 | 3 | **42** | 4 |
| 3 | 3 | **39** | 2 |

* **Every one of the 136 crossings in the nine seasons (three seeds) is the return of a loaned-out senior whose place the registration
  gate was already holding** (cause classified by state: out on loan the day before, back with his owner today). The
  loan-return path is therefore the *trigger* of all of them.
* **In every one of them the gate was already over 30 the day before** (registered + promised places), so the return does
  not create the over-allocation, it exposes it. In season 2, 34–36 of the ~40 happen on one day, 2027-07-01 (loans from
  the opening season end together), and **all of the crossing clubs were already over the limit by the gate's rule when the
  career opened** (41/41, 42/42, 39/39). So the root is the imported world's over-allocation (registered seniors plus
  seniors loaned out above 30), carried forward — not the loan-return reservation policy, which does what it was built
  to do (it reserves the place). The ~2–4 a season in other seasons are the same mechanism on clubs that became over
  through the same reservations.
* The new code changes none of it: OFF shows 42/40/43, MARKET7 44/40/37, MARKET7.1 41/42/39.

**Recommendation for the next mission** (not done: the brief forbids it): make the world importer or the opening
registration normalise a club's senior list to the limit counting loaned-out places (demote the lowest, or register the
surplus with the reserve list), rather than touching the loan-return hold. The experiment `APFM_TRIM_AI_LISTS` already
in the harness shows the effect of opening at 29.

## 5. Mission 5 — measurements

FM24 world (310 clubs), seeds 1/2/3 × 3 seasons, release; "OFF" = room-making switched off, "MARKET7" = the pushed
`3053df33` binary, "MARKET7.1" = this work. Same harness, same inputs, same definitions; all three FM24 runs back to back
in the final batch (timings comparable). Totals over three seeds and three seasons, between AI clubs only:

| | OFF | MARKET7 | **MARKET7.1** |
|---|---|---|---|
| permanent transfers (completed sales) | 896 | 1 369 | **1 256** |
| season 1 / 2 / 3 (seeds 1·2·3) | 70·63·90 / 99·96·110 / 123·112·133 | 152·133·150 / 142·148·156 / 162·162·164 | **130·129·126 / 164·129·121 / 151·146·160** |
| of which room-making swaps (sale + signing) | 0 | 357 | **252** |
| …by sale of the departing player | 0 | 81 | 78 |
| …by academy reassignment | 0 | 276 | **174** (−37 %) |
| loans started | 1 010 | 1 125 | 1 106 |
| free-agent signings | 8 949 | 8 937 | 8 879 |
| releases | 15 324 | 15 194 | 15 216 |
| club-days over the 30-senior limit (the world's) | s1 4 830·4 781·4 859 | 4 800·4 808·4 854 | 4 778·4 778·4 844 |
| new crossings of the limit s1 / s2 / s3 | 8 / 125 / 7 | 4 / 121 / 3 | 8 / 122 / 6 |
| mean top-18 rating before rollover (s1 / s2 / s3, mean of seeds) | 73.027 / 75.235 / 75.897 | 73.032 / 75.254 / 75.926 | **73.034 / 75.256 / 75.904** |
| AI market sweep time (sum) | 69.4 s | 81.0 s | **82.6 s** (+19 % over OFF, +2 % over MARKET7) |
| cash ≠ journal clubs / transfer-fee posts net / duplicate same-day transfers | 0 / 0 / 0 | 0 / 0 / 0 | **0 / 0 / 0** |
| harness `Invariants` violations (3 seeds) | 0 | 0 | **0** |
| executions refused | 0 | 0 | 1 (section 2.3, ordinary purchase) |
| signing failed after room / sale refused by transfer | – | 0 / 0 | **0 / 0** |

OFF equals the earlier ALPHA6.1/MARKET7 baseline in every cell (70/63/90, 99/96/110, 123/112/133): the code is
behaviour-neutral with room-making off.

**Reassignment frequency, read from the saved ledgers:** 17·17·18 (s1), 25·23·26 (s2), 17·16·15 (s3) — each by a
*different* club — **most by one club in one season: 1; clubs with more than one: 0** in all nine seasons.
Reassignments at the manager's club: **0** (ledger count). MARKET7 had 32·29·35 / 26·31·38 / 23·34·28.

**Honest reading.** The per-club limit does what it says, and total reassignments fall by a third, but the *share* of
swaps that are reassignments stays high after season 1 (season 2: 74 of 81, season 3: 48 of 57), because there is
still nobody with a place to buy a surplus player (the loan-hold keeps 120–135 clubs full a day). Squad quality is
unchanged (top-18 within 0.03 of both MARKET7 and OFF; the extra transfers do not make squads
better, as in MARKET7), and permanent transfers are 40 % above OFF (MARKET7: 53 %). Volume is bounded by one swap a club a
season, which is a sporting constraint, not a target.

**Generated world** (440 clubs, 3 seeds × 3 seasons): permanent 62/36/34, 25/41/24, 203/222/218, **identical with
room-making on and off and identical to MARKET7**; senior-limit violations 0, full clubs 0, 0 swaps, 0 invariant
violations, sweep 210.7 s (209.1 s with room-making off). No regression.

No unsolicited change involving the manager's club: the ledger shows no reassignment at it, no incoming offer was
completed without the manager, and the existing `the_managers_club_takes_no_part_in_making_room` test passes.

## 6. Gates run

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | clean |
| `cargo test --locked --workspace` default | **5 769 passed, 0 failed**, 161 ignored (the harness studies, incl. the new diagnosis) |
| `cargo test --locked --workspace --features mcp` | **5 856 passed, 0 failed**, 161 ignored |
| db: `an_academy_reassignment_entry_survives_sqlite_save_and_load`; domain: the outside-owner test | green (included above, plus a focused re-run after the last test edits) |
| frontend `npm test` | 3 581 passed, 4 skipped (399 files) |
| `npm run build` (tsc + vite), `npm run lint` (3 pre-existing infos), `npm run format:check`, `npm run knip` | pass |
| `vitest run src/i18n` | 37 passed |
| source-backed harness runs with the `Invariants` suite (FM24 ×3 configurations, generated) | 0 violations |

Reviewers run on the diff: `ofm-architecture-reviewer`, `ofm-test-reviewer`, `ofm-dedup-reviewer`, `i18n-auditor`.
The GUI was not run (a label and a squad-command cleanup changed; no layout).

## 7. Reviewer findings and disposition

| Finding | Disposition |
|---|---|
| test: `a_reassignment_is_not_made_while_a_sale_is_possible` was vacuous (depth guard alone refused) | fixed: a fourth keeper; the reorder mutation is now red |
| test: `>=`→`>` at the window opening day survived | fixed: boundary test |
| test: `take(19)` survived | fixed: test uses the first midfielder outside the eighteen |
| test: outside-owner exemption untested | fixed: domain test |
| test: SQLite round trip missing | fixed: db test |
| test: two scenarios in one test | fixed: split (limit / previous season / allowance constant; weak / useful striker) |
| test: cash and floor legs of the unreachability argument not mutation-pinned | **stated in 2.2**; not tested further |
| arch/dedup: `reassignments_since` wider than needed, `.rev()` no effect, `NoReassignmentLeft` doc wrong | fixed |
| dedup: the group-depth rule is now written in `room_making`, `ai_contracts::needed_for_depth` and `squad_outlook` | **not consolidated** (would touch the renewal/outlook code): named for epic #589 |
| dedup: register-with-academy written twice (manager command, AI), age gate and role flip duplicated, floor check differs | **not consolidated**: named for #589 (a shared `ofm_core` function would need the ledger entry to be a caller's choice) |
| dedup: the diagnosis hard-codes `LIMIT = 30` (also in five other harness files) | accepted: a diagnosis must not depend on the production computation it checks; named |
| i18n: Italian "Iscritto all'academy" (the file's own term is "settore giovanile"), de/ru/cs say "transferred" where others say "registered" | advisory, not changed |
| arch P2: the season boundary is `opens_on`, derived from the league's earliest fixture; a mid-window fixture reschedule would move it | **open** (nothing in the repository moves fixtures mid-window) |

## 8. Files changed

* `crates/domain/src/player.rs` — `PlayerMovementKind::AcademyReassignment`.
* `crates/domain/src/contract_ledger.rs` — that kind is not an ownership change (`outside_owner` kept) + test.
* `crates/ofm_core/src/transfers/room_making.rs` — the season limit, ledger write, sale-first on a capped day,
  `reassignment_keeps_the_squad_sound`, two refusals, one statistic.
* `crates/ofm_core/src/transfers/room_making_limits_tests.rs` (new), `room_making_tests.rs` (helpers `pub(super)`; one
  fixture gets a fourth keeper), `transfers/mod.rs` (registers the test module).
* `src/commands/squad.rs` — manager's command uses `Team::remove_player_references`; three tests.
* `crates/db/src/repositories/player_repo.rs` — one SQLite round-trip test.
* `crates/season-harness/tests/measure_ai_market_volume.rs` (ledger-read reassignment counts per club and at the
  manager's club), `crates/season-harness/tests/diagnose_fm24_roster_counts.rs` (new, mission 4).
* Frontend: `src/store/types.ts`, `PlayerProfileMovementHistoryCard.tsx` (+ test), `reportKeys.test.ts`, and the 12
  locale files (`playerProfile.movementAcademyReassignment`, `fastForward.report.cause.academy_reassignment`).
* This document.

## 9. Remaining issues

**P0:** none known.

**P1**
1. The market's second-and-later seasons are still dominated by reassignments (84–91 % of swaps) because no club has a
   place to take a surplus player; the root is the imported over-allocation + the loan hold (section 4.4). The next
   mission's job is the opening registration, not another market rule.
2. `evaluate_transfer_market` is still ~766 lines (pre-existing, named for #589; instructed not to refactor here).

**P2**
3. The 82 clubs that open over 30 seniors and the 163 over by the gate's rule (importer registers whole source squads
   as seniors) — diagnosed, not changed (brief).
4. The 545 team ids on players that are no club of the world — a registry/importer question; harmless to the market,
   misleading to counts (the reports should key on `game.teams`).
5. One refused ordinary purchase in nine FM24 seasons (two same-day purchases from one seller's thin group): clean
   refusal, no mutation.
6. The season boundary reads `transfer_window.opens_on` (derived from the earliest fixture of the user's league).
7. Duplicates named for #589 (section 7); the unreachability argument of 2.2 is mutation-pinned for the wage leg only.
8. A reassignment's wage is left on the books of the club (it costs nothing in the model) — unchanged from MARKET7.
9. GUI not operated.

## 10. Verdict

**CONDITIONAL GO.** Established: a club never makes more than one academy reassignment a season (ledger-read, survives
reload, 0 clubs over one in nine seasons), reassignments need an expendable player outside the club's best 18 with the
planned depth intact, a reassignment is only ever a last resort after a sale attempt, the manager's club and academy
command are unaffected, the two uncovered guards fail when removed, the stranded-departure sequence is unreachable and
pinned, the stale captain defect is fixed with a regression test, no new violation, duplicate, cash inconsistency or
room-making execution failure appears in 27 FM24 and 9 generated seasons, and the roster anomalies have a verified,
reproducible diagnosis (`diagnose_fm24_roster_counts`). Not established: that the market after season 1 is healthy —
it is bounded, not repaired, until the opening over-allocation is normalised (a separate mission).

## 11. How to reproduce

* Build and keep the binaries: `cargo test --release -p season-harness --test measure_ai_market_volume --test
  diagnose_fm24_roster_counts --no-run`.
* `APFM_WORLD_JSON=~/apfm-scratch/alpha6-world/apfm-fm24-2026.json APFM_SEEDS=1,2,3 APFM_SEASONS=3 <binary>
  --ignored --nocapture`; `APFM_ROOM_MAKING=0` for OFF, `APFM_GENERATED=1` for the generated world.
* Logs: `~/apfm-scratch/market71/` (`final-fm24-on.log`, `final-fm24-off.log`, `final-market7-fm24-on.log`,
  `final-gen-on.log`, `diagnose3.log`).

---

Pushed to `origin/apfm/main` by a normal fast-forward from `3053df33`: code commit `ac91596073fc529d1df2dd842c6c03ae75e16b45`, document commit below. Source database SHA-256 re-read at the end: `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7` (unchanged).

Final SHA: `300606ed7111b698bdfe55d9b9e9899f2bf80dff` (the document commit; the commit that records it follows).
