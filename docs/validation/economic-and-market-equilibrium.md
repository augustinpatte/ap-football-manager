# BALANCE11 — long-career measurement, economic attribution, market drift, registration consistency, persistence

> **Historical report.** Moved from `docs/APFM_BALANCE11_ECONOMIC_AND_MARKET_EQUILIBRIUM.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent source auditor of BALANCE11 + PLAYTEST12.

Baseline `457d97aab5b1d0c809ae7f730b1ff6f5bbd1cb40` on `apfm/main` (GAMEPLAY9 + CAREER10). **Source FM database**
`~/apfootballmanager/data/world.db` SHA-256 `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7` —
identical before and after (checked at the start and at the end; no personal save and no installed world was opened,
every career ran from the scratch world JSON `~/apfm-scratch/alpha6-world/apfm-fm24-2026.json`
`41b36c0b…2ea8`, read-only, or from a generated world, in `~/apfm-scratch/balance11/`).
Hardware: Apple M4, 10 cores, 16 GB; careers ran 4–7 at a time (load average 5–10): timings are comparable
within a table, not benchmarks. All runs are release builds, one per commit named in each table.

**No 3D work was done or considered.**

## 0. Summary

| Question | Finding | Status |
|---|---|---|
| A1 measurement | The probe compared registered seniors, not commitments, with the limit; counted any team id as a club; read retirements before the rollover; wrote through two file handles. All rebuilt as tested pure functions (`season-harness/src/long_career.rs`, 8 tests) | fixed |
| A1.2 "opening skeleton squads" | They were **outside clubs** that borrow 2–4 world players each (`fm-c-299`, `fm-c-1134` are not in `Game::teams`). No registry club, dormant or not, opens or becomes thin: 0 of 310 in every season of every career (the only thin club ever seen is the autonomous manager's own, after eight seasons without a forward) | no defect |
| A1.3 population | Reconciles exactly in every stretch of every career (`opening + newgens + registry − retired − other = closing`); nothing is removed silently (`other_removed = 0`); retirements now read correctly at the rollover; the early-season log loss is fixed (one shared sink, flushed per line) | measured |
| A2 economy | The journal is exact and the world's **cash identity is complete and reconciles** every season. The accumulation is a **structural 26–34 % operating surplus** on a revenue that does not grow, with no sink but wages (the AI plans 55–80 % of income), staff and a capped upkeep: system cash grows **linearly, +4.5 B a year, 12 → 51 B** in ten seasons, in the three FM24 careers alike. **Not changed** (see §3.4). Two accounting-adjacent defects found elsewhere (the lost Champions League season, §3.2) | CONDITIONAL |
| A3 market drift | **Pre-dates GAMEPLAY9.** The pre-GAMEPLAY9 build shows the same growth (86 transfers in season 4 → 596 in season 10). A real winter defect was found and fixed (a *loan need* was true of 92–98 % of club-days, so the January gate waited for nobody); the drift that remains tracks the transfer envelope the rollover sets to 15 % of a club's cash (§4.4) | winter fixed; drift CONDITIONAL |
| A4 registration review | `deserves_a_place` (the sweep's shield) and `review_club` (the action) disagreed; a player could be shielded from sale and never registered. One shared pure `decide` now; 4 tests failed on the old code and pass on the new | fixed |
| A5 persistence | The first reload of an FM24 career **re-ordered the competitions**, which is user-visible (the standings widget took a cup for the manager's league) and **changes the simulation** (re-listing alone changed the news after 60 days). Fixed once, at career start; 40 of 40 reloads are content- and order-identical | fixed |
| Not asked, found | **A whole Champions League season was never played** in 7 of the 30 career-seasons of the three HEAD FM24 careers: the draw of a field with four clubs of one association in a pot was refused for ever. Fixed (§3.2) | fixed |

## 1. A1 — the measurement infrastructure

`season-harness/src/long_career.rs` (new), `examples/career10.rs`, `scripts/balance11/*`. Commit `934488e5`.

### 1.1 Registration oracle (A1.1)

The old `over_limit` was `capacity.registered_seniors > capacity.senior_limit`, with a comment saying "registered +
places held for loanees + pending". It is now `registration_report` on top of the independent DATA8 oracle
(`registration_oracle`), which prints separately: registered seniors, held loan-return places, pending purchases,
pending loans, full commitments, genuine recruitment capacity, and the number of clubs over by registration and over
by commitments. The two cannot be confused: the regression fixture
`fewer_than_thirty_registered_but_more_than_thirty_commitments_is_over_by_commitments` has a club with 29 registered
seniors and three held places (32 commitments): over by commitments, not by registration, capacity zero.

Measured in the FM24 world (WBA career, seed 12): at the opening 6 898 registered + 1 520 held places = 8 418
commitments, 127 of 310 clubs with a free place; by season 8 every club has room (registered 7 286, capacity 1 887).
**No club was ever over the limit by either measure in any of the nine careers of this mission.**

### 1.2 Denominators (A1.2)

`census` puts every record in exactly one class. Opening FM24 world: 310 registry clubs (24 simulated in full, 286
dormant), 1 070 external borrowers (outside clubs borrowing world players), 3 000 genuine free agents, 189 national-pool
fillers, 0 retired in the active list.

The reported "skeleton squads" (`fm-c-299 [0,0,2,0]`, `fm-c-1134 [0,2,2,0]`, `in_scope=false`) are **not clubs**: they are
`team_id`s of outside clubs that hold 2 and 4 loaned world players (checked against the world file: neither id is in its
310 teams). They cannot be managed, promoted, recruited from or entered into a competition, because none of those
operations reaches a team the world does not contain. Restricted to the registry, `clubs_missing_a_position_group`
returns **0 at the opening and at every season end of every career**. No legitimate dormant club was excluded to make it
pass; the dormant clubs are counted (`dormant_clubs=286`) and checked.

### 1.3 Annual population flows (A1.3)

`population_flow` reconciles two id sets by name: the stretch before the rollover (in season) and the rollover itself. A
transfer, a loan or a release changes a club, never an id, so it appears in neither column; retirements are the ids that
left the active list and are in the retired archive; `other_removed` is whatever left and is not archived.
FM24, WBA: newgens per rollover 662, 1 844, 1 203, 809, 639, 1 796, 1 273, 731, 668, 1 777; retirements 1 536, 1 005,
2 082, 2 220, 2 094, 1 526, 1 754, 1 590, 1 038, 846; `other_removed` 0, registry promotions 0 (no recruitment from the
external registry by the autonomous manager); the in-season stretch adds and removes nothing. The active population falls
16 609 → 11 389 by season 9 and rebounds to 12 320: newgens come in a four-season rhythm (1 844, 1 796, 1 777) —
no uncontrolled growth, but a pool that shrinks for years. Generated world: 13 867 → 16 246, newgens 900–1 967. The
free-agent pool is not inflated by this mission.

The lost early seasons of earlier logs: the probe and the driver each opened the log file themselves. They now share one
handle and every line is flushed. The `.stdout` file remains the authoritative copy.

Tests of the measurement itself: 8 in `long_career::tests` (commitments vs registration, free place, class partition with an
external borrower, population flow, thin-squad scope, cash identity with a transfer, fold-invariant flows, size classes).

## 2. A4 — registration-review consistency

`ofm_core/src/registration_review.rs`. Commit `1565e8dc`.

`review_club` (the action) compared an unregistered player with the weakest *movable* registered player of his group,
and took a place from the weakest one **outside the saved eleven**. `deserves_a_place` (the sales sweep's shield: "a club
does not list for sale a player it is about to register") compared him with the weakest registered player of the group
including a **protected starter**, a player with a **sale waiting** and the manager's club. Reproduced before editing:
with the weakest registered midfielder (45) in the saved eleven, the other midfielders at 60 and an unregistered
midfielder at 62, the shield said yes (62 ≥ 45 + 4) and the review said no (62 < 60 + 4): protected from sale for ever,
registered never.

One pure `decide` now answers both. Four tests failed on the old code and pass on the new (verified in a disposable
copy: `a_protected_starter_does_not_make_the_prospects_protection_permanent`,
`a_weaker_player_with_a_sale_pending_is_not_a_place_to_take`,
`a_player_who_can_never_receive_a_legal_exchange_is_not_shielded`, `the_managers_club_has_no_review_to_shield_anyone_from`);
the remaining cases the brief names — an incoming loanee, a free place, a genuinely valuable prospect, a full list — agree
before and after and are pinned. The DATA8 ownership model is untouched.

Does the periodic review preserve squad composition? Yes, measured: unregistered professionals 1 488 (season 1) → 658 → 281
→ 54 → 11 → 4 → 2 → 0 (season 8); the minimum seniors per position group of any simulated AI club is 2–3 / 5–6 / 4–6 /
3–5 in every season; no club over the limit.

## 3. A2 — economic attribution

Source: the journal itself, read by `JournalTotals` (per club and kind; a fold of the journal preserves every such total,
tested), at the end of each rollover so the season's prizes and year-end posts belong to the season they were earned in.
`FlowTable::identity` is the **world cash identity**:

`Δ cash = matchday + sponsorship (the recurring "commercial and broadcasting income") + prize money + board support +
campaign net + other − player wages − staff wages − upkeep − facilities − signing bonuses − terminations + net of transfer
and loan fees`

and the last term is **zero in every season of every career** (every fee is paid by one registry club to another; the
fees the world pays an outside club are not posted here), so the world's cash grows by exactly what it earns less what it
spends on wages, staff and upkeep. `cash_change_equals_journal=true` and `identity_complete=true` in every season of every
career: nothing is posted under a kind the identity does not name, and the journal reconciles with every club's cash.

### 3.1 What the money is (FM24 world, per season, billions of euros)

* Revenue **≈ 14.4 B**: sponsorship 9.0–9.4 B (the importer's "TV + other revenue − other costs, less the gate" — see
  `fm24-adapter/src/finance.rs`: this figure is **already net of the source's other costs**), matchday 5.0 B, prizes 0.39 B.
  **Domestic broadcasting is not a separate account**: it is inside the recurring income. There is no separate
  "continental competition revenue" either: the league-phase prizes are posted as `PrizeMoney` (0.21 B of the 0.39 B in a
  season where the Champions League is not played, see 3.2).
* Player wages 7.7–8.4 B, staff wages 0.77–0.86 B, upkeep 1.08–1.17 B. No facilities, signing-bonus or
  severance-scale posts: **signing bonuses 0**, terminations 0.3–7 M for the whole world. Signing bonuses exist only as an
  optional term the manager negotiates; AI clubs pay none and no club pays an agent. (Not changed: inventing a cost the model
  never had is a generic sink.)
* **Surplus 26–34 % of revenue every year, never declining** (4.9, 4.7, 4.5, 4.4, 4.0, 4.3, 4.4, 4.3, 3.5, 4.4 B in the WBA
  career): system cash 12.2 → 50.8 B. Revenue is flat in nominal terms (14.6 → 14.2 B) and wages follow their budgets
  (p95 wage/budget 1.02–1.05), so this is **not** a transient that closes as wage bills catch up: it is the model's steady
  state.
* By club size (top 10 % by reputation / next 40 % / rest): wages are 0.55–0.60 / 0.62–0.68 / 0.54–0.72 of revenue; the
  operating result per club is **+62–72 M / +12–16 M / +2.4–4.7 M a year**; the median club's cash 12 → 54 M and the
  major clubs' 171 → 653 M. Clubs in debt fall 8–20 (the FM24 opening) → 1–4. Transfer spend is 1–15 % of revenue and
  **rises** with the years (0.02 → 0.11).

### 3.2 A Champions League season was lost, with 180 M of prize money (found by this attribution)

The prize column of the identity alternates between **≈ 388 M and ≈ 209 M** in several seasons of the baseline careers
(Man City: seasons 5, 7, 8, 10; Thionville: 2, 4; WBA: 9), while the generated world is a constant 251 M. 180 M a season is
the Champions League. The probe's new `euro_event` lines show why (Thionville seed 13, 2027):

```
date=2027-06-08 comp=eu-ucl season_field=2027 fixtures=0 stage=Created draw_error=searchExhausted
```

The edition was renewed at the rollover but **never drawn**: no fixtures for the whole season, no football, no prize money,
and nothing in `Invariants`/`Lifecycle` or in CAREER10's "every league complete" noticed (a competition with no fixtures
is "complete"). Cause, reproduced on the exact field (36 clubs recorded by `refused_field`; six Italian, five English, five
Spanish, four German; the pot split puts **four Italian clubs among the nine of pot 4**): the pot-level counts pass
(`pots::relax` finds nothing to trade), the seeded search finds no draw from any of its 24 restarts, and **neither does any
of 93 retries from other streams** (the retry hook also looked only for the edition *after* a refused one, a year away).
Of the 41 single trades across a pot boundary, exactly one makes the field drawable: the Italian club nearest the boundary
moves up a pot.

Fix (`b6b9e7c5`): after an exhausted search the most crowded association-in-a-pot trades one club across the boundary,
**recorded** like `relax`'s own trades (`pot_adjustments`), up to four times; and a refused edition is retried for **its own
season** until its opener. Regression: `a_field_the_search_could_not_draw_is_drawn_after_one_recorded_trade` (the recorded
real field: red before — "no try of 93 drew the field" —, green after with exactly the trade above), plus the retry tests and
a `serde` default for the new `draw_attempts` counter (old saves load with none counted). **Result, same seeds:** the Champions League is drawn and played in all 30 career-seasons of the three final FM24 careers
(`eu-ucl 189/189` every season; prize money 384–392 M every season, §7.2), where HEAD lacked it in 7 of 30. The Thionville
season that could not be drawn is drawn. **Open:** the pot-count check is
necessary, not sufficient; other fields may need more than four trades or a stronger search.

### 3.3 Where the cash is, and what it does

AI clubs' cash is inert except through one channel: **`end_of_season/mod.rs:1058` sets every club's transfer budget to 15 % of
its cash at each rollover**, and an AI purchase needs `min(transfer_budget, cash) ≥ fee` (`affordability.rs`). A club whose
cash grows 4.5× therefore has an envelope 4.5× larger, and the pool of players it can afford grows with it (§4.4).

### 3.4 Decision: no economic parameter changed

The brief forbids a generic cash sink, a forced spend, an annual reset, a wage rise made to drain cash, a manufactured
insolvency and a flattening of the big/small distinction; it asks for a calibration that is *justified* and that
*demonstrably improves a diagnosed defect*. What is diagnosed is a structural surplus that comes from three places no
mechanism of this mission owns: (1) the importer's operating result (`tv + other − other costs`) which sets the opening
income; (2) the board's wage plan, 55–80 % of income by reputation (`ai_budget_review::wage_share`), which the owner chose in
F5.1; (3) a closed economy with no owner dividend or external sink. Each candidate correction (a higher wage share, a larger
upkeep, a reserve-responsive wage budget, a revenue-based transfer envelope) moves the market, the wage competition and the
five-year validations of MARKET7/DATA8/GAMEPLAY9 together, and the evidence this mission could gather in the time (three FM24
careers and one generated career per variant, ten seasons, one seed per club) is enough to *diagnose* it and not enough to
justify *which* of them. So none was applied; the accounting is exact, no club is insolvent, the wage budget is respected, and
the distinction between big and small clubs is intact (operating result 62–72 M vs 2–5 M per club). **Recommendation for the
owner**, in order of how little each disturbs the rest: (a) a revenue-based ceiling on the transfer envelope (§4.4) — removes
the link that turns cash into market volume; (b) a reserve-responsive wage plan (the 5 % allowance of
`target_weekly_budget` generalised to depth of reserves); (c) accept the accumulation as the long-run state of a closed
economy. Verdict: **CONDITIONAL GO** (stable, reconciled, no instability; the accumulation is a documented model property).

## 4. A3 — market drift

### 4.1 Baseline comparison

The earlier inability to build the CAREER10 example on the pre-GAMEPLAY9 commit was solved by a measurement-only observer
that reads public state only and buckets transfers by **calendar month** (summer = June–September, winter =
December–February), so one definition applies to every build; the baseline build has no winter window and its January
transfers are zero by construction. Three builds, identical source data, club (West Bromwich), scope and seed (12), ten
seasons: `7888b4c6` (pre-GAMEPLAY9, worktree `wt-baseline`, own target dir), `457d97aa` (HEAD, worktree `wt-head`), and this
mission's final commit. Production code of the baseline was not modified.

(Tables in §7.)

* **The drift pre-dates GAMEPLAY9.** Baseline permanent transfers per season: 273, 261, 202, **86**, 141, 214, 252, 325, 435,
  **596** — a 7× rise from season 4 to 10, with the free-agent signings flat (1 300–1 500) and **resales within 180 days of
  arrival rising 51 → 89**. HEAD: 324, 275, 268, 268, 326, 318, 423, 571, 760, **950** (summer 542, winter 408). GAMEPLAY9 did
  not create the growth; its January window adds a further 40–70 % of volume in the late seasons.
* The winter share converges on the summer one in HEAD (winter / summer: 0.15, 0.12, 0.24, 0.9, 0.6, 0.77, 0.9, 1.05, 1.02,
  0.75), where a January window should stay a repair window.

### 4.2 The winter gate (A3.2)

`transfers/market.rs` lets a club shop when it has an *unmet need*, `positional_need || squad_need || loan_need`. The
participation counters (`market_participation`) show what each flag is worth, per club-day, in the FM24 world:

| window | club-days | positional | urgent squad | **loan need** | clubs selected |
|---|---|---|---|---|---|
| summer, season 2 | 22 557 | 799 (4 %) | 6 755 (30 %) | **20 895 (93 %)** | 6 528 |
| winter, season 2 | 9 579 | 329 (3 %) | 2 865 (30 %) | **8 784 (92 %)** | 3 784 (40 %) |

`loan_need` is "some player of a position the club could improve on is listed for loan somewhere in the world", which is
true of nearly every club on nearly every day; counting it as a reason to shop made the January patience gate wait for
nobody (selected clubs: 45 % of club-days in January, as in summer).

Correction (`d6a3e793`): in January only a **bare position, an urgent squad hole or table pressure** takes a club to the
market; a loan need alone does not. The summer rule is **unchanged** (the same breadth is visible there, 93 %: reported, not
touched: MARKET7/DATA8/GAMEPLAY9's summer calibration is the owner's). The gate does not touch affordability, consent,
registration or sporting-value guards, adds no quota and does not close the window to the owner.

Effect (final commit, same seeds; tables in §7): January club-days selected 40–46 % → 13–23 %; January transfers a season
(WBA) 43, 30, 52, 127, 123, 138, 201, 293, 384, 408 → 22, 15, 21, 34, 42, 71, 61, 76, 127, 149; winter / summer in season 10
0.75 → 0.26 (the generated world's 0.35 ± 0.05). A pressed club (title race, relegation fight) still shops on some days, a club
with a major injury or a bare position still acts at once.

### 4.3 Free-agent pool and churn

The pool of genuine free agents (national-pool fillers excluded): FM24 3 000 at the opening, 1 497 after season 1, 2 802
after season 2 (CAREER10's wider count, fillers included: 2 830, 3 710, 6 103, 6 744, 5 563, 4 105, 4 731, 4 351, 3 342,
2 804); it follows the release timing (up to 2 500 releases a season at the rollover) and
the periodic newgen bursts of §1.3, not a recruitment boundary. **It was not inflated.** Resale within 180 days of arrival:
see the churn column of §7; it grows with total volume (23 % of season-10 purchases at HEAD, 19 % in the final build) and the winter fix removes a
part of it; no further churn mechanism was *established* (a purchase the buyer then sells is also a legitimate sale to a
better-fitting club), so none was changed.

### 4.4 What remains, and why

After the winter fix the total still climbs from season 4 (WBA seasons 4–10: 204, 252, 335, 342, 372, 617, 728). The mechanism visible
in the code and in the tables is §3.3: cash ×4.5 → transfer envelope ×4.5 → more affordable targets; the same years show
transfer spend / revenue rising 0.02 → 0.11 in every class. The opening is the cash-poor end of that curve (FM24 clubs open
with a median 12 M against revenue of tens of millions), so the first seasons are the quiet ones; 600–950 permanent transfers
among 310 clubs is 2–3 a club a season, which is a realistic steady-state volume; **it never reaches a plateau because the
cash does not**. Recommended, not applied (§3.4): a revenue-based ceiling on the envelope. Verdict: **winter window
CONDITIONAL GO / market equilibrium CONDITIONAL GO**.

## 5. A5 — persistence and the opening world

### 5.1 The competition order

`reload_order_probe` (new): an FM24 career is saved to a real SQLite file and loaded; three more copies of the same opening
(original, SQLite reload, original **merely re-listed in the reloaded order**, serde round trip) are played for 60 days.

* The first reload re-lists the 22 competitions (`order_changed=true`): a new world lists `eu-ucl eu-uecl eu-uel fm-cup-… fm-k-…`,
  the store reads `ORDER BY priority ASC, season DESC, name ASC` back.
* **User-visible:** the frontend derives the session's competition from the first listed one the club plays in
  (`deriveSessionState`): for West Bromwich that was `fm-cup-en_facup` before the first reload and `fm-k-9` (the league, the
  backend's own choice) after. Fixed in the store (`8f738367`, three tests).
* **It changes the simulation:** after 60 days the re-listed copy differs from the original by one news line, exactly as the
  SQLite reload does; the serde round trip (same order) is identical. So the order is not harmless.
* Fix (`bac273c6`): `Game::list_competitions_in_saved_order`, called when a career begins, with the store's comparator
  (a parity test in `db` loads a scrambled game and checks both orders agree). **40 of 40** season-end reloads in the final
  careers are `identical=true` and `competition_order_changed=false` (HEAD: true at season 1 of every FM24 career).

### 5.2 Fingerprint exclusions and content vs order

The harness compares reloads on a canonical, order-insensitive text *without* the never-saved squad-floor top-up log
(`top_up …`): that log is a session diagnostic that is not persisted by design (see `Game::squad_floor_top_ups`), so its
exclusion is "demonstrably transient". The persistence line now reports **content** (`identical`) and **order**
(`competition_order_changed`) separately; the cross-check above (A vs C) is what proved the order matters.

### 5.3 Opening squads

See §1.2: no registry club has an invalid opening squad; nothing was invented, deleted or generated to make it so.

## 6. Validation (A6)

Staged, as asked: unit and targeted tests → 2-season reproductions (the draw, the order probe) → matched ten-season careers.
Matrix (identical source data, club, scope, seed; baseline = `457d97aa`, final = this branch's last commit):

| career | club | seed | role |
|---|---|---|---|
| mid-table (development) | West Bromwich, Championship, rep 647 | 12 | the mechanisms were diagnosed on this career |
| elite (evaluation) | Manchester City, rep 900 | 11 | not used to diagnose |
| constrained (evaluation) | Thionville, Ligue 3, rep 100 | 13 | not used to tune the winter gate (used to find the lost season) |
| generated control | Liverpool City, 440 clubs | 31 | independent control |

Final-commit results are in §7 (`C10_VIOLATION` lines, `Invariants` and `Lifecycle` verdicts, population and economy
tables). The previous 75-season matrix was **not** rerun.

## 7. Tables (generated by `scripts/balance11/economy_tables.py` from the retained logs)

### 7.1 Market, West Bromwich seed 12, three builds

Baseline `7888b4c6` (no winter window by construction), HEAD `457d97aa`, final.

#### base-mid-westbrom.stdout

| season | permanent transfers | summer | winter | free-agent signings | resold or released within 180 days of arriving | winter club-days selected / all | winter urgent need share |
|---|---|---|---|---|---|---|---|
| 0 | 0 | 0 | 0 | 0 | 0 | 0 / 0 | n/a |
| 1 | 273 | 273 | 0 | 447 | 21 | 0 / 0 | n/a |
| 2 | 261 | 261 | 0 | 1325 | 61 | 0 / 0 | n/a |
| 3 | 202 | 202 | 0 | 1435 | 31 | 0 / 0 | n/a |
| 4 | 86 | 86 | 0 | 1364 | 51 | 0 / 0 | n/a |
| 5 | 141 | 141 | 0 | 1478 | 8 | 0 / 0 | n/a |
| 6 | 214 | 214 | 0 | 1390 | 23 | 0 / 0 | n/a |
| 7 | 252 | 252 | 0 | 1351 | 28 | 0 / 0 | n/a |
| 8 | 325 | 325 | 0 | 1543 | 57 | 0 / 0 | n/a |
| 9 | 435 | 435 | 0 | 1579 | 82 | 0 / 0 | n/a |
| 10 | 596 | 596 | 0 | 1441 | 89 | 0 / 0 | n/a |

#### headobs-mid-westbrom.stdout

| season | permanent transfers | summer | winter | free-agent signings | resold or released within 180 days of arriving | winter club-days selected / all | winter urgent need share |
|---|---|---|---|---|---|---|---|
| 0 | 0 | 0 | 0 | 0 | 0 | 0 / 0 | n/a |
| 1 | 324 | 281 | 43 | 439 | 43 | 3928 / 9579 | 69 % (positional+squad, may overlap) |
| 2 | 275 | 245 | 30 | 1247 | 55 | 3784 / 9579 | 33 % (positional+squad, may overlap) |
| 3 | 268 | 216 | 52 | 1364 | 46 | 3908 / 9579 | 30 % (positional+squad, may overlap) |
| 4 | 268 | 141 | 127 | 1255 | 35 | 4397 / 9579 | 30 % (positional+squad, may overlap) |
| 5 | 326 | 203 | 123 | 1391 | 22 | 4339 / 9579 | 35 % (positional+squad, may overlap) |
| 6 | 318 | 180 | 138 | 1337 | 53 | 4364 / 9579 | 33 % (positional+squad, may overlap) |
| 7 | 423 | 222 | 201 | 1323 | 72 | 4307 / 9579 | 33 % (positional+squad, may overlap) |
| 8 | 571 | 278 | 293 | 1440 | 97 | 4320 / 9579 | 33 % (positional+squad, may overlap) |
| 9 | 760 | 376 | 384 | 1349 | 110 | 4271 / 9579 | 36 % (positional+squad, may overlap) |
| 10 | 950 | 542 | 408 | 1403 | 221 | 4232 / 9579 | 41 % (positional+squad, may overlap) |

#### final-mid-westbrom.stdout

| season | permanent transfers | summer | winter | free-agent signings | resold or released within 180 days of arriving | winter club-days selected / all | winter urgent need share |
|---|---|---|---|---|---|---|---|
| 0 | 0 | 0 | 0 | 0 | 0 | 0 / 0 | n/a |
| 1 | 303 | 281 | 22 | 438 | 30 | 2245 / 9579 | 68 % (positional+squad, may overlap) |
| 2 | 264 | 249 | 15 | 1271 | 58 | 1441 / 9579 | 33 % (positional+squad, may overlap) |
| 3 | 281 | 260 | 21 | 1329 | 30 | 1231 / 9579 | 26 % (positional+squad, may overlap) |
| 4 | 204 | 170 | 34 | 1328 | 56 | 1301 / 9579 | 30 % (positional+squad, may overlap) |
| 5 | 252 | 210 | 42 | 1388 | 12 | 1665 / 9579 | 34 % (positional+squad, may overlap) |
| 6 | 335 | 264 | 71 | 1342 | 24 | 1681 / 9579 | 37 % (positional+squad, may overlap) |
| 7 | 342 | 281 | 61 | 1325 | 43 | 1485 / 9579 | 34 % (positional+squad, may overlap) |
| 8 | 372 | 296 | 76 | 1433 | 63 | 1593 / 9579 | 35 % (positional+squad, may overlap) |
| 9 | 617 | 490 | 127 | 1468 | 139 | 1786 / 9579 | 42 % (positional+squad, may overlap) |
| 10 | 728 | 579 | 149 | 1421 | 135 | 1956 / 9579 | 44 % (positional+squad, may overlap) |


### 7.2 Permanent transfers per season, HEAD vs final (total / summer / winter) and continental prize money (M)

**Manchester City (seed 11)**

| season | HEAD | final | prize HEAD | prize final |
|---|---|---|---|---|
| 1 | 296 / 264 / 32 | 279 / 264 / 15 | 390 | 390 |
| 2 | 246 / 218 / 28 | 245 / 232 / 13 | 389 | 390 |
| 3 | 255 / 194 / 61 | 204 / 192 / 12 | 389 | 389 |
| 4 | 254 / 156 / 98 | 186 / 145 / 41 | 391 | 391 |
| 5 | 273 / 164 / 109 | 249 / 192 / 57 | 210 | 389 |
| 6 | 386 / 193 / 193 | 273 / 192 / 81 | 389 | 389 |
| 7 | 415 / 210 / 205 | 401 / 304 / 97 | 209 | 389 |
| 8 | 628 / 335 / 293 | 435 / 330 / 105 | 209 | 389 |
| 9 | 808 / 406 / 402 | 437 / 284 / 153 | 390 | 389 |
| 10 | 983 / 549 / 434 | 718 / 554 / 164 | 210 | 390 |

**Thionville (seed 13)**

| season | HEAD | final | prize HEAD | prize final |
|---|---|---|---|---|
| 1 | 337 / 294 / 43 | 335 / 294 / 41 | 387 | 387 |
| 2 | 345 / 312 / 33 | 324 / 305 / 19 | 210 | 386 |
| 3 | 295 / 245 / 50 | 263 / 247 / 16 | 387 | 387 |
| 4 | 302 / 206 / 96 | 226 / 186 / 40 | 210 | 387 |
| 5 | 300 / 204 / 96 | 286 / 253 / 33 | 388 | 387 |
| 6 | 387 / 218 / 169 | 310 / 276 / 34 | 387 | 388 |
| 7 | 506 / 279 / 227 | 333 / 280 / 53 | 387 | 387 |
| 8 | 628 / 332 / 296 | 421 / 340 / 81 | 387 | 388 |
| 9 | 645 / 351 / 294 | 399 / 333 / 66 | 388 | 386 |
| 10 | 852 / 493 / 359 | 661 / 509 / 152 | 386 | 389 |

**West Bromwich (seed 12)**

| season | HEAD | final | prize HEAD | prize final |
|---|---|---|---|---|
| 1 | 324 / 281 / 43 | 303 / 281 / 22 | 387 | 387 |
| 2 | 275 / 245 / 30 | 264 / 249 / 15 | 387 | 387 |
| 3 | 268 / 216 / 52 | 281 / 260 / 21 | 387 | 388 |
| 4 | 268 / 141 / 127 | 204 / 170 / 34 | 384 | 384 |
| 5 | 326 / 203 / 123 | 252 / 210 / 42 | 392 | 390 |
| 6 | 318 / 180 / 138 | 335 / 264 / 71 | 387 | 387 |
| 7 | 423 / 222 / 201 | 342 / 281 / 61 | 387 | 388 |
| 8 | 571 / 278 / 293 | 372 / 296 / 76 | 389 | 388 |
| 9 | 760 / 376 / 384 | 617 / 490 / 127 | 210 | 388 |
| 10 | 950 / 542 / 408 | 728 / 579 / 149 | 388 | 388 |


### 7.3 Economy, West Bromwich seed 12 (HEAD, then final)

#### head-mid-westbrom.stdout

| season | revenue B | wages B | staff B | upkeep B | surplus B | surplus % rev | system cash B | clubs in debt | median cash M | wage/rev maj / mid / small | op. result per club M maj / mid / small | transfer spend/rev maj / mid / small |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 14.61 | 7.65 | 0.85 | 1.17 | 4.93 | 34 % | 12.2 | 8 | 12 | 0.56 / 0.62 / 0.54 | 71.7 / 16.0 / 4.7 | 0.06 / 0.06 / 0.02 |
| 2 | 14.39 | 7.71 | 0.80 | 1.15 | 4.72 | 33 % | 16.9 | 15 | 17 | 0.56 / 0.63 / 0.58 | 69.8 / 15.4 / 4.2 | 0.02 / 0.03 / 0.03 |
| 3 | 14.75 | 8.33 | 0.80 | 1.13 | 4.48 | 30 % | 21.4 | 18 | 21 | 0.59 / 0.65 / 0.61 | 66.1 / 14.7 / 3.9 | 0.01 / 0.03 / 0.03 |
| 4 | 14.19 | 7.87 | 0.76 | 1.11 | 4.44 | 31 % | 25.8 | 15 | 26 | 0.58 / 0.64 / 0.60 | 65.9 / 14.5 / 3.9 | 0.02 / 0.03 / 0.04 |
| 5 | 14.02 | 8.15 | 0.79 | 1.08 | 4.01 | 29 % | 29.8 | 11 | 30 | 0.60 / 0.67 / 0.66 | 61.7 / 13.2 / 3.0 | 0.03 / 0.04 / 0.06 |
| 6 | 14.37 | 8.08 | 0.80 | 1.14 | 4.33 | 30 % | 34.2 | 8 | 36 | 0.60 / 0.64 / 0.61 | 61.9 / 14.8 / 3.8 | 0.03 / 0.05 / 0.05 |
| 7 | 14.40 | 8.10 | 0.81 | 1.13 | 4.35 | 30 % | 38.5 | 7 | 42 | 0.60 / 0.63 / 0.64 | 61.7 / 15.3 / 3.5 | 0.04 / 0.05 / 0.07 |
| 8 | 14.75 | 8.44 | 0.86 | 1.15 | 4.29 | 29 % | 42.8 | 8 | 47 | 0.60 / 0.65 / 0.67 | 63.8 / 14.7 / 3.2 | 0.05 / 0.07 / 0.09 |
| 9 | 13.59 | 8.15 | 0.84 | 1.08 | 3.52 | 26 % | 46.3 | 4 | 47 | 0.63 / 0.68 / 0.72 | 53.4 / 12.2 / 2.3 | 0.11 / 0.10 / 0.11 |
| 10 | 14.22 | 7.79 | 0.83 | 1.16 | 4.43 | 31 % | 50.8 | 1 | 54 | 0.58 / 0.62 / 0.65 | 63.9 / 15.7 / 3.3 | 0.04 / 0.11 / 0.10 |

#### final-mid-westbrom.stdout

| season | revenue B | wages B | staff B | upkeep B | surplus B | surplus % rev | system cash B | clubs in debt | median cash M | wage/rev maj / mid / small | op. result per club M maj / mid / small | transfer spend/rev maj / mid / small |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 14.61 | 7.65 | 0.85 | 1.17 | 4.93 | 34 % | 12.2 | 9 | 12 | 0.56 / 0.62 / 0.54 | 71.5 / 16.0 / 4.7 | 0.05 / 0.06 / 0.02 |
| 2 | 14.39 | 7.72 | 0.80 | 1.15 | 4.71 | 33 % | 16.9 | 14 | 17 | 0.56 / 0.63 / 0.58 | 69.7 / 15.4 / 4.1 | 0.01 / 0.03 / 0.02 |
| 3 | 14.74 | 8.34 | 0.81 | 1.13 | 4.47 | 30 % | 21.4 | 16 | 22 | 0.59 / 0.66 / 0.61 | 66.5 / 14.5 / 3.9 | 0.02 / 0.03 / 0.03 |
| 4 | 14.22 | 7.92 | 0.76 | 1.11 | 4.43 | 31 % | 25.8 | 13 | 26 | 0.59 / 0.63 / 0.60 | 63.5 / 14.9 / 3.9 | 0.02 / 0.03 / 0.02 |
| 5 | 14.02 | 8.16 | 0.79 | 1.08 | 3.99 | 28 % | 29.8 | 12 | 30 | 0.61 / 0.66 / 0.66 | 59.8 / 13.5 / 3.0 | 0.01 / 0.03 / 0.04 |
| 6 | 14.42 | 8.07 | 0.80 | 1.15 | 4.40 | 30 % | 34.2 | 8 | 35 | 0.59 / 0.64 / 0.62 | 64.0 / 14.9 / 3.7 | 0.04 / 0.04 / 0.05 |
| 7 | 14.43 | 8.12 | 0.81 | 1.14 | 4.35 | 30 % | 38.5 | 6 | 38 | 0.59 / 0.64 / 0.64 | 63.6 / 15.0 / 3.4 | 0.07 / 0.05 / 0.04 |
| 8 | 14.74 | 8.49 | 0.87 | 1.15 | 4.24 | 29 % | 42.8 | 5 | 44 | 0.60 / 0.66 / 0.66 | 63.9 / 14.1 / 3.3 | 0.06 / 0.04 / 0.05 |
| 9 | 14.00 | 8.14 | 0.84 | 1.11 | 3.90 | 28 % | 46.7 | 3 | 46 | 0.60 / 0.66 / 0.71 | 60.2 / 13.5 / 2.4 | 0.07 / 0.07 / 0.10 |
| 10 | 14.19 | 7.88 | 0.84 | 1.15 | 4.30 | 30 % | 51.0 | 1 | 52 | 0.59 / 0.62 / 0.66 | 61.7 / 15.4 / 3.1 | 0.07 / 0.08 / 0.09 |


### 7.4 Economy, Manchester City seed 11 and Thionville seed 13 (final)

#### final-elite-mancity.stdout

| season | revenue B | wages B | staff B | upkeep B | surplus B | surplus % rev | system cash B | clubs in debt | median cash M | wage/rev maj / mid / small | op. result per club M maj / mid / small | transfer spend/rev maj / mid / small |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 14.64 | 7.66 | 0.85 | 1.17 | 4.96 | 34 % | 12.2 | 9 | 11 | 0.55 / 0.62 / 0.55 | 73.0 / 16.0 / 4.6 | 0.06 / 0.07 / 0.01 |
| 2 | 14.40 | 7.69 | 0.80 | 1.14 | 4.77 | 33 % | 17.0 | 13 | 16 | 0.55 / 0.63 / 0.58 | 72.2 / 15.2 / 4.2 | 0.02 / 0.03 / 0.02 |
| 3 | 14.70 | 8.27 | 0.81 | 1.11 | 4.51 | 31 % | 21.5 | 16 | 20 | 0.58 / 0.65 / 0.63 | 69.6 / 14.5 / 3.6 | 0.01 / 0.03 / 0.02 |
| 4 | 14.40 | 8.04 | 0.77 | 1.10 | 4.47 | 31 % | 26.0 | 12 | 25 | 0.57 / 0.65 / 0.61 | 68.8 / 14.2 / 3.8 | 0.02 / 0.03 / 0.02 |
| 5 | 13.84 | 7.92 | 0.77 | 1.05 | 4.09 | 30 % | 30.1 | 10 | 30 | 0.57 / 0.67 / 0.66 | 67.7 / 12.4 / 2.9 | 0.04 / 0.04 / 0.03 |
| 6 | 14.38 | 7.96 | 0.79 | 1.14 | 4.48 | 31 % | 34.5 | 11 | 35 | 0.57 / 0.64 / 0.63 | 68.0 / 14.8 / 3.5 | 0.03 / 0.05 / 0.03 |
| 7 | 14.34 | 7.97 | 0.80 | 1.12 | 4.45 | 31 % | 39.0 | 8 | 41 | 0.57 / 0.65 / 0.63 | 69.3 / 14.1 / 3.6 | 0.05 / 0.07 / 0.04 |
| 8 | 14.71 | 8.27 | 0.85 | 1.14 | 4.45 | 30 % | 43.4 | 7 | 45 | 0.58 / 0.64 / 0.68 | 69.1 / 14.9 / 3.0 | 0.06 / 0.08 / 0.06 |
| 9 | 13.96 | 7.96 | 0.83 | 1.08 | 4.09 | 29 % | 47.5 | 6 | 48 | 0.58 / 0.66 / 0.70 | 65.7 / 13.5 / 2.5 | 0.03 / 0.07 / 0.07 |
| 10 | 14.38 | 7.84 | 0.84 | 1.14 | 4.55 | 32 % | 52.1 | 2 | 55 | 0.56 / 0.64 / 0.64 | 70.7 / 14.6 / 3.5 | 0.09 / 0.08 / 0.07 |

#### final-low-thionville.stdout

| season | revenue B | wages B | staff B | upkeep B | surplus B | surplus % rev | system cash B | clubs in debt | median cash M | wage/rev maj / mid / small | op. result per club M maj / mid / small | transfer spend/rev maj / mid / small |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 14.62 | 7.66 | 0.85 | 1.17 | 4.94 | 34 % | 12.2 | 8 | 11 | 0.56 / 0.62 / 0.54 | 71.5 / 16.0 / 4.7 | 0.11 / 0.10 / 0.02 |
| 2 | 14.43 | 7.71 | 0.80 | 1.15 | 4.77 | 33 % | 17.0 | 14 | 16 | 0.56 / 0.62 / 0.59 | 70.1 / 15.8 / 4.1 | 0.02 / 0.03 / 0.03 |
| 3 | 14.76 | 8.36 | 0.80 | 1.13 | 4.46 | 30 % | 21.4 | 19 | 21 | 0.59 / 0.65 / 0.61 | 65.4 / 14.7 / 4.0 | 0.02 / 0.04 / 0.03 |
| 4 | 14.40 | 8.15 | 0.78 | 1.12 | 4.35 | 30 % | 25.8 | 16 | 26 | 0.59 / 0.65 / 0.61 | 63.4 / 14.4 / 3.8 | 0.02 / 0.03 / 0.03 |
| 5 | 13.79 | 7.99 | 0.77 | 1.07 | 3.96 | 29 % | 29.7 | 12 | 32 | 0.60 / 0.66 / 0.65 | 59.8 / 13.1 / 3.1 | 0.04 / 0.05 / 0.04 |
| 6 | 14.40 | 8.10 | 0.80 | 1.16 | 4.34 | 30 % | 34.1 | 8 | 36 | 0.60 / 0.63 / 0.63 | 60.8 / 15.5 / 3.5 | 0.04 / 0.06 / 0.05 |
| 7 | 14.41 | 8.15 | 0.81 | 1.12 | 4.32 | 30 % | 38.4 | 6 | 40 | 0.60 / 0.64 / 0.63 | 62.4 / 14.7 / 3.6 | 0.05 / 0.06 / 0.04 |
| 8 | 14.75 | 8.49 | 0.86 | 1.16 | 4.24 | 29 % | 42.6 | 6 | 45 | 0.60 / 0.66 / 0.67 | 64.0 / 14.3 / 3.1 | 0.05 / 0.06 / 0.05 |
| 9 | 14.00 | 8.17 | 0.84 | 1.11 | 3.88 | 28 % | 46.5 | 3 | 48 | 0.60 / 0.67 / 0.69 | 60.8 / 12.8 / 2.6 | 0.04 / 0.05 / 0.05 |
| 10 | 14.20 | 7.86 | 0.84 | 1.15 | 4.34 | 31 % | 50.9 | 3 | 54 | 0.59 / 0.63 / 0.65 | 63.6 / 15.1 / 3.2 | 0.10 / 0.06 / 0.07 |


### 7.5 Economy, generated world seed 31 (final)

#### final-gen-a.stdout

| season | revenue B | wages B | staff B | upkeep B | surplus B | surplus % rev | system cash B | clubs in debt | median cash M | wage/rev maj / mid / small | op. result per club M maj / mid / small | transfer spend/rev maj / mid / small |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 6.57 | 3.00 | -0.00 | 0.69 | 2.88 | 44 % | 4.4 | 0 | 7 | 0.41 / 0.45 / 0.51 | 16.3 / 8.7 / 2.9 | 0.01 / 0.00 / 0.01 |
| 2 | 6.41 | 3.92 | -0.00 | 0.74 | 1.75 | 27 % | 6.2 | 0 | 10 | 0.58 / 0.60 / 0.66 | 9.4 / 5.5 / 1.7 | 0.01 / 0.01 / 0.01 |
| 3 | 6.89 | 4.31 | -0.00 | 0.81 | 1.77 | 26 % | 7.9 | 0 | 13 | 0.61 / 0.61 / 0.66 | 8.9 / 5.6 / 1.8 | 0.06 / 0.05 / 0.03 |
| 4 | 6.66 | 4.12 | -0.00 | 0.78 | 1.75 | 26 % | 9.7 | 0 | 16 | 0.60 / 0.61 / 0.65 | 9.1 / 5.2 / 1.9 | 0.11 / 0.10 / 0.06 |
| 5 | 6.68 | 4.48 | -0.00 | 0.80 | 1.40 | 21 % | 11.1 | 0 | 19 | 0.66 / 0.66 / 0.69 | 6.9 / 4.2 / 1.6 | 0.08 / 0.07 / 0.05 |
| 6 | 6.29 | 4.59 | -0.00 | 0.74 | 0.96 | 15 % | 12.1 | 0 | 20 | 0.72 / 0.72 / 0.75 | 4.7 / 3.0 / 1.0 | 0.09 / 0.08 / 0.04 |
| 7 | 6.77 | 4.75 | -0.00 | 0.80 | 1.22 | 18 % | 13.3 | 0 | 22 | 0.68 / 0.69 / 0.74 | 6.1 / 3.9 / 1.2 | 0.08 / 0.07 / 0.03 |
| 8 | 6.66 | 4.59 | -0.00 | 0.81 | 1.27 | 19 % | 14.5 | 0 | 23 | 0.66 / 0.68 / 0.74 | 6.9 / 4.0 / 1.1 | 0.07 / 0.07 / 0.03 |
| 9 | 6.73 | 4.72 | -0.00 | 0.81 | 1.20 | 18 % | 15.7 | 0 | 26 | 0.65 / 0.70 / 0.75 | 7.5 / 3.6 / 1.1 | 0.11 / 0.09 / 0.03 |
| 10 | 6.30 | 4.78 | -0.00 | 0.75 | 0.77 | 12 % | 16.5 | 0 | 27 | 0.72 / 0.76 / 0.78 | 4.6 / 2.2 / 0.8 | 0.15 / 0.10 / 0.03 |


### 7.6 Population reconciliation, West Bromwich (final) and generated (final)

#### final-mid-westbrom.stdout

| season | in-season change | rollover: opening | + newgens | + registry | - retired | - other | closing | reconciles |
|---|---|---|---|---|---|---|---|---|
| 1 | +0 | 16609 | 662 | 0 | 1533 | 0 | 15738 | True |
| 2 | +0 | 15738 | 1844 | 0 | 1000 | 0 | 16582 | True |
| 3 | +0 | 16582 | 1209 | 0 | 2098 | 0 | 15693 | True |
| 4 | +0 | 15693 | 776 | 0 | 2238 | 0 | 14231 | True |
| 5 | +0 | 14231 | 666 | 0 | 2084 | 0 | 12813 | True |
| 6 | +0 | 12813 | 1862 | 0 | 1481 | 0 | 13194 | True |
| 7 | +0 | 13194 | 1262 | 0 | 1790 | 0 | 12666 | True |
| 8 | +0 | 12666 | 725 | 0 | 1589 | 0 | 11802 | True |
| 9 | +0 | 11802 | 648 | 0 | 1045 | 0 | 11405 | True |
| 10 | +0 | 11405 | 1841 | 0 | 884 | 0 | 12362 | True |

#### final-gen-a.stdout

| season | in-season change | rollover: opening | + newgens | + registry | - retired | - other | closing | reconciles |
|---|---|---|---|---|---|---|---|---|
| 1 | +0 | 13867 | 1379 | 0 | 942 | 0 | 14304 | True |
| 2 | +0 | 14304 | 1195 | 0 | 684 | 0 | 14815 | True |
| 3 | +0 | 14815 | 1709 | 0 | 808 | 0 | 15716 | True |
| 4 | +0 | 15716 | 1427 | 0 | 987 | 0 | 16156 | True |
| 5 | +0 | 16156 | 1113 | 0 | 1089 | 0 | 16180 | True |
| 6 | +0 | 16180 | 969 | 0 | 1060 | 0 | 16089 | True |
| 7 | +0 | 16089 | 1971 | 0 | 1133 | 0 | 16927 | True |
| 8 | +0 | 16927 | 1503 | 0 | 1515 | 0 | 16915 | True |
| 9 | +0 | 16915 | 1004 | 0 | 1500 | 0 | 16419 | True |
| 10 | +0 | 16419 | 895 | 0 | 1158 | 0 | 16156 | True |


### 7.7 Verdicts of the final careers

| career | seasons | invariants | lifecycle | `C10_VIOLATION` lines | reloads identical, order unchanged |
|---|---|---|---|---|---|
| elite-mancity | 10 | true | true | 0 | 10 of 10 |
| gen-a | 10 | true | true | 0 | 10 of 10 |
| low-thionville | 10 | true | true | 0 | 10 of 10 |
| mid-westbrom | 10 | true | true | 0 | 10 of 10 |

## 8. What was not done

* No change to the economy (§3.4). No native GUI (PLAYTEST12 §2).
* One seed per club and per variant: the intervals the CAREER10/GAMEPLAY9 studies used three seeds for are not reproduced
  here; the winter result is a direction measured on four careers, not an interval.
* The summer need flags are as broad as the winter ones were; reported, not changed.
* Fields the pot trades cannot make drawable are still refused (and now retried for their own season).

## 9. Reproduction and retained logs

```bash
cd src-tauri && cargo build --release -p season-harness --example career10 --example reload_order_probe
scripts/balance11/run_career.sh <out> <binary> <label> fm24:fm-c-439 10 12      # copies the binary first
python3 scripts/balance11/economy_tables.py economy|market|population <out>/<label>.stdout
node scripts/balance11/tab-audit.mjs --shots <dir> [--pages home,squad]           # PLAYTEST12
```

Retained in `~/apfm-scratch/balance11/`: `head/` (HEAD, FM24 ×3 + generated), `headobs/` and `baseline/` (WBA with the
participation observer), `fix/` and `final/` (the corrected builds), `euro/` (the Champions League reproductions: `euro2-…`
the refusal, `drawfield-…` the recorded field), `reload-probe2.out`, `redcheck/`, `mutation-draw.log`, `BASELINE.txt`, the
`career10_*` binaries (each copied under its own name). Source DB SHA-256 after: see the final message.

## 10. Final delivery

### 10.1 Verdicts

| Area | Verdict | Why |
|---|---|---|
| Long-term economic equilibrium | **CONDITIONAL GO** | exact and reconciled, no insolvency, wage budgets respected, big/small distinction intact; a structural 26–34 % surplus accumulates linearly (12 → 51 B); not changed, owner policy (§3.4) |
| Long-term market equilibrium | **CONDITIONAL GO** | the January gate defect is fixed (winter 26 % of summer instead of 75 %, total −22 to −27 % in season 10); the growth that remains pre-dates GAMEPLAY9 and tracks the cash-based transfer envelope (§4.4) |
| Registration integrity | **GO** | no club over the limit by either measure in any season of any career; the shield/review contradiction is fixed |
| Population integrity | **GO** | reconciles exactly in every stretch of every career; nothing removed silently; no uncontrolled generation (the FM24 pool shrinks 30 % then rebounds: noted) |
| Persistence | **GO** | competition order fixed; 40 of 40 final-career reloads identical in content and order |
| Competition integrity (new) | **CONDITIONAL GO** | the lost Champions League season is fixed on the recorded field and in 30 of 30 career-seasons; a field needing more than four trades is still refused |
| Management / Scouting / Transfer / Live 2D UX | **CONDITIONAL GO** | see PLAYTEST12 §10: tests and a headless browser audit, not the window |
| Frontend synchronisation | **GO** for the cases PLAYTEST12 §7 lists | |
| Native macOS validation | **NO GO — not performed** | no display or assistive access in this environment |
| Combined 2D beta readiness | **CONDITIONAL GO** | the simulation side is in better shape than at 457d97aa (a lost European season, a market gate that waited for nobody, a reload that changed the world); the experience side is unverified from the window |

### 10.2 Commits (all on `apfm/main`, initial `457d97aa`)

Functional, each independently auditable: `1565e8dc` registration shield; `bac273c6` competition order; `f2d1d042` + `b6b9e7c5`
draw retry and crowded-pot trade; `d6a3e793` winter gate; `f885b5da` store career boundary; `8f738367` session competition; `98c9133d`
squad sideways scroll; `645be376` formation note; `309944a6` news nesting. Measurement/tooling: `934488e5`, `6091100b`, `896089d4`,
`eec0396e`, `588df966`. Review follow-ups: `9cef566a`, `2bb27bc7`, `96a9d929`, `90579430`. `git diff --stat 457d97aa..HEAD`: 40 files, +3 228 / −204 before
the two documents.

**Which commit the careers ran at:** `96a9d929` (the four final careers). Later commits are a behaviour-neutral extraction of the
draw loop, visibility and test changes, two frontend notes, a type alias and documents; they were covered by the gates below,
not by a rerun of the ten-season careers.

### 10.3 Gates at the last code commit (`2bb27bc7`)

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | pass |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` (default and `--features mcp`) | pass, pass |
| `cargo test --locked --workspace` (default) | pass: 5 922 tests, 0 failed |
| `cargo test --locked --workspace --features mcp` | pass: 6010 tests, 0 failed |
| `npm test` | pass: 404 files, 3 608 tests, 4 skipped |
| `npm run build` (tsc + vite) | pass |
| `npm run lint` | pass (4 infos, pre-existing) |
| `npm run format:check` | pass |
| `npm run knip` | pass |
| `npm exec --no -- vitest run src/i18n` | pass (37). **No string was added** (the new note reuses `match.liveView.pauseToAct`/`…pausing`), so the i18n auditor had nothing to audit |
| Source-backed FM24 tests | the ten-season careers above (three FM24 careers, 40 reloads) |

Reviewers run (read-only): architecture, tests, dedup, accessibility. Findings acted on: `regenerate_for_season` over 100 lines
(extracted), a misplaced test doc, over-wide visibility, two non-discriminating tests, a duplicated screen-reader note, a
focus-ring `focus-within` (now `has-[:focus-visible]`) and `outline-none` (now `outline-hidden`). Findings **not** acted on,
recorded: the position-group index is copied in the harness (`squad_floor::group_index` is `pub(crate)`); the frontend mirrors the
backend's competition rule (a Rust-computed id would remove the mirror); the comparator mirrors the SQL `ORDER BY` (parity
test); the winter test checks a truth table and not the call site; a fixture that selects a player by generator name. Mutation
evidence exists for the registration shield (4 tests red on the old code), the draw retry (two mutations, each killed by its test),
the inbox career check and the store gate; **not** for the winter gate, the competition order and the crowded-pot trade beyond the
recorded real field (red before: the first replay refused).

### 10.4 Remaining issues

* **P1** none known open that blocks a local beta.
* **P2** structural cash accumulation (policy); market volume still grows with cash; a draw field the four trades cannot relieve is refused;
  the summer need flags are as broad as the winter ones were; Finances in French at 1024 px; the header buttons at the extra-large
  scale in German; the generic action-failure alert for a failed read.
* **P3** two empty `role=alert` regions on the Global Market; 640 px Global Market (below the minimum window).
* **Not verified at all:** the native window; ten of fifteen tabs rendered with data.

### 10.5 Source database

SHA-256 `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7` before (2026-12-01 17:36) and after (checked at the
end of the mission): identical. No personal save or installed world was opened.
