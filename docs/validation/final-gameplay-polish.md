# Final gameplay polish (GAMEPLAY28): validation

*Written 17 December 2026.* Branch `apfm/main`. Start `56c82dd06bfd0f7852ba1eb2aafc02b1e811761d`
(DYNAMICS27, also `origin/apfm/main` at the start). Last functional commit `87a1275bbd882deee9fb8424a5b40f389b86783a`. Save schema v080
(one additive migration, v080), world revision 11. Private match engine pin unchanged:
`apfm-match-lab` `ca04f05d4536f1b02484cab5e047a4ae5f5d0ccd` (reachable by an authenticated
`git ls-remote` at the start; `Cargo.lock` untouched, no engine change was needed).

Evidence levels: **unit/scenario** (Rust or vitest), **backend career** (the real daily turn and
rollover on the player's own imported FM24 world, `APFM_WORLD_JSON`, or on the gate world),
**browser** (not run in this mission), **native** (not run). **Nothing here is browser or native
evidence.** The player's own world and saves were only read, or copied; nothing of theirs was changed.

## Verdicts

| Workstream | Verdict | In one line |
|---|---|---|
| 1. Career continuity | **GO** for the reproduced defect and every job path; **CONDITIONAL** for leagueless managers in worlds with staggered ladders | Ajax's third season now ends; a club with no domestic league is no job; a stranded or unemployed manager keeps playing |
| 2. Delegated recruitment | **CONDITIONAL GO** | An ambitious assistant now plans a real exchange on a full list and completes it through the real pipeline; no aggregate end-of-season gain was shown on three seeds |
| 3. Match statistics | **CONDITIONAL GO** | Provenance recorded per team line, pass definitions never pooled, 20 fixtures per engine traced; player-level pooling, exports and the Data Hub's mixed-mode percentile review are not done |
| 4. Dressing room | **PARTIAL** | Trust belongs to the manager it was built with; a loan made permanent is no new arrival. Leadership/partnership usefulness, the influential-concern action and leader-departure visibility were **not built** |
| 5. Matchday reliability and psychology | **CONDITIONAL** | One real save/talk tear found and fixed; both private-engine failures explained (build profile); the confirmation studies, browser journeys and native checks were **not run** |
| Local package | **GO for the owner's local playtest** | Built from the gated commit, verified, isolated launch; the native window was not operated |
| Native acceptance | **NOT VERIFIED** | No native window was driven |
| Public release | **NOT AUTHORISED** | Unchanged: licensing and data rights are untouched; RELEASE28 was not started |

The V1 playtest candidate is a **local build for the owner's own machine**. It is not a
publicly distributable release.

## What was and was not done

Done: five defects reproduced or characterised first, fixed, and held by tests that were seen failing
without the fix; matched-career studies on both builds; five reviewers run on the diff and their findings fixed.

**Not done, and not claimed:** the browser journeys at 960×640 and 1440×900 (EN/FR/DE, light/dark);
the paired ten-season psychology confirmation and the 2,400 fixture-side M12 direct-effect study
(WS5) — no protocol was frozen and no data were read, so no verdict on them is given; the
Dressing-Room usefulness items of WS4 beyond trust and arrivals; a re-review of the late fixes by the
reviewers; the viewer-replay roster-convention check; native checks.

## 1. Career continuity (P1)

**Reproduced first.** On the player's own FM24 world, a career at AFC Ajax (`fm-c-585`; the world has no
Dutch league: the club is in the continental cup only) completed seasons 1 and 2 (371 and 364 days) and
then **did not end season 3 in 801 days** (2028-06-05 to 2030-08-14). The only unfinished table was
`world-cup-qualifying-2030` (712 fixtures, all completed, none counting for league standings, so it
"never started"). Cause: with no division of their own, the rollover waited for *every* `LeagueTable`
to have started and ended, and a two-season international table never does. Second cause, found on the
way: `user_division` fell back to the legacy single-league mirror, which for a club with no table is
whatever sorts first, so a summary could show another competition's table and awards as the manager's.

**Expected behaviour (stated before the change).** A club is playable when a domestic league table of
the world lists it; the rest of the world may use it for scouting, transfers and competitions but it is no
manager job. A manager with no division of their own ends the season when the domestic ladders have;
nothing of another league is attributed to them.

**Changed** (`src-tauri/crates/ofm_core/src/`): `club_playability.rs` (new: the one predicate, built on
`end_of_season::is_ladder_tier` and a pre-filtered `club_league_table_where`);
`end_of_season/mod.rs` (`is_season_complete` fallback restricted to the ladder tiers; strict
`user_division`; `reference_ladder_division`; `rollover_opening`), `end_of_season/steps.rs`,
`summary.rs` (`without_user_division`); `job_offers.rs` (guards in `find_eligible_clubs`, `apply_for_job`,
`hire_manager`, `switch_manager_team`; a stranded manager may leave for any playable club; `NotPlayable`);
`career/mod.rs` (the check precedes every change); `src-tauri/src/commands/jobs.rs`
(`get_club_playability`), `mcp_server/tools_impl/season.rs` + `mcp-results` (`NotPlayable` outcome);
frontend `TeamSelection.tsx`/`useTeamSelection.ts`, `JobOpportunitiesCard.tsx`, `EndOfSeasonScreen.tsx`,
`jobService.ts`; 12 locales (`be.error.clubNotPlayable`, `jobs.notPlayable`, `jobs.currentClubNotPlayable`,
`teamSelect.clubNotPlayable`, `endOfSeason.noOwnTable`).

**Evidence** (`ofm_core/tests/career_continuity_tests.rs`, 12 scenarios; `season-harness/tests/career_continuity.rs`
on the real world):

| Path | Result |
|---|---|
| Stranded at Ajax, five seasons through the production day and rollover | seasons end in 371, 364, 375, 358, 365 days (2026-06-01 → 2027-06-07 → 2028-06-05 → 2029-06-15 → 2030-06-08 → 2031-06-08); every summary `without_user_division`, no position/champion/award; ladders on one season at every rollover; no club paid twice for a season; manager never relocated; the World Cup qualifying table (564 fixtures to play at rollover 3) crossed a rollover and its playoff was pending at rollover 4 |
| Unemployed across two rollovers, then hired | 371 and 364 days; reputation and career history unchanged; then hired at a playable club through `apply_for_job` |
| Legitimate change of club from the stranded state, two seasons, save and reload | hired through `apply_for_job` (the stay at Ajax is closed in the record, not erased), division in scope, summaries carry the manager's own table (position 1–24); the reloaded game equals the saved one as sets of fingerprint lines (the inbox order and the non-persisted squad-floor diagnostics are excluded, as `fm24_reload` does) — the test was fixed after its first run and **passes on the final tree** (Gates) |
| New career at Ajax | refused with `be.error.clubNotPlayable`, before the club's manager is touched (found late by review: the first version refused after firing the AI manager) |
| Unsupported job refusal | `apply_for_job` → `NotPlayable`, no write; `hire_manager`/`switch_manager_team` fail with the key and the manager keeps their club and record |
| Not unconditional | a ladder still playing holds the season (`a_ladder_still_playing_holds_a_leagueless_season_back`) |

*Mutation checks (negative controls):* restoring the old "every league table" fallback made
`an_international_table_that_never_starts…` and `an_unemployed_managers_season_ends…` fail; the other ten
passed, as they should.

**Limits.** The fallback needs *every* domestic ladder of the world to have ended; in a world whose ladders
run on staggered calendars (a southern-hemisphere ladder beside August–May ones) a leagueless or
unemployed manager's season ends only when the last one has — the same wait as before the change, not
worse, and the employed-manager path (which restricts "concurrent" to leagues starting within 60 days) is
unchanged. It was not exercised for a leagueless manager in such a world. Brazil/split-season and
concurrent-league behaviour for *employed* managers is held by the existing suites, unchanged. A legacy
save held at a non-playable club continues (it is honest: the screen says no table is theirs) and the
job card tells the manager the club cannot be played and keeps the way out in view; the game never moves
them. An unemployed manager still advances one day at a time (the multi-day commands require a club).

## 2. Delegated recruitment (P1)

**Reproduced.** With a full 30-senior list, `upgrade_scan` returned nothing at the headroom cap and
`look_for_players` went no further than "no place" (the only room-making was giving up a fringe loan
place), whatever the squad held. The earlier Bayern finding (approval mode, zero ceiling, very firm
selling, closed window) is an intended constraint, not this defect.

**Expected behaviour.** Finding a worthwhile upgrade is separate from being allowed to buy him. For an
ambitious buyer only, one saved plan links the target and the own senior of the same group the side misses
least (`SaleCase::surplus`, not protected, not in the manager's named eleven, not holding up the squad
floor), judged on the squad that would *remain*. The player is listed through the selling duty's own
authority (or the manager is asked once); a club's offer is judged by the selling stance as ever; only when
the place is free is the target approached through the ordinary pipeline. No swap, no assumed proceeds, no
unapproved release.

**Changed:** `staff_system/delegation_replacement.rs` (new), `delegation_search.rs` (`exchange` wants,
`target_for`), `delegation_recruitment.rs`, `delegation_listing.rs`, `delegation_offers.rs`
(`sale_leave`: the plan's outgoing player may go), `delegation_internal.rs`, `delegation_status.rs`,
`squad_intelligence/mod.rs` (`exchange`), `domain/src/delegation.rs` (`ReplacementPlan`, in the existing
JSON column: no migration), frontend `RecruitmentStatusCard.tsx`, `squadManagementService.ts`; 12 locales.

**Evidence.** 15 scenarios in `delegation_replacement_tests.rs` (full roster with a better target and a spare;
sale on the ordinary road then purchase; Approval asks once and links the proposal; approve; decline; no
better target; nobody expendable; window closed (before and mid-plan); no budget; no buyer under a strict seller;
injury, stance and protection mid-plan; reload mid-plan; Balanced/Economical make no plan; a named
starter never goes; the listing review does not undo the plan's listing; a sale where the group is at its
planned size). Red-first: with the old `upgrade_scan` rule restored, 9 of the first 14 fail and the 5
"does nothing" negatives pass; the late fixes were each seen failing without the fix (listing review,
`sale_leave`). The earlier delegation scenarios (210) stay green.

*Matched careers, 420 days, real daily turn, imported world, Total authority, ambitious buying, balanced selling, baseline
`56c82dd0` vs this build, seeds 1–3* (compact logs: `~/apfm-scratch/gameplay28/runs*`, private):

| Club | Plans | Result on the three seeds |
|---|---|---|
| Bayern (`fm-c-528`) | 0 | byte-identical to the baseline (logs, moves, cash, squad) |
| Man City (`fm-c-389`) | 0 | byte-identical |
| Luton (`fm-c-388`) | 0 | identical outcomes; the logs differ by the baseline's one "no place" line |
| Burnley (`fm-c-339`) | 1, 1, 1 | s1: planned 2026-07-10, spare sold 07-13, the better midfielder scheduled 07-16; s2: planned 07-13, room made 07-19, scheduled 07-22; s3: planned 08-09, **cancelled 08-12 because the target was injured**, the listing taken back |

*Balanced and Economical, Bayern and Burnley, seeds 1–2, both builds (8 pairs):* **byte-identical**, as
required. Net XI mean rating at day 420, baseline → this build, Burnley: 79.18 → 79.09, 79.18 → 79.09,
79.09 → 78.82; Bayern and Man City equal. **No aggregate improvement is claimed**: the mechanism completes
and cancels safely, but on three seeds the end-of-season eleven of the one club it touched is not
better, and the club sold fewer players in two of three seeds (24 → 10 and 28 → 11 permanent departures;
11 → 11 in the third). I did not find why; matched worlds also diverge chaotically after the first plan.
Both are recorded as open (P2).

**Found by the matched careers and fixed** (neither was visible in the unit scenarios): the plan's listing
was taken off by the weekly listing review and re-made every six days (11 `listedForExchange` lines
for one plan), and the offers duty answered "keep until replaced" for the very player the plan had chosen,
so no sale completed. Both now have a test that fails without the fix.

*The owner's Bayern copy* (a fresh copy of the save; the original untouched), one season of 219 days through the real
day with the DYNAMICS27 career test, with the save's actual settings and with the authorised full-delegation
setting: `violations=0` in both, save → load equal every season, dressing-room state 5.6 and 7.2 KB, save 61 MB.
No exchange plan arose in either (the club is at 22–28 registered, not full), so this is a regression check of
the career path, not evidence about the exchange.

**Limits.** No
"urgent squad weakness", "pending commitments" or "rejected approval at the buyer" scenario has its
own test beyond those above; the plan relies on listing, so under `VeryFirm` selling it lapses after 45 days
by design (and says so in the history).

## 3. Match statistics (P1)

**Contract per engine** (measured on the gate world, 20 fixtures per engine, stable seeds, through the real
recording path, a real save file and back — `season-harness/examples/stats_contract_trace.rs`):

| Metric | Classic engine (instant, live) | Managed spatial engine (M12) |
|---|---|---|
| Pass attempt | the log of the moves in a chain of play, about 26 a side (`passes_completed + passes_intercepted`) | every pass, 300+ a side (players' own counts sum to the team's) |
| Pass completion | ~92 % of its log | ~61 % (its own counters; not tuned) |
| Tackle | counted; team = Σ players | **no tackle event exists**: unavailable |
| Interception, foul, shot, possession | counted | counted |
| Dismissal | recorded dismissals = timeline sending-offs on 40/40 sides | 40/40 |
| Team = Σ player counters (passes, tackles) | 40/40 | 40/40 |
| Survives save and reload unchanged | 40/40 | 40/40 |

So the classic/managed difference is an **abstraction-level difference, not a counting bug**: no
producer or projection defect was found on these fixtures. The defect was in what the figures *meant*:
a team line's zero could not say "not counted" from "none", and the two pass quantities were averaged and
ranked together.

**Changed:** `domain/src/stats.rs` (`MatchCoverage`, `PassFamily`, `TeamMatchStatsRecord.coverage`);
`db/src/sql/v080_match_coverage.sql` + `stats_repo.rs` + `migrations.rs`; `turn/post_match.rs`
(`apply_match_report_measured`), `spatial_runner.rs`, `src/application/live_match.rs` (the callers name
the engine); `analysis/{mod,summary,players,match_review}.rs`; frontend `TeamAnalysisSections.tsx`,
`MatchReviewView.tsx`, services; 12 locales. Old lines read as "not recorded" and keep the old inference;
nothing is reconstructed.

**Evidence:** `analysis/coverage_tests.rs` (6), the repository round trip and the v079 → v080 upgrade test
(real v079 rows, twice), `each_engine_stamps_the_lines_of_the_match_it_played` (real finish paths),
two frontend tests. *Telemetry-only neutrality:* the Bayern and Man City matched careers above pass through
the recording path and are byte-identical to the baseline.

**Not done / limits:** the player-level pass accuracy in the Data Hub still pools both definitions (it
did before: P2); the goalkeeper "all-zero cohort" and the mixed-mode percentile were not reviewed (passing is
never ranked, as before); no exports were re-checked for coverage text beyond the team export dropping a
pooled accuracy; the viewer replay and extra-time fixtures were not traced; an old save's per-player
passes keep their old inference.

## 4. Dressing room (P2) — partial

Done: **trust belongs to the manager it was built with** (`PlayerMoraleCore.trust_with`, in the existing JSON
column; `dynamics::manager_left` claims it, `manager_arrived` runs in `hire_manager`). A manager who takes
charge starts neutral with everyone else's trust, grievance, cooldown and personal promise; a returning
manager recovers his own; unknown ownership (an old save) reads as neutral for a newcomer and is claimed by
the manager who leaves; the club's own commitments (stepping-stone promise, contract, renewal talks) are not
touched. The single-slot rule is stated: once another manager has replaced a player's trust, the first
manager's is gone. A **loan made permanent is not a new arrival** (`arrival_at`), so no second welcome
or unsettled period. Tests: `dynamics/trust_tests.rs` (8, including the real `hire_manager` and the switch
path, which the architecture reviewer showed was missing from the first version), the `player_repo` round trip,
four `familiarity` tests (two fail without the fix).

**Not built:** the recorded leadership and partnerships made useful in management (why a player is
influential, the evidence of a partnership), a contextual action on a serious influential concern, leader
departure and turnover visibility, and the familiarity semantics for loan return, transfer away and return and
academy promotion beyond the loan conversion. Nothing here changed the calibrated sporting coefficients.

## 5. Matchday reliability and psychology (P2)

**Audit.** Finalisation is exact-once by fixture identity and status under the game lock (a stale or repeated
finish is refused: existing tests). **Defect found and fixed:** `persist_game_under_operation` read the career and
then, separately, the match in progress; a half-time talk could land between the two reads, leaving a saved
match holding the order the saved career had no record of (the reloaded manager could then give the same talk
again). The two are now read in one critical section, in the talk's own lock order (game, then match).
Reproduced deterministically by a test seam that arrives at the gap (`a_save_never_holds_the_half_time_order…`):
it fails on the old read order and passes on the fix (an earlier barrier-based stress test could not tell the
two apart and was dropped).

**The two private-engine tests, run individually:**

| Test | Release, parent `06d59fb1` | Release, pin `ca04f05d` | Debug, parent | Debug, pin |
|---|---|---|---|---|
| `an_f43_match_is_pinned_by_its_digest` | pass | pass | **fail** (`ca5cbbb31a06b69b` ≠ `91d61058e30fea73`) | **fail** (same value) |
| `playing_with_fewer_men_changes_the_football_over_100_pairs` | pass | pass | **fail** (1 red: own shots +0.16 [−0.81, +1.13]) | not run |

So neither is a DYNAMICS27 regression and neither is a football defect at the pin: **the engine's output differs
between the debug and release build profiles** (same seed, different match), and the digest was pinned in
release (commit `f1c9f4d`, which names the digest "any change to F4.3 football moves it on purpose"). Nothing was
re-pinned. No `debug_assertions`-dependent code or profile setting was found in the engine; the cause (floating-point
evaluation differing between optimisation levels) is **unproved**. Gameplay impact: the shipped app is a release
build, so the pinned behaviour holds; a development (`tauri dev`) run plays different matches from the same seed,
so a replay or save is not portable between a debug and a release build. Recorded as a P2 to investigate in the
private repository.

**Corrected** the DYNAMICS27 report: the long-horizon table holds **seven** PASS and three INCONCLUSIVE cells, not eight.

**Not run:** the fresh ten-season paired confirmation of the three inconclusive cells, the M12 direct-effect
sample, the browser journeys, the viewer-replay roster-convention check, talk-racing-resume and duplicate-delivery
tests beyond the existing ones. The DYNAMICS27 psychology model (morale weight 0.15, calm band 45–80, no settled
bonus, existing talk limits and engine span) is **unchanged**. The verdict on the three inconclusive cells stays
what DYNAMICS27 recorded: conditional.

## Reviewers

The five reviewers ran on the diff; their findings were fixed except those listed under Open issues.
Fixed: the job-switch path never claimed trust (architecture); a new career at an unplayable club was
refused only after the club's manager was fired (architecture, duplication); the end-of-season screen
showed another league's table as the manager's (architecture); the confirm button was removed from the tab
order so its reason was never read (accessibility: now `aria-disabled`); duplicate definitions of "domestic
league table", the name lookup and the pass-family label; weak or conditional tests (starter never moves,
the cash assertion, the trust-test names, the seam test's polling); five translation register points.
**The late fixes were not re-reviewed.**

## Gates

All on the last functional commit unless said; the gated tree was clean when the package was built.

| Gate | Result |
|---|---|
| `cargo fmt --check`; clippy `--locked --workspace --all-targets -D warnings`, default and `--features mcp` | clean (the first MCP run **failed**: the MCP job tool did not cover the new `NotPlayable` outcome; fixed) |
| `cargo test --locked --workspace --no-fail-fast` | 187 suites: **6,630 passed, 0 failed**, 178 ignored (DYNAMICS27: 6,577 / 6,643 mcp) |
| the same with `--features mcp` | 187 suites: **6,696 passed, 0 failed**, 178 ignored |
| FM24 source-backed (`cargo test --release -p fm24-adapter -p season-harness`, copy of the source database, the revision-11 world) | 92 suites: **440 passed, 0 failed**, 104 ignored, no `SKIPPED` line (437 before + the three new career-continuity studies) |
| `cargo test --release -p fm24-adapter -- --ignored` | **16 passed, 0 failed** |
| frontend `npm test` | 450 files passed, 2 skipped; **3,931 tests passed**, 10 skipped (the two real-replay files, **not run in this mission**) |
| `npm run build` (tsc + vite), `lint` (the same 6 pre-existing infos), `format:check`, `knip`, `check:docs`, `src/i18n` (12 locales) | pass |
| private engine tests, individually | see section 5: they pass in release and fail in debug at the parent too; the pin was not changed, so the exact final pin is the DYNAMICS27 pin |
| real-replay suites (`replayConsistency`, `replayDerived`), the ignored studies (`fm24_reload`, `foreign_calendar`), a clean authenticated checkout build | **not run** |

**Ignored tests:** 178 in the default workspace and in the MCP run (studies, probes and the `mcp-e2e` display tests; the
178 of DYNAMICS27 were 176, the two more are the new real-world studies, which the FM24 gate runs). The `mcp-e2e`
display tests were not run, as in the earlier missions.

**Mutation / negative controls recorded:** old fallback predicate (2 fail); old upgrade scan (9 of 14 fail);
split save read (seam test fails); no loan-to-buy continuity (2 fail); `sale_leave` exception removed (1 fails);
listing-review fix removed (1 fails). Not recorded for the provenance code (the stamping test was not run against a
swapped tag) or the trust switch fix.

## Package

`~/apfm-scratch/gameplay28/release/AP-Football-Manager_0.3.0_arm64.dmg` — built from commit
`87a1275bbd882deee9fb8424a5b40f389b86783a` with an empty `git status` for the source trees.

| | |
|---|---|
| SHA-256 | `4bf6fc7fd13835ce6ab061f76450ee623de45eccb0cd20c02c5d2bc0939988cd` |
| Size | installer 18,774,838 bytes (DYNAMICS27: 18.7 MB); app 35 MB |
| Checks | `hdiutil verify` valid; ad-hoc signature verifies (not notarised); Mach-O arm64 only; the bundle holds the two data files and the icon, no database, save or engine source; no home-directory path in the binary; `Cargo.lock` unchanged (engine pin `ca04f05d…`); isolated launch with a temporary home: starts, answers its first commands, creates its own data folder |
| Save and world | save v080 (one additive migration); world revision 11, unchanged; a copy of the owner's Bayern save (a v079 file) was upgraded to v080 by the migrations, played a season and round-tripped, through the library test above, **not through the packaged binary**; the other owner save was not opened |
| Rollback | the DYNAMICS27 installer is untouched (SHA-256 `8f6afc25…c14e30`). **Back up the whole app-data folder before the first launch**: a save opened by this build is upgraded to v080 and an older build cannot read it back. |
| Not done | native window, notarisation, any public upload |


## Open issues

| # | Severity | Issue | Affects the owner's playtest? |
|---|---|---|---|
| 1 | P2 | After the first plan an ambitious mid-table club sold far fewer players in two of three seeds and ended 0.1–0.3 XI points lower; cause not found | Possibly (Ambitious buying with a full list) |
| 2 | P2 | Player-level pass figures still pool the two pass definitions | Only in the Data Hub, mixed-mode careers |
| 3 | P2 | A leagueless/unemployed manager's season waits for every domestic ladder (staggered calendars) | Only a stranded legacy save |
| 4 | P2 | Engine output differs between debug and release profiles (private repo) | No (release build) |
| 5 | P2 | `process_end_of_season` summary `league_name` is empty for a manager without a division; `get_season_awards` is world-wide for them | Only a stranded legacy save |
| 6 | P2 | An unemployed manager advances a day at a time and gets the fired modal at every rollover (old logic) | Unemployment only |
| 7 | P2 | Dressing-room usefulness items and the WS5 studies not done | Yes: the room and the psychology are as in DYNAMICS27 |
| — | P0/P1 | none known | |

## Owner checklist (all by hand; none was done here)

1. Back up the whole app-data folder, then install the new DMG beside the DYNAMICS27 one (kept untouched).
2. Open the existing Bayern career: set Ambitious buying and a selling stance that lists spares; with the window
   open play a few weeks and read **Staff → Recruitment** for an "Exchange in hand" block, its stage and what it waits for;
   answer the request to list the spare (or decline: nothing should change).
3. Open **Dressing Room** and a player's profile: trust now starts neutral for you with a player you never managed.
4. Play a match, pause at half time, give the talk, **save**, quit and reopen: the talk is held once and the
   second half carries it.
5. **Data Hub → Team** after a match you played managed and one simulated: the passes are shown by definition,
   never as one average; tackles read "not measured" for the managed one.
6. Finish a season; try **New career** at a club with no league (a Dutch club in the shipped world): the button is
   disabled and says why; **Job opportunities** shows only playable clubs.
7. Resign or be dismissed, let a year pass, apply for a job.

*This candidate is for local playtesting only. It is not notarised, not published, and carries no engine
source or world database.*
