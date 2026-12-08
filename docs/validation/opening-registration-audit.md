# DATA8 — Opening squad and registration integrity

> **Historical report.** Moved from `docs/APFM_DATA8_OPENING_REGISTRATION_AUDIT.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent source auditor of DATA8 + CALENDAR8.

**Verdict: see section 12.** This mission closes the weakness MARKET7.1 diagnosed and refused to touch: the
imported 310-club world opens with clubs holding more registered seniors (and more promised places) than the
30-place senior list allows. It does so without deleting a player, touching a contract, cancelling a loan or
calling an adult an academy player.

## 0. Baseline and safety

* Required baseline `4a8191d7d9a3dd40cdbf181b10135abdd9eb51fb` on `apfm/main`, clean tree: confirmed before any edit.
* Source FM database `~/apfootballmanager/data/world.db`: SHA-256 `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7`
  at the start and at the end (section 10). The scratch world JSON every run reads
  (`~/apfm-scratch/alpha6-world/apfm-fm24-2026.json`, SHA-256 `41b36c0b…2ea8`) and the scratch copy of `world.db`
  were read only. No installed database, installed career or personal save was opened or written.
* Baseline binaries are kept, never rebuilt in place: `~/apfm-scratch/data8/baseline-bin/*_BASELINE_4a8191d7`
  (`measure_ai_market_volume`, `diagnose_fm24_roster_counts`, `measure_fixture_delays`, and the oracle test
  built from the DATA8 harness against the baseline code, `data8_opening_registration_BASELINE_CODE`).

## 1. Root cause, from source

### 1.1 The path from the source database to the first playable day

| Step | Where | What happens to a squad |
|---|---|---|
| Source | `world.db` (`fm24-adapter/src/source.rs`) | a player has a **contract club** and a **registered team** (a club and a slot; slot 0 is the first team, higher slots are reserve and youth sides). Real first teams hold 31–49 players. |
| Placement | `fm24-adapter/src/placement.rs` `role_at` | registered in slot 0 (or past the academy age) → `SquadRole::Senior`; a reserve or youth slot within the academy's age → `Youth`. **Nothing counts the senior list.** |
| Conversion | `fm24-adapter/src/pipeline.rs` `enforce_squad_roles` | writes those roles into the world JSON. |
| World build | `ofm_core::world::build::build_game_from_imported_world` → `generator::normalize_imported_world_for_career_start` | staff generated, cash floored; **no registration step existed**. |
| Opening academy repair | `generator::repair_opening_youth_academies` | runs only when no academy exists; unrelated. |
| Career init / first day | `career::begin_career`, squad floor top-up | only *adds* players to a club under the floor; nothing ever takes one off a list. |
| The gate | `transfers::registration::signing_place_refusal` | counts `Senior` players at the club, the places promised to deals waiting to register and to **own seniors out on loan**. It refuses *new* registrations; it cannot repair a list that opens over the limit. |

So the importer wrote the source's first teams as 30-place lists, and the limit was only ever applied to
*changes*. A club that opened over the limit stayed over it, and the loan-return reservation (correctly) kept
every place a lent senior held, so a returning loanee crossed the limit on the day he came home (MARKET7.1 found
136 such crossings in nine seasons).

### 1.2 The concepts, kept apart

| Concept | Field | Notes |
|---|---|---|
| contractual ownership | `Player::contract_club_id()` (the parent while on loan) | never changed by registration |
| current playing club | `team_id` | |
| senior registration | `squad_role == Senior`, `team_id` = club, not retired | what the gate counts |
| academy | `squad_role == Youth` | age-limited (21) |
| **not registered** (new) | `squad_role == Unregistered` | contracted, owned, not on the list |
| active loan | `active_loan` (parent, borrower) | |
| reserved return place | senior out on loan **and** `active_loan.return_place_held` (new, default true) | the place the parent holds for him |
| pending registration | `transfer_offers` / `loan_offers` in `PendingRegistration` | counted by the gate |
| external registry | sidecar `registry.db` (D7B1) | players outside the simulated world |

### 1.3 The independent oracle

`season-harness/src/registration_oracle.rs` restates every club's commitments from raw player fields and holds its
own copy of the limit, so a study never asks the code under test whether it is right (`SENIOR_LIMIT = 30`,
`Commitments::{registered, academy, unregistered, loaned_in, loaned_out_seniors, pending_purchases, pending_loans,
full_registration_commitments, recruitment_capacity}`). Unlike the MARKET7.1 diagnosis it **includes pending
purchases and pending loans**, and it keys every statistic on `game.teams`, never on a player's `team_id`.
`tests/data8_opening_registration.rs` prints it for the opening of the FM24 world.

### 1.4 Reproduced observations (baseline code, seed 1, identical on seeds 2 and 3)

| | Observed |
|---|---|
| clubs in the world (`game.teams`) | 310 |
| clubs over 30 registered seniors | **82** (MARKET7.1: 82) |
| clubs over 30 by full commitments (registered + held return places + pending) | **163** (MARKET7.1: 163) |
| excess over 30 by commitments | 1–26 places, one club 33 over; histogram in `~/apfm-scratch/data8/base-oracle.log` |
| seniors out on loan whose place is held | 1 727 (of them 1 070 on loan to clubs outside the world) |
| a club whose loans alone exceed the limit | 1 (`fm-c-694`: 7 in, 28 out) |
| team ids on players that are no club of the world | **545**, all of them borrowers (section 5) |
| of those, ids holding exactly one registered senior | **307** (MARKET7.1: 307) |
| clubs with a place to recruit into / places | 127 / 882 |

## 2. Design

### 2.1 Why not `Youth`

The only existing representation of "not on the senior list" is `SquadRole::Youth`, and it is wrong for an adult:
it is age-limited (`be.error.youthAcademyOverage`), `ai_contracts::graduate_overage_academy_players` promotes any
`Youth` past 21 to `Senior` the moment a place is free (it would undo the normalisation), the academy model
(`youth_pathway`, `academy_review`, `youth_intake`) would count him, and the player would be an academy player in
the interface. The brief forbids it, and the code confirms why.

### 2.2 `SquadRole::Unregistered`

A third role, stored by name (`"Unregistered"`; an older reader maps an unknown name to `Senior`, a downgrade is
not a supported path). Semantics, decided consumer by consumer (section 4):

* not a senior: not counted by the gate, the squad floor or the squad model; not in the match-day pool, **including
  the emergency call-ups** (`match_day_eligibility::eligible_among`);
* not a youth: no academy age limit, never graduated or promoted by the academy code;
* under contract, owned, paid, valued, visible (squad table with a *Not registered* badge, profile, MCP);
* sellable: an AI club lists its unregistered players (the surplus it chose), and a purchase registers him at the
  buyer (whose place the executor already checks);
* re-registrable: an AI club registers its own unregistered professional ahead of an academy player or a free agent
  when it needs depth and has a place (`squad_floor::bring_in_one`); the manager can register or unregister
  (`set_player_squad_role`), through the same place gate, the squad floor and the loanee rule.

### 2.3 The place held for a loanee is not his registration

The role is one field. A loaned senior is a registered senior **of his borrower** and, through the same field,
the reason his **owner** holds a place. When a club cannot hold every place, the first draft of this mission left the
weakest loanees `Unregistered`; the opening diagnosis showed that unregistered a player *at his borrower* (five
clubs fell below the squad floor and the harness reported top-ups). The role is therefore never touched; the owner
gives up the **place** (`ActiveLoan::return_place_held`, `#[serde(default = "true")]`, not written while true, a JSON
field of the loan so no SQL migration). The gate counts only held places. On return the player is registered if the
club has a place that day and `Unregistered` otherwise (`process_loan_returns`), which also closes the
loan-return crossings for legacy saves that opened over the limit.

## 3. Opening registration (`ofm_core::opening_registration`)

Runs once, in `normalize_imported_world_for_career_start` (the one place the app and the harness build an imported
world), over **every club of `world.teams`**; never on a save being loaded; a generated world is built by another
function and is never touched (test). A club within its limit is not touched. For a club over it, in priority order
and within `limit − loanees in − pending deals`:

1. the saved eleven, then the squad floor's depth in each position group, then its strongest eighteen
   (`PLANNING_TARGET_SENIORS`), counting loanees toward depth;
2. the places held for its own seniors out on loan, strongest first (it gives up the weakest *places* when it cannot
   hold them all: `return_place_held = false`, the loan and the loanee's registration untouched);
3. the depth a club plans for (one over the floor per group), then the rest of the squad strongest first.

Strength is rating, then ceiling, then id: **deterministic and independent of storage order** (test). Nothing but the
role changes: no ledger entry, fee, news, message, transfer, academy-reassignment allowance (the MARKET7.1 limit
reads the ledger, which is untouched) or contract. Idempotent (test).

## 4. Every consumer of `SquadRole`

| Consumer | Unregistered is… |
|---|---|
| registration gate, `SquadCapacity` (`transfers/registration.rs`, `contracts/free_agent_talks/capacity.rs`) | not counted, holds no place |
| squad floor, squad planning, squad outlook, squad model, renewals (`squad_floor.rs`, `ai_contracts.rs`, `squad_outlook.rs`, `squad_intelligence`) | not counted; **not renewed** by an AI club, he leaves at expiry like any surplus |
| match-day pool, kick-off, saved eleven (`match_day_eligibility.rs`, `turn/squad.rs`) | never in the pool, never an emergency call-up; `reconcile_user_starting_xi` drops him from a saved eleven |
| manager commands (`commands/squad.rs`) | `set_starting_xi` refuses him (`be.error.unregisteredInEleven`); `set_player_squad_role` accepts `Unregistered` from a registered senior only, not a loanee (`be.error.unregisterLoanee`), not one the floor needs, and registers back through the place gate |
| academy (`youth_pathway`, `academy_review`, `youth_intake`, `graduate_overage_academy_players`, MARKET7.1 reassignment) | not academy: never promoted, graduated, reassigned or counted |
| automatic promotion | cannot undo the normalisation: only `Youth` is promoted; a recall registers an `Unregistered` player only through the place gate |
| AI selling (`ai_squad_sales.rs`) | listed as surplus (up to three), a sale costs the side nothing |
| market shortlist (`transfers/market.rs`) | an unregistered seller is never held back by the floor depth (he never held it up) |
| purchase (`transfers/execution.rs`) | registered as a senior at the buyer, whose place the executor has already checked |
| loan listing (`transfers/loans.rs`) | not loan-listed (a loan registers the borrower's place; the parent's place would appear from nowhere); register first, then loan |
| loan return | registered if a place is free, otherwise `Unregistered` |
| wages, finance, journal | by `team_id`: unchanged; an unregistered player is paid |
| training | AI training uses the match-day pool, so an unregistered player does not train with the AI groups (P2) |
| player profile, squad table, MCP | badge, register / leave-off actions, English text (`src/components/squad/`, `mcp_server`) |
| save / load | `squad_role` stored by name; `return_place_held` is JSON on `active_loan`; round-trip tests |

## 5. The 545 team ids that are not clubs of the world

Classified by the oracle on all three seeds (`EXTERNAL` lines, `~/apfm-scratch/data8/new5-oracle.log`):

| | Players |
|---|---|
| carrying a team id that is no club of `game.teams` | 1 070 on 545 ids |
| on loan **from a club of the world** (`active_loan.parent_team_id` ∈ world) | **1 070** |
| on loan from an outsider / owned by the outside club / retired | 0 / 0 / 0 |
| registered seniors / academy / unregistered | 1 068 / 2 / 0 at the baseline |

Every one is a player **owned by a simulated club and lent to a club the world does not contain**
(`placement.rs` `Kind::LoanToOutsideClub`): they must exist in `Game.players` because they come back (they are a
simulated club's reserved places and its loan returns), they carry no duplicate (0 duplicated ids, 0 players lost
or added, 0 whose club, wage, contract, value or loan differs from the world file: `INTEGRITY` lines), and the daily
cost of holding them is the loan bookkeeping the loan-return sweep already does. **No ownership, duplication,
registry or simulation-boundary defect was found; nothing was removed, converted or simulated differently.** D7B1's
architecture is intact: the sidecar registry still holds the players outside the world and promotion on signing is
unchanged. The "307 one-player clubs" are borrowers holding exactly one loanee each: the measurement denominator
must be `game.teams`, which `registration_oracle` and the market harness now use.

## 6. Market regression and improvement (A5)

### 6.1 The stale same-day depth (fixed)

The sweep read every club's depth once when it opened. A seller with exactly one keeper to spare therefore looked
able to sell a second one to the next buyer the same day; that buyer chose him, the executor refused
(`be.error.squadFloor.wouldLeaveShort`) and it lost its day (MARKET7.1 section 2.3: one such refusal in nine
seasons). `transfers/market.rs::seller_can_still_spare` now re-reads the seller's depth from the players it holds *now*
(`club_players` is kept current by every completed deal) before a buyer weighs him; the authoritative executor is
untouched and the manager's own club is, as on the shortlist, left to decide for itself. Test:
`same_day_depth_tests::a_seller_taken_to_its_floor_is_not_offered_to_the_second_buyer` (two buyers short of a keeper,
a seller with one spare, a second seller with one: red before, both buyers sign after). The nine FM24 seasons and the nine
generated seasons now report **no execution refused**.

### 6.2 Three seeds × three seasons, FM24 (clean worktree builds, same harness; the DATA8 column is the DATA8 commit alone, the last column is the final HEAD with CALENDAR8 on a quiet machine)

| | MARKET7.1 (reproduced exactly) | **DATA8** | final HEAD (both missions) |
|---|---|---|---|
| permanent transfers, s1 / s2 / s3 | 385 / 414 / 457 = **1 256** | 786 / 732 / 585 = **2 103** | 786 / 720 / 633 = 2 139 |
| room-making swaps (sale + signing) | 252 | 366 | 380 |
| …by the departing player's sale | 78 | **233** | 228 |
| …by academy reassignment | 174 | **133** | 152 |
| loans started | 1 106 | 1 508 | 1 544 |
| free-agent signings | 8 879 | 9 767 | 9 803 |
| releases | 15 216 | 16 048 | 16 002 |
| club-days over the limit by registered seniors (world's) | 35 282 | **0** | 0 |
| new crossings of 30 (by registered seniors / by full commitments) | 136 / – | **0 / 0** | 0 / 0 |
| mean top-18 rating, s1 / s2 / s3 (before rollover) | 73.034 / 75.256 / 75.904 | 73.060 / 75.347 / 76.004 | 73.061 / 75.338 / 76.029 |
| median transfer fee | 728 740 | 823 020 | 797 125 |
| clubs with a place to recruit into / places at window open, s1 / s2 / s3 | – (127 / 882 at the opening) | 99 / 553, 287 / 1 474, 292 / 1 650 | 99 / 553, 286 / 1 474, 293 / 1 669 |
| AI clubs in debt (sum over the three seasons) | 137 | 127 | 124 |
| cash ≠ journal clubs; transfer-fee posts net; duplicate same-day transfers | 0; 0; 0 | 0; 0; 0 | 0; 0; 0 |
| harness invariant violations (3 seeds) | 0 | 0 | 0 |
| executions refused | 1 | **0** | 0 |

The generated world (440 clubs, 3 × 3 seasons) is **identical** to the baseline in every count (865 permanent
transfers, 2 249 loans, 15 257 free-agent signings, 6 377 releases, 0 swaps, 0 invariant violations, 0 refused):
its clubs never opened over the limit and nothing in the opening registration touches a generated world.

### 6.3 Why the market is more active, and why that is not a target

Permanent transfers rise by two thirds, almost all in the first season (+401 of +847). Cause, measured: the
registration gate lets a club that is short of **exactly one** place make it by selling a surplus player first
(`room_making`), and a club short of two or more cannot. At the opening, 163 clubs were over the limit and could not
take part; now 165 sit at exactly 30 and can. The sale-first path accounts for it (swaps by sale 62 → 222 in season 1).
It is **not** the opening's unregistered surplus being dumped: a harness counter shows only **1 of the season's
permanent transfers** involves a player who was unregistered at the opening (2 in season 2, 7 in season 3). No cap, no
affordability or sporting rule was changed, and every extra deal passed `would_sign` and the unchanged executor.
Season 2 and 3 need *fewer* room-making swaps (34, 20 against 81, 57) because clubs have places (287–292 of 309 hold
at least one), which is what the MARKET7.1 audit said the market lacked; reassignments fall from 74 and 48 to 30 and 13.
Squad quality is slightly higher, not lower. Wage and fee integrity: cash equals the journal in every club, the fee
posts net to zero.

### 6.4 Runtime

Cumulative AI market sweep time over the nine FM24 seasons, quiet machine, baseline and HEAD run back to back:
**78.8 s → 101.2 s (+28 %)** for 70 % more permanent transfers, 40 % more loans and 10 % more free-agent signings
(the MARKET7.1 figure was 82.6 s on the same harness). The generated world, whose behaviour is unchanged, is measured
in the same pair of runs: identical counts, sweep 202.6 s → 225.3 s (+11 %, the depth re-read: a loop over one club's players per candidate pair, plus the calendar planner's own 0.7 s). The calendar planner's total over nine seasons is 0.74 s.

## 7. Tests and evidence

### 7.1 New tests

| Scenario | Test |
|---|---|
| a club within its limit is untouched | `opening_registration::a_club_within_its_limit_is_left_alone` |
| exactly thirty stay, the rest are unregistered, none a youth | `an_over_full_club_keeps_exactly_its_thirty_places` |
| the weakest are left off, positional order kept | `the_weakest_players_are_left_off_the_list` |
| depth over strength | `positional_depth_is_kept_even_when_the_keepers_are_the_weakest`, `the_floor_comes_before_the_places_held_for_loan_returns` |
| saved eleven / strongest eighteen | `the_saved_eleven_stays_registered`, `the_strongest_players_are_not_traded_for_return_places` |
| loan-return places held, loanees untouched, pending deals reserved | `places_held_for_loan_returns_come_out_of_the_list`, `loanees_are_never_left_off`, `a_deal_waiting_to_register_keeps_its_place` |
| a club whose loans exceed the limit gives up places, not loans | `a_club_whose_loans_exceed_the_limit_gives_up_the_weakest_return_places`, `a_loanee_playing_for_a_club_of_the_world_stays_registered_whoever_holds_his_place` |
| deterministic whatever the storage order; idempotent; only the role changes; nobody outside the clubs | `the_result_does_not_depend_on_the_order_players_are_stored_in`, `running_it_twice_changes_nothing_the_second_time`, `nothing_but_the_role_of_a_player_changes`, `players_outside_the_clubs_of_the_world_are_not_touched` |
| imported world opens registered, generated world untouched | `world::build::an_imported_world_opens_within_the_senior_list_and_a_generated_one_is_not_touched` |
| not in the match-day pool, nor the emergency recall; academy call-up unchanged | `match_day_eligibility::an_unregistered_player_is_never_in_the_match_day_pool`, `an_academy_player_is_still_called_up_when_the_club_is_short`, `turn::squad::an_unregistered_player_never_starts_or_sits_on_the_bench`, `a_saved_eleven_loses_a_player_who_is_no_longer_registered` |
| loan return registers only with a place; given-up place not counted by the gate | `transfers::unregistered_tests::*`, `loans::a_loanee_returns_*` |
| purchase registers; full buyer refuses | `a_bought_unregistered_player_is_registered_at_his_new_club`, `a_buyer_with_a_full_list_cannot_sign_an_unregistered_player` |
| AI lists / re-registers | `ai_squad_sales::a_club_lists_the_players_it_left_off_its_senior_list`, `…_out_on_loan_is_not_listed`, `squad_floor::a_club_registers_its_own_unregistered_keeper_before_signing_anyone`, `an_unregistered_professional_comes_before_an_academy_player` |
| manager controls | `commands::squad::the_manager_can_leave_a_senior_off_the_senior_list`, `…cannot_unregister_a_player_the_squad_floor_needs`, `only_a_registered_senior_can_be_left_off_the_list`, `…on_loan_to_the_club`, `registering_an_unregistered_player_respects_the_senior_limit`, `an_unregistered_adult_cannot_be_sent_to_the_academy`, `an_unregistered_player_cannot_be_named_in_the_starting_eleven` |
| persistence | `player_repo::an_unregistered_player_survives_sqlite_save_and_load`, `a_given_up_return_place_survives_sqlite_save_and_load`, `squad_roles_are_stored_by_name`, `domain::a_loan_saved_before_return_places_could_be_given_up_reads_as_held` |
| same-day depth | `same_day_depth_tests::*` |
| frontend | `playerSquad.test.ts`, `seniorListActions.test.tsx`, `SquadTab.test.tsx` (badge, register and leave-off) |

### 7.2 Mutation evidence

Each guard was removed in turn (`~/apfm-scratch/data8/mutation/run_mutations.py`, results kept in
`results.txt`); **all 23 mutants were killed** by the test named: floor stage; planned-depth stage; saved eleven;
strongest eighteen; no return places held; loanees not counted; pending deals not counted; given-up place not recorded;
loan-return guard; purchase registration; match-day pool (call-up and emergency recall); same-day depth re-read; AI
listing (two mutants); club never re-registers; saved-eleven reconciliation; the gate counting a given-up place;
normalisation not run on import; manager floor check; manager loanee rule; manager XI guard.

### 7.3 Red / green on the real world

| | baseline code | DATA8 |
|---|---|---|
| clubs over 30 registered seniors | 82 | **0** |
| clubs over 30 by full commitments | 163 | **0** |
| clubs with a place / places | 127 / 882 | 127 / 882 (a club over the limit ends at exactly 30, so no room is invented) |
| contracted players | 13 420 | 13 420 |
| left off the list / places given up | – | 1 499 / 207 |
| squad-floor top-ups on the opening day | – | **0** |
| players lost / added by the opening / duplicated ids | – | **0 / 0 / 0** (189 players beyond the world file are the career start's national-pool free agents, as at the baseline) |
| players whose club, wage, contract, value, movements or loan differs from the world file | – | **0** |
| academy players older than 21 | 0 | 0 |

## 8. DATA8 acceptance checkpoint

| # | Condition | Evidence |
|---|---|---|
| 1 | zero unexplained opening capacity violations | 0 over by registration, 0 by commitments, all three seeds |
| 2 | zero new violations from loan returns | 0 crossings in 27 FM24 and 9 generated seasons; the return guard test |
| 3 | zero invalid adult academy assignments | the normalisation never writes `Youth`; 0 adult academy players before and after |
| 4 | zero lost or duplicated real players | `INTEGRITY`: lost 0, duplicated 0 |
| 5 | zero invented ownership changes | 0 players with a changed club/contract/movement; no ledger entry written |
| 6 | zero cash/journal inconsistencies | 0 in every season of every run |
| 7 | the manager's controls preserved | register / leave off / academy / XI tests; nothing happens to his club except the opening registration, which he can undo |
| 8 | existing saves readable | serde defaults + SQLite by name; legacy-save tests green; the owner's saves were not opened; **no repair runs on load** |
| 9 | generated-world behaviour unchanged | bit-identical market counts (6.2); `a_generated_world_is_left_as_built` |
| 10 | tests | see section 9 |

## 9. Gates (final HEAD `24c09d23` for the code; documents follow)

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | clean |
| `cargo test --locked --workspace` | **5 838 passed, 0 failed**, 163 ignored |
| `cargo test --locked --workspace --features mcp` | **5 925 passed, 0 failed**, 163 ignored |
| frontend `npm test` | 3 588 passed, 4 skipped (400 files) |
| `npm run build`, `npm run lint` (3 pre-existing infos), `npm run format:check`, `npm run knip` | pass |
| `vitest run src/i18n` | 37 passed |
| source-backed: `cargo test --release -p fm24-adapter -p season-harness --no-fail-fast`, `APFM_WORLD_JSON` + `APFM_WORLD_DB` (a scratch copy of `world.db`) | **366 passed, 1 failed**, 103 ignored (below) |
| the market study with the `Invariants` suite, FM24 ×3 seeds ×3 seasons, baseline and HEAD | 0 violations both |

**The one failure** is `measure_club_strategies::clubs_buy_and_borrow_according_to_their_strategy`: the youth-built
third of the clubs sign 27 % young players (≤ 22) against 22 % for the least youth-built, and the assertion asks for a
gap above 10 points (the baseline's gap was 13 points). Investigated, not tuned away: the assertion is *unchanged*.
Buys per club tripled (0.17 → 0.70 for the youth-built third) because 163 clubs that could not trade now do; counting
only purchases that are not the signing half of a room-making swap the gap is 7 points (25.6 % against 18.8 %) and
the baseline's 13 points rested on 18 purchases (6 young). The signings are still clearly younger (mean age 24.7
against 26.3; the second assertion of the test passes) and the youth-built clubs buy as many young players per club as
before or more (0.19 against 0.06), so the property the profile promises holds; the *threshold* was calibrated to a
market in which almost no club could trade. Left red and named for the owner (section 11, P1) rather than
re-calibrated by the agent that changed the market. The test runs only with the owner's world file; CI skips it.

### Reviewers

`ofm-architecture-reviewer`, `ofm-test-reviewer`, `ofm-dedup-reviewer`, `i18n-auditor`, `ui-accessibility-reviewer`
ran on the diff.

| Finding | Disposition |
|---|---|
| arch P2: `new_game_from_save` returned a loanee as a senior whatever the parent's list | **fixed** (`a_new_game_from_a_save_does_not_return_a_loanee_to_a_place_that_was_given_up`) |
| arch P2: a loaned-out unregistered player arrived unregistered at his borrower | **fixed** (`a_loan_registers_an_unregistered_player_at_his_borrower_and_holds_no_place_for_him`) |
| arch P3: the opening skips retired players' pending offers, the gate does not | accepted: a retired player cannot hold a pending offer in a world the importer builds; named |
| arch P3: AI saved elevens (`ai_formation::adopt`) can name an unregistered player | accepted: transient, re-picked at every kick-off from the pool (pre-existing for academy players, documented there) |
| arch P3: `PlannerStats` statics in production code | accepted: measurement only, like `room_making`'s; nothing reads them to decide |
| test: M12 logged NOT FOUND | re-run by hand: killed (`an_unregistered_player_is_never_in_the_match_day_pool`); the log line is corrected here |
| test: AI loan-listing guard test used a loanee still held by his parent | **fixed**: the fixture puts him at his borrower; the guard is redundant behind `facts.club()` and kept as defence |
| test: imported-world test claimed a loan and no academy change it did not check | **fixed**: claims corrected, the academy count is asserted |
| test: the reload test is a JSON round trip | covered by `save_manager` `…postponement…` SQLite tests (fixtures' `postponement` is written by the real writer) |
| test: weak asserts in `the_weakest_players_are_left_off_the_list`; SquadTab menu tests do not assert absence | accepted, P2 |
| dedup: the return-place predicate written three times | **fixed**: `transfers::holds_return_place` |
| dedup: `seller_can_still_spare` vs `club_needs_him_given`; depth arithmetic; `SENIOR_LIMIT` in two older harness files | accepted: different question (a player counted *in* vs on the books), named for epic #589 |
| dedup: `best_unregistered_player` ignored the ceiling the opening ranks by | **fixed** |
| i18n: terminology drift in es/tr/de/id/fr, ru tautology, it mixes three terms, a gendered pronoun | **fixed** (strings aligned to each locale's existing senior-list term); `vitest run src/i18n` green |
| a11y: the Not registered explanation was a hover `title` only | **fixed**: also present as screen-reader text |
| a11y advisory: `ContextMenu` raw palette classes, no arrow-key navigation, `ArrowUp` reused for two actions | pre-existing; named (P2) |

## 10. Files changed (DATA8)

Domain / db: `domain/src/player.rs` (`SquadRole::Unregistered`, `ActiveLoan::return_place_held`),
`domain/src/contract_ledger.rs` (literal), `db/src/repositories/player_repo.rs`, `db/src/save_manager.rs`.
Core: `ofm_core/src/opening_registration.rs` (new), `generator/mod.rs`, `lib.rs`, `transfers/{registration,loans,execution,market,mod}.rs`,
`transfers/{unregistered_tests,same_day_depth_tests}.rs` (new), `contracts/free_agent_talks/capacity.rs`, `match_day_eligibility.rs`,
`turn/squad.rs`, `squad_floor.rs`, `ai_squad_sales.rs`, `world/build.rs`, plus the `ActiveLoan` literals of ~40 existing tests.
Commands: `src/commands/squad.rs`, `src/mcp_server/{formatting,tools}.rs`. Frontend: `store/types.ts`, `lib/playerSquad.ts`,
`components/squad/{SquadRosterView.tsx,seniorListActions.tsx}`, `components/playerActions/playerContextMenuItems.tsx`,
`components/playerProfile/PlayerProfileActionsMenu.tsx`, tests, and 12 locale files.
Harness: `season-harness/src/registration_oracle.rs`, `tests/{data8_opening_registration,measure_ai_market_volume}.rs`.
Docs: this file, `GAME_SYSTEMS.md`.

## 11. Remaining issues

**P0:** none known.

**P1**
1. `measure_club_strategies` (section 9) fails with the owner's world: the youth-share margin is 5 points against a
   10-point threshold calibrated on 18 purchases. Owner decision: re-calibrate on a sample large enough to mean something,
   or accept the directional property (mean age, share).
2. The calendar's worst case (Premier League, section 10 of the CALENDAR8 audit).

**P2**
3. An AI club leaves its registered list alone once the opening has set it: a left-off player who improves past a
   registered one is registered only when a place frees (a departure, a retirement, a floor need), never by a swap.
   Squad quality does not suffer in the measurements (top-18 up 0.03–0.12) but the drift is real.
4. AI training uses the match-day pool, so a left-off professional does not train with the AI groups (he still ages
   and develops at the season's end).
5. An AI club does not renew an unregistered player: he leaves at expiry (a surplus is surplus).
6. No legacy-save repair exists, by design (the brief separates it from the opening): a club that is already over the
   limit in an old save stays so until players leave; loan returns cannot add to it.
7. `ai_formation::adopt` may save an unregistered player in the transient AI eleven (re-picked at kick-off).
8. The opening registration of the *manager's own* club can leave some of his players unregistered at the start; he can
   register them back (the place gate permitting). There is no welcome message explaining it.
9. The measurement scripts of the mutation runs live in `~/apfm-scratch/data8/mutation`, not in the repository.
10. Not tested: native macOS GUI operation, the owner's saves, an installed world.

## 12. Verdict

**DATA8: GO**, with the P1 owner decision above. Established on the real 310-club world: 0 clubs over the list at the
opening (from 82 and 163), 0 crossings in 27 seasons, no player lost, duplicated, moved or re-contracted, no
adult made an academy player, no ledger entry, fee or message written by the opening, every guard killed by a named
test, the market healthier (every club that could not trade at the opening now can; genuine sales are 60 % of
room-making swaps against 31 %), the generated world untouched, and the 545 external ids shown to be loans to outside
clubs and left alone.

## 13. How to reproduce

* Oracle at the opening: `APFM_WORLD_JSON=… APFM_SEEDS=1,2,3 cargo test --release -p season-harness --test
  data8_opening_registration -- --ignored --nocapture` (logs: `~/apfm-scratch/final/oracle-head.log`, baseline
  `~/apfm-scratch/data8/base-oracle.log`; the baseline-code oracle binary is
  `~/apfm-scratch/data8/baseline-bin/data8_opening_registration_BASELINE_CODE`).
* Market study: `APFM_WORLD_JSON=… APFM_SEEDS=1,2,3 APFM_SEASONS=3 <measure_ai_market_volume> --ignored --nocapture`
  (`APFM_GENERATED=1` for the generated world). Logs: `~/apfm-scratch/final/market-{baseline,head}-{fm24,gen}.log` (quiet
  runs), `~/apfm-scratch/data8/final-*.log` (the DATA8 commit's clean build).
* Mutations: `python3 ~/apfm-scratch/data8/mutation/run_mutations.py` (results `results.txt`, `cal_results.txt`).
* Baseline binaries, never rebuilt in place: `~/apfm-scratch/data8/baseline-bin/*_BASELINE_4a8191d7`.
* Source database SHA-256 before and after: `36b6908c…439f7` (unchanged).

Commits: baseline `4a8191d7`; DATA8 `a90504d1`, test follow-up `f4e9d195`; CALENDAR8 `0543d0ba`; review fixes `24c09d23`.
