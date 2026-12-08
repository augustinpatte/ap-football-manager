# RELEASE20 — final 2D acceptance, delegated-market refinement and owner release

> **Historical report.** Moved from `docs/APFM_RELEASE20_FINAL_2D_ACCEPTANCE.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Initial `a06770fe` (REALISM18, pushed). Branch `apfm/main`. M12 (`apfm-match-lab`) pinned at **`06d59fb17a69223f52f71f04fa9e4324321fc4a3`** (was `28f34b10`), published on that repository's `b19/home-advantage` branch and resolvable on its remote.
Companion report: [`docs/validation/competitive-calibration.md`](competitive-calibration.md). Evidence and tools: `~/apfm-scratch/balance19/`.

## 0. Verdicts

| # | Subject | Verdict | Basis |
|---|---|---|---|
| 1 | Five-zone competitive balance | **CONDITIONAL GO** (baseline kept) | three rounds, no candidate met the frozen bar in LaLiga; LaLiga's strongest clubs still win ~half their seasons above 100 points (calibration §5–6) |
| 2 | M12 competitive balance | **CONDITIONAL GO** | monotone, agrees with the five-zone engine within sampling error at every gap; fewer goals and more draws (calibration §8) |
| 3 | Home advantage | **GO** | M12 had none (equal squads 1.36 / 1.37); now +0.41 against football's +0.40; neutral-venue finals get none, proved byte-identical to F5.3 |
| 4 | Cross-engine consistency | **CONDITIONAL GO** | the owner gains no edge by switching engine; goal rate differs by design (2.6 against 3.3) |
| 5 | Delegated recruitment | **GO** | scouting reaches free agents; paid, loan and free routes all exercised; squads, floors and registration unchanged in five long careers |
| 6 | Selling policies | **CONDITIONAL GO** | the stance now also decides how readily a spare is listed (unit and scenario tests with a negative control); matched multi-seed market careers were **not** re-run |
| 7 | Free-agent recruitment | **CONDITIONAL GO** | root cause found and fixed; a real imported free agent was discovered, offered, signed, registered and played 10 matches in a **staged** scenario; the natural pool is taken by AI clubs within 12 days, so the route will rarely fire |
| 8 | Registration and squad management | **GO** | no registration overrun in any long career (§7); the five-career summaries below |
| 9 | Financial integrity | **CONDITIONAL GO** | the 17–18 "unauthorized" wage rises are classified (§5); the guard's design allows them; no regression against the baseline code; economic verdicts PASS |
| 10 | Ten-season career sustainability | **GO** | three ten-season careers (revision 11 everything; generated everything, two seeds; generated default) PASS, reload-identical, no registration overrun, no collapse (§7) |
| 11 | Player ratings | **GO** | a reserve keeper can no longer be credited with saves; ties resolved by id |
| 12 | Match statistics | **GO** | the 23/400 shot mismatches were an audit gap, one accounting path pinned by a test; stored report outranks a stale snapshot |
| 13 | Historical presentation | **NOT DONE (P2)** | design recorded (§8); the owner's existing preference "no background rather than a misleading one" is not yet honoured for generated club/manager pasts |
| 14 | Persistence | **GO** | every long career saved, discarded and reloaded each season with identical fingerprints (§7) |
| 15 | Frontend interaction | **CONDITIONAL GO** | no browser journey was driven; the strongest level reached is stated in §9 |
| 16 | Visual acceptance | **CONDITIONAL GO** | 16/16 repository cases and 240/240 wider cases pass after one fix; headless Chrome, not the native window (§9) |
| 17 | Performance | **CONDITIONAL GO** | no hot path changed; rollover and total times of the long careers are in §7; no separate benchmark campaign |
| 18 | World installation | **GO (unchanged)** | no data-model change, revision 11 stays |
| 19 | Automated acceptance | **GO** | every gate green at the final functional commit (§10); ignored and skipped tests listed |
| 20 | Local macOS packaging | **GO (ad hoc)** | arm64 app and DMG built from the final commit, signature and bundle audited, isolated launch clean; not notarised (§12) |
| 21 | Native owner acceptance | **NOT VERIFIED** | **Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.** |
| 22 | Combined 2D product readiness | **CONDITIONAL GO — for the owner's local playtest** | no known P0; conditions: native GUI never operated, five-zone balance recorded and not retuned, history presentation not done, free agents rarely reachable (§15) |

## 1. Commits (initial `a06770fe`)

| commit | what |
|---|---|
| `dce8a345` | fix(ratings): an unused reserve keeper is never the keeper on the pitch for M12 saves |
| `600a5593`, `cf5c22ea` | study harnesses: controlled-gap output; free-agent funnel and staging |
| `e0f605e5` | fix(match): the stored report's marks and possession outrank a stale snapshot |
| `f30065be` | fix(delegation): the scouting duty sends a scout to free agents |
| `cc3affbc` | feat(delegation): the selling stance decides how readily a spare is listed |
| `7779b777` | test(engine): one accounting path of a report's shots (the 23/400 were an audit gap) |
| `664fac70` | feat(match): M12 pinned at `06d59fb1`; 2D matches get a home effect; a neutral-venue final gets none |
| `87bdd18f` | test: review findings; one `is_neutral_venue` rule for three callers |
| `f3c7195f` | fix(ui): the youth academy table scrolls inside its card at the minimum window in German |
| `55c1f125` | fix(contracts): one inbox message per free-agent signing — **final functional commit** |
| (this document and its companion) | docs |

Engine repository (`augustinpatte/apfm-match-lab`): `06d59fb1` `feat(b19): full_match_b19 - a home effect on contested possession`, branch `b19/home-advantage` (published, `git ls-remote` returns the SHA); tree at that commit: 648 tests passing. Its working tree carries a pre-existing uncommitted `Cargo.toml` licence edit and untracked `LICENSE`/`NOTICE`, which were **not** included.


## 2. What was wrong, and what is fixed

| Area | Confirmed root cause | Correction | Evidence |
|---|---|---|---|
| **Reserve keeper credited with saves** (E1) | M12 lists every squad member in its statistics, so the rating's presence map put an unused bench goalkeeper on the pitch from kick-off; the credit picked whichever keeper a `HashMap` yielded first | a player has a presence only with minutes or when a substitution names him; a tie is broken by id | 3 tests red before (4 saves credited to the reserve), green after; tie-break test added after the test review |
| **Stale snapshot beats the stored report** (E3) | an unfinished snapshot whose score equalled the final one kept its incomplete events; a snapshot's marks overrode the stored report's; a possession once marked unavailable stayed so | stored report wins; an unfinished snapshot is not trusted for events; "unavailable" is lifted when authoritative possession arrives; a measured 50/50 stays a measurement | 4 tests red before; the previous test that asserted the opposite was replaced on purpose |
| **No free agent ever signed** (C2) | the scouting duty only sent scouts to players at another club, a clubless player can never be "known" through a division, so no free agent could become a recruitment target: 3,000 free agents, **0 known** in 120 days | free agents on the free market are scouting targets and are not held to the fee budget; retired players and national-squad fillers are not | funnel study (§4), 2 new tests, 1 red before |
| **Selling stance only priced offers** (C1) | flexible and balanced were indistinguishable: every AI bid already cleared both thresholds | the stance also sets how many spares the assistant keeps listed (3 / 2 / 2 / 1) and whether mere surplus is listed (not by very firm; the books, leaving-anyway and funds reasons always are) | scenario test counts `[3, 2, 2, 0]`, red when the effect is removed |
| **2D matches had no home edge; finals got one in principle** (B) | M12 ignored `config.home_advantage`; the adapter always sent 0.5 | engine-side `full_match_b19` (a bounded shift on contested possession); pin updated; the adapter sends 0.0 at a neutral-venue final through the same `is_neutral_venue` rule the five-zone engine and the gate income use | engine: 8 tests, 648 passing; AP: adapter, runner and `is_neutral_venue` tests |
| **"23 of 400 sides: shots differ from shot events"** (E3) | an audit gap: the report counts a missed penalty as a shot (team and player), the audit's event list did not | the audit counts it; the one accounting path is pinned by `every_shot_event_is_one_team_shot_and_one_player_shot` | 200 matches, 400 sides, 0 mismatches |

Not changed on purpose: the five-zone calibration (calibration report §6), the buying stances, the 20 % recurring-revenue envelope, strict AI affordability, the registration and loan-hold rules.

## 3. Delegated authority (C4)

Not changed. REALISM18's hand-back behaviour (re-selecting a preset ends a stand-back; a manager's own lineup change stands for a week; protected players never sold; academy promotion controls; parent-club authority over loaned-out contracts) is covered by the existing suites, which passed (§10). A single new end-to-end scenario for "manual lineup, delegate again, promote a youngster, refuse a proposal, resume" was **not** written.

## 4. Free-agent recruitment evidence (C2)

`balance19_freeagents <club> <seed> <days> <every> [stage_day rank [report_n skip]]`, world revision 11, Full delegation from 1 June.

| club | free agents at day 0 | known to the club | would make the best eighteen | of those, keen to sign |
|---|---|---|---|---|
| Elche | 3,000 | **0** | 41 | 41 |
| Valencia | 3,000 | **0** | 15 | 15 |
| Osasuna | 3,000 | **0** | 7 | 5 (+2 hesitant) |
| Real Madrid | 3,000 | 0 | 0 | — |

(National-squad fillers excluded by `is_on_free_market`; an earlier count that included them had made 27 "useful" players that no club could sign.) The pool empties fast: at Elche the number of free agents who would make the best eighteen falls 41 → 30 (day 3) → 23 (day 6) → 9 (day 9) → **0 (day 12)**; the best free agent 82 → 74. A club's single field scout produced two reports in 60 days.
So the causes are, in the brief's terms: **B** (no legitimately known candidate — fixed) and **F** (rational preference: AI clubs take every useful free agent in twelve days, and a 30-place squad has no room before the window opens: `recruitNoPlace` on 1 June). A weak pool (A), interest filters (C), ranking (D) and the negotiation (E) were not the cause: 41 of 41 were keen.
With the fix the manager's own shortlist works: a free agent shortlisted on day 5 had a scout report within days (AI clubs signed him first, the unlucky case).

**Staged scenario** (the intervention is the scout's report only; everything after it is the real delegated engine): Osasuna, the report left by a scout's visit on a real imported free agent (a 29-year-old defender rated in the low 80s; his name and figures stay in the scratch log, not in this public repository), added on day 1 to the dossier and the attribute snapshot knowledge reads:
`4 June freeAgentOffered (55,000 a week)` → `5 June FreeAgentSigning` → `7 June recruitSigned (gain 5)` → registered as a Senior (a place was free) → **10 appearances, 928 minutes, 1 goal, 4 assists** by day 120 (`c2/staged_osasuna_zinchenko.log`). At Elche the same staging led to three **paid** signings instead (the assistant preferred them); at a Ligue 3 club the known 71-rated free agents were refused for **affordability and willingness** (wage room 114 a week against 3,100–3,500 asked, verdict "unlikely"). Nothing was fabricated: no signing was inserted, the pool was not strengthened, and the assistant saw no unscouted attribute.

## 5. Wage-rise residual (D1)

REALISM18's single-seed counts (8 → 18, 8 → 14) were not attributable. Reproduced on the baseline code (`career10`, Real Madrid, everything scope, seed 1: **18 breaches, the identical counts** as REALISM18's candidate run, so the earlier difference came from the diverging user path, not from code) with a trace of every free-agent signing (`B19_TRACE`: the cash the club had at the moment of the decision).
3,229 free-agent signings in five seasons; 57 happened with negative cash, all of them floor top-ups of **10–330 a week** (6,682 a week in all). Of the 17 "unauthorized" breaches only **2** (the same two kinds of floor top-up) were made in debt. **The other 15 — including the large ones (68,000, 74,000, 52,297 a week) — were made when the club's cash was not negative at the decision**: it had been negative at the previous day's close (the observer's reading) and crossed zero the same morning; every one was also under the wage budget (e.g. bill 97,957 against a budget of 221,954).
So: the observer reads yesterday's cash, the guard (`SigningBooks::can_add_wage`) reads today's; the guard only requires cash ≥ 0 and a bill within the budget, and that lets a chronically indebted club (cash oscillating around zero) sign a large wage on a day its cash is a few euros positive. It is **not** a regression, **not** the loaned-out renewal path (no renewal is among the breaches; loan starts account for 2 of 17), and the economic-health verdict passes in every run (§7). A stricter rule (`cash_carries_wage`, which also needs a season of the weekly loss in hand) exists and is what purchases use; applying it to free agents and renewals would change the accepted economy and needs its own ten-season regression, so it is **recorded as P2, not changed**. The observer counter was not touched.

## 6. Negotiation policies (C1) and loans (C3)

* Stance terms (accept / counter / settle): flexible 90 / 95 / 80, balanced 100 / 100 / 90, firm 112 / 116 / 105, very firm 120 / 124 / 112 — unchanged from REALISM18. New in this mission: listing capacity 3 / 2 / 2 / 1 and no mere-surplus listing for a very firm seller.
* Identical-offer unit tests (PLAYTEST16/REALISM18) still pass. **Matched multi-seed careers for the new listing rule were not run** (time); the claim made is the scenario test's, not a market-volume claim.
* Loans: the staged-crisis route of REALISM18 was not re-run; the loan code was not touched.

## 7. Long careers (D2)

Delegated (Full) careers through `career10` — the production day, a real save to SQLite, a complete discard and a reload at the end of every season, the harness invariants and lifecycle rules, and the `EconomicHealth` observer — on the revision-11 world and on the generated 440-club world, **everything scope**, except `gen_def10` (default scope). Seeds are independent; no asset, cash or contract was injected.

| career | seasons | econ verdict (breaches) | other violations | reloads identical | registration overruns (max) | debt clubs at the end | median wage ratio | system cash at the end | wages / recurring income | total time (rollover s, median) |
|---|---|---|---|---|---|---|---|---|---|---|
| elche_all5 | 5 | PASS seasons=5 total_breaches=15 | 0 | 5/5 | 0 | 10 | 1.01 | 30040.8 M | 0.57 | 1648.0 s (6.5) |
| gen_def10 | 10 | PASS seasons=10 total_breaches=48 | 0 | 10/10 | 0 | 0 | 1.03 | 16459.1 M | 0.68 | 2503.5 s (1.2) |
| l3_all5 | 5 | PASS seasons=5 total_breaches=26 | 0 | 5/5 | 0 | 12 | 1.01 | 29991.9 M | 0.57 | 1680.5 s (6.1) |
| rm_all10 | 10 | PASS seasons=10 total_breaches=27 | 0 | 10/10 | 0 | 2 | 0.96 | 51508.9 M | 0.57 | 2376.6 s (6.2) |
| gen_all10_s1 | 10 | PASS seasons=10 total_breaches=48 | 0 | 10/10 | 0 | 0 | 1.02 | 16852.8 M | 0.68 | 2126.4 s (0.8) |
| gen_all10_s2 | 10 | PASS seasons=10 total_breaches=51 | 0 | 10/10 | 0 | 0 | 1.02 | 17146.9 M | 0.68 | 2151.8 s (0.7) |
| rm_all5_s2 | 5 | PASS seasons=5 total_breaches=8 | 0 | 5/5 | 0 | 13 | 1.01 | 30101.0 M | 0.56 | 693.2 s (4.6) |

* The first four rows ran at `cf5c22ea` (functional code of this mission except the inbox-id fix); the last three at the final commit `55c1f125`. **`gen_all10` (seed 1) was run twice**: at `cf5c22ea` it ended PASS but with two reloads that did **not** reproduce the saved game and three "milestone mail sent once" violations in seasons 9–10 (the same free-agent signing message id repeated, §2); after the fix the same seed reproduces **10 of 10** and has no violation, and seed 2 (an independent world) is clean too. That run is the previously demonstrated systemic-collapse scope (generated world, everything): **no collapse** — 0 clubs in debt at the end of ten seasons, median wage ratio 1.02, wages 68 % of recurring income, aggregate cash rising.
* Real Madrid, ten seasons, everything scope (revision 11): economy PASS, **0 registration overruns** in any season, 10 of 10 reloads identical, 2 clubs in debt out of 310 at the end (3 in season 9), aggregate cash 47–51 bn, persistent-loss clubs 8–10. Elche (a mid-table club, 5 seasons) and the Ligue 3 club (constrained, 5 seasons): PASS, 5 of 5 identical, 0 overruns; 10–13 clubs in debt out of 310 after five seasons.
* "Unauthorized AI wage increases" (the observer's breach counter): 8–27 in five or ten revision-11 seasons and 48–51 in ten generated seasons; classified in §5 — the verdict is PASS in every run.
* Annual measures the harness writes for every season (`C10|…|finance`, `ecosystem`, `market`, `competitions`, `population_*`, `registration`, `economy`, `perf`, `fingerprint`; `d2/*.stdout`, `d2f/*.stdout`): aggregate cash, operating income and expenses, wage ratios, debt prevalence, transfer volume, free-agent population, retirements and youth intake, population reconciliation, registration commitments, promotion and relegation, continental completion and cash-journal reconciliation. The reload fingerprint matched and the cash journal reconciled in every season of every row; every official match was applied once (the lifecycle rules of the harness fail otherwise).
* **Not run:** the ten-season careers do not repeat the baseline for the same seeds (the baseline engine is the shipped one — nothing in the match calibration changed, so the comparison with REALISM18's five-season runs is by outcome, not by seed), a ten-season fully-delegated Elche or Ligue 3 career, and a default-scope revision-11 career.


## 8. Historical presentation (E4/E5) — not done

Not implemented. The finding of REALISM18 stands: the invented pre-career history reaches simulated state (`job_offers` reads `team.history.last()`), so it cannot be deleted. The design that fits the code (recorded for the next mission):
`TeamSeasonRecord`, `ManagerCareerEntry`, `HistoricalSeasonAwardsRecord` and `WorldRivalry` gain `#[serde(default)] synthetic: bool` — the precedent is `CareerEntry.synthetic`, which already marks invented player seasons; they are JSON columns, so no SQLite migration is needed. `generate_past_world_history` marks its output when called from `build_game_from_imported_world`; the club profile, tournaments history, hall of fame and manager profile filter `synthetic` records; a legacy save reads as not synthetic (unclassifiable, shown as before). Presentation-only filtering leaves the sporting and economic fingerprints unchanged by construction (nothing simulated reads the flag). Imported real player histories (DATA17) and every record simulated since the career began are unaffected.
E5 (a retiree keeps his background; registry arrivals adopt it) was not attempted.

## 9. Interaction and visual evidence (Mission F)

**Strongest integration level reached: headless Chrome against the real React application mounted on real Rust projections (the page harness, `npm run fixture:pages` data), plus real Rust backend journeys and ten-season career runs through the production day, save and reload.** No browser journey was driven through the Tauri command layer, and the native window was not operated. Mocked front-end actions are not evidence of real writes; the writes below were exercised on the real backend by the career harness.

* **Layout (Mission F2).** The repository's `page-layout-check` (16 cases: style guide, home, squad, global market at 1440×900 down to 640×800, English / German, normal and extra-large scale) **16 of 16 pass**. A wider ad-hoc matrix over the same helpers (`visual/layout_matrix.mjs`, not committed): every harness page (20: home, inbox, squad, tactics, training, staff, scouting, youth, finances, transfers, global market, schedule, tournaments, news, manager, settings, main menu, live match, match preparation, team selection) × light and dark × English, French, German × 1280×800 and the supported minimum 960×640 = **240 cases: 238 passed, 2 failed — both the youth academy table past the right edge in German at 960×640**. Fixed (the table scrolls inside its card, `f3c7195f`); the 12 youth cases then all pass. The window minimum was not changed. State coverage (populated, loading, empty, failed) is the harness's own: `harnessState.test.ts` and `fixtureAnswers.test.ts` ran in the 3,708 frontend tests.
* **Real replay.** The replay the viewer tests read was regenerated from the pinned engine (`export_a_real_replay_for_the_viewer_validation`, 77 MB, B19) and the real-replay frontend suite ran against it: 454 passed in `src/components/match`.
* **Backend journey, as far as the harness drives it (Mission F1).** Career creation on the revision-11 world with Real Madrid (`fm24`, the revision-11 world), Total delegation (`--delegated`), registration capacity and replacement-first protection, academy promotion and recruitment (assistant), transfer and loan negotiations, daily progression with real match simulation, a save to SQLite, a complete discard and reload at every season end (10 of 10 identical), and the next matchday. **Not driven:** the click-through, the 2D live match with a pause, a substitution and a tactical change typed by a person, and the post-match page on a real display. The staged free-agent signing (§4) is the only path with a documented intervention.
* **Usability (F3).** Existing screens already say why a transfer was refused (`recruitNothingFound` carries weighed / overpriced / unaffordable / unwilling / not-possible counts, shown in the assistant's log), how many registration places remain, whether a statistic is measured ("Not recorded" for an unmeasured possession) and which negotiation policy is active. No label was changed. Two items remain unclear to a manager and are listed P3: whether a loan holds a registration place, and whether a historical record is verified (§8).


## 10. Automated gates

Rust gates were run at `cf5c22ea` (before the last three fixes) and the affected targets re-run at the final functional commit (see the last table).

| gate | result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` (default and `--features mcp`) | clean, both |
| Rust default workspace (`cargo test --workspace --no-fail-fast`) | 6,150 passed, **3 failed** — the two interactive-match tests that pinned F5.3 and a frames test whose seed no longer made the computer managers act; all three were corrected (finding of the architecture review, see §11) and pass; 170 ignored |
| Rust MCP workspace (`--features mcp`) | **6,243 passed, 0 failed**, 170 ignored |
| source-backed FM24 suites (`-p fm24-adapter -- --ignored`, world revision 11, `APFM_WORLD_DB` the scratch copy) | 16 passed, 0 ignored in that run (the `--ignored` flag is what makes them execute). They read `APFM_WORLD_DB`, the scratch copy of the DATA17 source `world.db` the revision-11 world was built from, e.g. `every_blocking_integrity_check_passes_for_all_clubs`, `the_registry_and_the_world_value_every_player_alike`, `external_players_keep_their_value_and_pay_across_seasons` |
| continental lifecycle, generated-world, delegation, registration, financial invariants, migration | inside the two workspace runs (the `squad_floor_seasons`, `measure_club_strategies`, season and cup reload tests ran to completion) |
| M12 engine repository, full suite (release) | **648 passed, 0 failed** |
| frontend `npm test` | 417 files, **3,708 passed**, 10 skipped (2 files skipped) |
| real-replay frontend (`APFM_REAL_REPLAY` = replay regenerated from B19) | 454 passed |
| `npm run build` (tsc + vite), `lint`, `format:check`, `knip` | all clean |
| i18n (`vitest run src/i18n`) | 10 files, 37 passed (no string was added; `localeCoverage` and `frontendKeyCoverage` unaffected) |

Ignored and skipped, listed separately: 170 Rust tests are `#[ignore]` studies and file-writing tests (replay export, long measurements); 10 frontend tests and 2 files are skipped by their own `describe.skip`/environment guards. No flaky test was observed; the `GlobalMarketTab` focus test that flaked once in DATA17 passed. No assertion, threshold or fixture was weakened: one test that asserted "a snapshot's marks win" was replaced because the brief and the new tests require the opposite, and three tests that pinned the old football follow the new one (named in §2 and §11).

**At the final functional commit `55c1f125`** (re-run after the last three fixes; `gates/final_summary.txt`): `cargo fmt --check` clean; clippy `-D warnings` default and `--features mcp` clean; `cargo test -p ofm_core` (lib, integration and doc targets, `--no-fail-fast`) pass; `-p engine -p domain -p db` pass; the root crate's `--lib` tests pass in both the default and the `mcp` configuration. The full-workspace runs above (6,150 + 3 → fixed, 6,243) were made at `cf5c22ea`; the intervening diff is tests, the shared `is_neutral_venue` helper, the youth wrapper and the inbox id, each covered by the targets re-run here and by a negative control. The frontend gates were re-run on the youth change (`tsc`, `format:check`, `lint`, `youthAcademy` tests) after the full run.



## 11. Reviewers

Run on the final diff (`git diff a06770fe..HEAD`) by the five reviewer agents. The accessibility and i18n reviewers were **not run**: the diff adds no component, no class, no string and no locale key (the only UI change is one wrapper `div` with `overflow-x-auto`, whose accessibility is that of the scroll container the squad table already uses), so there was nothing for them to read.

| reviewer | finding | closure |
|---|---|---|
| architecture | **P1** two interactive-match tests (and, found by the gates, a third) still asserted the F5.3 football and would fail | closed: tests follow B19; the frames test selects a seed on which the managers act |
| architecture | observations: a starter sent off in minute 0 gets no presence (unrated either way); switching to very firm leaves earlier surplus listings (they are delisted only when needed or protected) | accepted, noted |
| test quality | P2 the neutral-venue wiring was not tested | closed: the shared `is_neutral_venue` helper is tested once and used by the three callers |
| test quality | P2 the `possession_available` clause was not discriminated | closed: the 50/50 test now starts from an unavailable snapshot |
| test quality | P3 retired-player test could not bite; reserve-keeper tie-break untested; `PLAYED_OUT_PHASES` partial; 12c overstated; VeryFirm capacity 1 not observed | closed: national-squad filler test, two-keepers tie-break test, `ExtraTimeEnd` / no-stored-result cases, 12c described as a table test. **Open (P3):** VeryFirm `capacity = 1` is still not observed in an end-to-end scenario (it needs a non-surplus candidate) |
| deduplication | no blocking duplicate; three notes (three neutral-venue call sites, the two football-venue scales, one phase set) | closed: one `is_neutral_venue`; the scales documented; the phase split commented |
| negative controls observed | reserve keeper (red before), stance counts (`[2,2,2,2]` when the effect is removed), unique inbox id (`left != right` failed with the old format), scouting (red before) | recorded in §2 |

Fix-removal in a disposable copy was done for the stance and the inbox id; the others were red before the fix. Every confirmed blocking defect is closed; none is an unresolved blocker.


## 12. Build and artefacts

Built from the final functional commit `55c1f125` (the working tree held only the two reports as untracked files), engine dependency `apfm-match-lab` **`06d59fb17a69223f52f71f04fa9e4324321fc4a3`** resolved from the pinned git revision (`Cargo.lock`; no `.cargo/config.toml` path override exists in the tree):

```bash
CARGO_TARGET_DIR=~/apfm-scratch/release20/build-target \
RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo" \
npm run tauri build -- --bundles app
codesign --force --deep -s - "<stage>/AP Football Manager.app" && codesign --verify --deep --strict "<stage>/AP Football Manager.app"
hdiutil create -volname "AP Football Manager" -srcfolder <stage: the .app and an /Applications link> -format UDZO "AP Football Manager_0.3.0_aarch64_release20.dmg"
hdiutil verify "AP Football Manager_0.3.0_aarch64_release20.dmg"
```

| | |
|---|---|
| App | `~/apfm-scratch/release20/release/stage/AP Football Manager.app` (33 MB), arm64 only; executable SHA-256 `e4ece4ca6e67e58012a1b100008dd1c60090bef49368e6a72083cec2b1550787`; per-file list `release/app_files.sha256` |
| DMG | `~/apfm-scratch/release20/release/AP Football Manager_0.3.0_aarch64_release20.dmg`, 17,802,604 bytes, UDZO, `hdiutil verify`: **checksum VALID**, SHA-256 `99bedb6bf0ad25a688d6762b2c821e649c8fc38e50ab947fc031f72bcc167a0f` |
| Signature | ad hoc: `codesign --verify --deep --strict` valid; `Identifier=com.apfootballmanager.app`, `Signature=adhoc`, `TeamIdentifier=not set`. **Not notarised, not Gatekeeper-approved, not published.** |
| Contents | `Info.plist`, the executable, `_CodeSignature/CodeResources`, `icon.icns`, `data/default_names.json`, `data/default_nations.json`: six files. No `.fm`, `.db`, `.sqlite`, world JSON, save, history file or credential; 0 strings containing the build machine's home path or the owner's name (600 paths remapped to `/build`, `/cargo`); no club id or imported player name (a club id and two player names were searched for) |
| Isolated launch | `scripts/gui-validation/run-isolated.sh --binary <bundle executable> --smoke 25 --world-db <scratch copy of world.db>`: exit 0; the game wrote only inside its sandbox, no protected folder changed, `world.db` byte-identical |
| Rollback reference | the REALISM18 DMG (`~/apfm-scratch/realism18/release/AP Football Manager_0.3.0_aarch64_realism18.dmg`, SHA-256 `0f8bc1c9…`) is untouched |

**World installation (Mission G4)** — no schema or data-model change in this mission, so the world stays **revision 11** (SHA-256 `fb3204e7…`, 7,347 recorded careers). The installer was rebuilt from the final tree and run against scratch application-data directories (`release20/g_install.sh`, `g_install.log`): a fresh install with and without the history file; an outdated revision-4 world upgraded to revision 11; an invalid history file refused (`be.error.fm24.historyInvalid`) with the previous world and marker untouched; a history file built for another `world.db` refused (re-run with a writable tamper step: the first attempt's tamper command failed on a read-only copy, so that line of the log is not evidence); a corrupt `world.db` refused (`be.error.fm24.importFailed`) with the previous world kept; and a second install byte-identical to the first. The owner's `world.db` and installed world have the same checksums before and after (`36b6908c…`, `7cec6bb4…`).
**The owner's existing career cannot retroactively receive the continental competitions and corrected ratings: start a new career. No save was deleted.**

**Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.** A successful sandboxed launch is not acceptance.


## 13. Source-data protection

No raw `.fm`, `world.db`, `player_history.db`, world JSON, save or credential was committed or bundled (§12 lists the bundle audit). The world JSON and databases were only read from scratch copies; the owner's installed world and saves were never touched. The reference match results (football-data.co.uk) are kept in scratch, not committed; only derived aggregates appear in the reports.

## 14. Owner procedure

Nothing below deletes an old career. Quit the app before each file step.

1. **Back up** (a new directory every time, so an earlier backup is never overwritten):
   `cp -R "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-backup-$(date +%Y%m%d-%H%M%S)"`
2. **Install the new app:** open `~/apfm-scratch/release20/release/AP Football Manager_0.3.0_aarch64_release20.dmg`, drag *AP Football Manager* to Applications, replacing the old copy (keep the REALISM18 DMG for rollback). First launch: right-click → Open (ad-hoc signature, not notarised).
3. **Optional — recorded player careers** (only if you want them; skipping changes nothing else): from a checkout of this repository,
   `~/apfootballmanager/importer/.venv/bin/python -I -B scripts/fm-history/extract_career_history.py --save "$HOME/apfootballmanager/data/raw/2026-27 SEASON FREE SAVE GAME.fm" --world-db "$HOME/apfootballmanager/data/world.db" --out "$HOME/apfootballmanager/data/player_history.db" --fmsave "$HOME/apfootballmanager/importer/vendor/fmsave/src"`
4. **Update the world:** New game → world step → **Update the world** (choose `world.db` if asked).
5. **Check the revision:** the card says the world is current (**revision 11**) and, with step 3, *Players with a recorded career: 7347*. If it says *older version*, do step 4 again.
6. **New career:** Real Madrid. (Your old career has no continental competitions and old ratings; do not continue it for this test.)
7. **Delegation:** Staff → assistant → **Total**.
8. **Policies:** selling *Balanced*, buying *Balanced*, preferred squad size **25**, **replacements first** enabled (the default).
9. **First summer window:** continue day by day to 1 September; read the assistant's log (Transfers / delegation). A free agent is now only signed if a scout has reported on him in time; expect paid transfers and loans instead.
10. **Registration and academy:** Squad → registration: at most 30 registered; promote an academy player only when a place is free.
11. **First Champions League match:** 8 September (the opponent depends on the draw).
12. **Play it in 2D** (Watch simulation): you should now see a home edge for the home side; a final at a neutral venue has none.
13. **Post-match:** Player ratings tab shows marks (no dashes) and a man of the match; the match report shows possession (*Not recorded* for a match nothing measured).
14. **Save, quit, reopen, load:** the same match's ratings and possession are still there.
15. **Continue** the career to the next matchday.

**Rollback:** quit; `mv "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-release20-appdata"`; copy the backup of step 1 back to that path; reinstall the REALISM18 DMG. Saves written by this build carry only optional fields older builds ignore (one mail-id format changed: a free-agent signing message is now `free_agent_signed_<player>_<date>`).

**Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.**


## 15. Outstanding issues

**P0:** none known.

**P1**
* Native macOS GUI acceptance: **NOT VERIFIED — owner playtest required.**
* The owner's existing revision-4 career still cannot gain Europe or current ratings; a new career is needed.

**P2**
* Five-zone balance: draws 17–21 % against 23–26 %, 4+ margins 9–13 % against 5.5–8.3 %, LaLiga's champion above 100 points in about half of the seasons (calibration report; candidates recorded, none adopted).
* Historical presentation (§8) not done: generated club and manager pasts of real clubs are still shown.
* AI clubs in chronic debt can sign a large free agent on a day their cash is non-negative (§5); a stricter free-agent guard needs its own regression.
* No matched multi-seed market campaign for the new listing rule; no new end-to-end C4 scenario; no browser click-through.
* Free agents are taken by AI clubs within twelve days; the route fires only for a free agent who stays or a late-season release.

**P3**
* `is_neutral_venue` is the one place that asks the question for three callers; the classic `home_advantage` (a multiplier, 1.0 neutral) and M12's (0..1, 0.0 neutral) share a name but not a scale (documented at both sites).
* The five-zone engine's quality response is the same one REALISM18 recorded; the keeper enters only through the shooter-minus-keeper term.
