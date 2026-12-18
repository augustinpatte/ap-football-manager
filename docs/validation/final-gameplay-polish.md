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

**Closure:** the unfinished parts of this report were taken up by GAMEPLAY28.1; its closure section is at the end of this file and
supersedes the verdicts above where they differ.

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

---

# Closure: GAMEPLAY28.1

*Written 18 December 2026.* Start: local `848918d2` (the GAMEPLAY28 report), which was pushed to `origin/apfm/main` as an
**incomplete checkpoint** at the start of this mission (a fast-forward from `56c82dd0`, after a scan of the diff for secrets,
private paths, data files and the engine pin; `Cargo.lock` unchanged). Everything below was done after that push. Save schema
**v080 (unchanged: no migration was needed)**, world revision 11, private engine pin
`apfm-match-lab` `ca04f05d4536f1b02484cab5e047a4ae5f5d0ccd` (reachable by an authenticated `git ls-remote`; `Cargo.lock` untouched).
Evidence levels as above: **nothing here is native-window evidence.** Browser evidence is headless Chrome on the page harness,
described honestly in section 6.

Two protocols were committed **before** any result of theirs was read:
[gameplay28-1-confirmation-protocol.md](gameplay28-1-confirmation-protocol.md) (`6ce4f7d6`) and
[gameplay28-1-delegation-protocol.md](gameplay28-1-delegation-protocol.md) (`a84fe431`).

## Verdicts

| Workstream | Verdict | In one line |
|---|---|---|
| 1. Career continuity | **PASS** for what could be reproduced; staggered-calendar stall **not reproducible** (characterised) | Two real defects found and fixed (an empty ladder held a leagueless season for ever; an unemployed manager was told "fired" at every rollover); the unemployed manager can now fast-forward and is stopped by job offers |
| 2. Delegated recruitment | **SWITCHED OFF, not delivered** | 11 completed exchanges: the eleven never changed, the best eighteen fell 0.025 on average. The frozen rule says switch off, so it is off |
| 3. Match statistics | **PASS** for players, team and exports; **CONDITIONAL** for old saves | A player's passes are shown by definition and never pooled; old lines read `unknown`; two duplicated implementations remain |
| 4. Dressing room | **PASS** for the three built items; **CONDITIONAL** on trust | Partnership evidence, a validated answer to an influential player's serious concern, a leader's departure noted once. No new psychology; trust is still single-slot |
| 5. Matchday and confirmation | **CONDITIONAL** | Engine behaviour is identical across two toolchains in release; debug differs (cause unproved); a cross-build checkpoint is refused. Studies: see section 5 |
| Local package | see Package | |
| Native acceptance | **NOT VERIFIED** | No native window was driven |
| Public release | **NOT AUTHORISED** | Unchanged |

## 1. Career continuity

**Staggered calendars.** Tested in the gate world (England August–May, Portugal finishing in November, Argentina a split season, and a
World Cup qualifying table that never starts), through the real daily turn and rollover: a manager dismissed after 200 employed
days (Portugal and Argentina already renewed on their own calendars, England not), a manager stranded at a club no league lists,
and a manager unemployed from day one, **three rollovers each** (`season-harness/tests/leagueless_staggered.rs`). Seasons ended after
276, 364 and 367 days (dismissed and stranded) and 291, 365 and 365 days (day one); no club was paid twice for a season; every
edition was archived once and in sequence; fixture ids stayed unique. The suspected stall needs ladders to be renewed daily
while the manager has none, and `renew_due_countries` returns at once for a manager with no country, so nothing staggers
the ladders afresh: the existing predicate is safe. **Negative control:** restoring the old "every league table" fallback makes the
test stall at 520 days. One quality finding, not a stall: a manager dismissed mid-season sees England renewed from the rollover
anchor, so its season runs October to August for the rest of the career (cosmetic, left; P2).

**Defects found and fixed** (each red first):
- A ladder the generator never gave fixtures held a leagueless season for ever (`has_a_season_to_play`; test
  `a_ladder_that_was_never_given_fixtures_does_not_hold_a_leagueless_season_back`, and its counterpart: a ladder with fixtures to
  play and none yet played still holds the season back).
- `advance_to_next_season` answered `"fired"` whenever the manager had no club afterwards, so the end-of-season screen
  showed the dismissal dialog at every rollover of an unemployed manager. It now answers "fired" only for a dismissal that
  rollover made (`an_unemployed_managers_rollover_is_not_a_dismissal`, red with the guard disabled).
- The existing fast-forward never rolled a season over for a manager with no club and never stopped for anything. It now stops at the
  season end (the player reads the summary), stops for a job offer that arrives (`DecisionKind::JobOffer`, an offer already waiting
  does not stop it), reports a passed offer under the target-date policy, and never reports a firing. The header offers it beside
  Continue. The one-day path is unchanged.

**Not changed, and why.** No manager is ever appointed for the player. The refusal entry points (new career, apply, hire, switch) were covered by GAMEPLAY28 and
are unchanged. `get_season_awards` still answers world-wide for a manager with no division, which the Awards tab documents.
The leagueless/unemployed summary and its message were covered in GAMEPLAY28. A staggered world was not exercised for a
leagueless manager in the imported FM24 world beyond the five-season Ajax run of GAMEPLAY28.

## 2. Delegated recruitment: switched off

The diagnostic seeds (Burnley 1–3) showed the same exchange twice, Trésor (76, 27) for Maouassa (74, 28), valued "+6" by the model
and leaving the eleven's true rating unchanged and the best eighteen lower. The model's gain is a multi-year forecast. Before
evaluating, an exchange was made to require a present-day gain as well (`is_worth_making`: `now_gain` at least the ordinary floor
and the incoming player starts; applied at all three call sites). Then the **frozen** matrix: Burnley, Bayern, Luton, seeds 101–112
(never used), 420 days, Total authority, ambitious buying, balanced selling, baseline `56c82dd0` against the candidate; plus
Balanced and Economical controls (12 pairs).

| Measure (candidate − baseline) | Burnley | Bayern | Luton |
|---|---|---|---|
| Plans / rooms made / cancelled | 12 / 11 / 1 | 0 | 0 |
| Completed (sold and bought) exchanges | **11** | 0 | 0 |
| Eleven's mean true rating | −0.14 [−0.30, +0.03] (margin −0.25: inconclusive) | 0.00 | 0.00 |
| Best eighteen | −0.18 [−0.37, +0.01] (inconclusive) | 0.00 | 0.00 |
| Permanent departures | −2.6 [−7.0, +1.8] (inconclusive) | 0.00 | 0.00 |
| Permanent arrivals | +0.25 [−0.57, +1.07] (pass) | 0.00 | 0.00 |
| Registered seniors, wage bill, cash | +0.3, −604, −0.1 M (all inside) | 0 | 0 |
| Integrity (clubs over 30, over commitments) | 0, 0 | 0, 0 | 0, 0 |

**Per exchange, across the transaction** (`P28|qual` trace: the club's true ratings on the day before the outgoing player left and the day
after the incoming one arrived): the eleven changed by **0.00 in all 11**; the best eighteen by **−0.025 on average [−0.055, +0.006], worst
−0.06, raised in 2 of 11**. The same two swaps account for all of them (Trésor for Maouassa; Ramsey for Diatta; Ekdal for
Larrazabal). **Frozen rule: "the mean transaction change is not positive with 5 or more completed" → SWITCH OFF.** The
controls were **byte-identical** (12 of 12, outcome lines and logs).

So `EXCHANGE_ENABLED` is `false` (`delegation_replacement.rs`): no plan is made, no player listed for one, a plan saved by an
earlier build is given up and the assistant's own listing taken back. The machinery and its scenarios stay, and run in the
unit tests. A guard test fails if the constant is flipped. **Verified on the real world:** with it off, Burnley seeds 101–103 are
outcome-identical to the baseline (the history differs by the "no place" line the baseline writes). This is **not delivered**: an
ambitious assistant with a full senior list does what the GAMEPLAY28 baseline did. What the traces explain: the earlier
"24 → 10 departures" is **not** explained by the exchange suppressing sales: over 12 seeds the departures difference is −2.6 with an
interval spanning zero, the plan does not stop other duties from running (`look_for_players` continues while a plan is making room),
and the divergence after a first plan is the chaotic one of a world whose daily draws moved. **Not established:** why the model
rates these swaps positively when true ratings do not (position fit is suspected, not shown).

Pipeline scenarios added (all against the real pipeline): a target lost after the outgoing sale (no resurrection, no repeat listing),
an independent sale while an exchange waits (no second approach, no starter sold), an unanswered request lapsing, the predicate's
four edges. **Not built:** "urgent squad weakness", "pending commitments" and "approval rejected at the buyer" scenarios beyond
what the existing 15 cover; and the fixture's seller never completes a purchase, so a *registered* exchange is measured in the
matched careers only.

## 3. Match statistics

**The contract (one, documented):** a pass count belongs to a definition (`PassFamily`: `chain` = the classic engine's chain-of-play
log, `spatial` = every pass of the managed engine, `unknown` = a line from before provenance). Counts, attempts and accuracy are never
added across definitions; a selection with two definitions shows each with its own minutes, counts and rate and **withholds** the pooled
figure; a measured zero (a side whose engine records players' passes, and a player who made none) is told from an unmeasured match;
tackles stay "not measured" for the managed engine.

**Changed:** `analysis/players.rs` (`Coverage` keeps the family of every side, `PassFigures`, `pass_split`, `pass_family`), the profile
DTO (`family`, `split`; season/career totals are named `unknown` because they are folded without the engine), the Data Hub table
(detail list), its CSV/Markdown export (a definition column and a split column, the pass note, no pooled figure), the comparison
(figures of different definitions are shown with their own definition, never highlighted, and noted), the profile card, and the
**team export** (it showed the split on screen but not in the file: found by review, fixed).

**Evidence:** five pass-definition scenarios (a player in both engines, swapped tags as a negative control, one definition, an old
line, a measured zero); `season-harness/tests/mixed_mode_statistics.rs` on the real recording path with the classic engine, the
managed engine and a line rewritten as pre-provenance, one player present in all three, saved through a real save file and reloaded
(identical rows; the old line is still `unknown`), and the same with the engines swapped; frontend tests for the export (mixed and
single player, mixed team), the comparison rows and notes, and the table.

**Not done / limits:** old saves' season and career totals read `unknown` (they cannot be split); the percentile review for
mixed-mode cohorts was not repeated (passing is never ranked, as before); the Data Hub Players table and the profile were
rendered in the browser harness with a synthesised mixed row (section 6) but not on a career that actually mixed engines in the
native app; the pass-family aggregation still exists in three Rust places (`summary.rs`, `players.rs`, `match_review.rs`) and the
`Unknown` policy differs in the match review (it names nothing): recorded for epic #589 rather than consolidated now.

## 4. Dressing room

Built on the existing machinery, no new model and **no change to the DYNAMICS27 sporting coefficients**:
- **Partnership evidence.** `Partnership.since` (the first start the record holds; absent for older records, which then claim none)
  and an observation of where the pair stands in the likely eleven (both in, one outside, both outside), shown as evidence and never
  as an instruction.
- **A serious concern from an influential player** (`respond_to_concern`): four answers (listen, explain, go over an existing
  commitment, not now), the set computed by the backend for that player and club (explain only for a morale or playing-time
  concern; "go over" only where a promise or open renewal talks already exist), a 14-day lockout read from the record of answers
  (a first version reused `talk_cooldown_until` and could be bypassed by an ordinary talk: found by review, fixed, with a
  regression test), trust moved by a bounded amount (+2, +1 for morale only, +3, −2, clamped), never morale, never the grievance, no new
  promise, an event and a record of the answer (the newest 20), refusals with `be.error.dynamics.*` keys that write nothing.
- **A leader's departure**, noted once: recorded only when a leader of the previous look is no longer a senior of the club, with
  one inbox note naming who now leads; no morale effect; losing the armband is not a departure; a first look, a new club and a spell
  without a club invent none (the last found by review, fixed).

**Trust semantics (unchanged, stated):** `trust_with` holds the one manager whose trust it is; once another manager has replaced
it the first manager's is gone (single slot, no history). A returning manager recovers it only if nobody replaced it. Old saves with
unknown ownership read as neutral for a newcomer and are claimed by the manager who leaves.

**Not done:** per-manager trust history; familiarity semantics for transfer away and return and academy promotion beyond the loan
conversion; a lineup observation beyond the three-way partnership state. The "one outside the likely eleven" case is built in
the view and covered in the browser variant only, not by a Rust scenario (the small test squad cannot leave a player out).

## 5. Matchday and independent confirmation

**Saved career and match.** The GAMEPLAY28 atomic read is unchanged. The existing suites already cover the rest of the matrix
(talk submitted as play resumes is refused; a commit waiting on the live lock sees the resumed match; a request from another
career is not applied; simultaneous duplicates take effect once; each occasion takes effect once through save, reload, retry and
rollover; a live match cannot be finalised twice; a damaged saved match is discarded with one notice). Added: a checkpoint
whose engine **world digest** this build cannot reproduce is discarded with one notice and the fixture stays scheduled
(`a_checkpoint_from_a_build_that_plays_differently_is_refused_not_resumed`; the first version of this test only reached the
envelope's checksum, a reviewer found it, and it now rewrites the digest through the repository's writer so the checksum is valid).

**Engine determinism** (private engine, exact pin `ca04f05d`, checkout clean, **both** toolchains): release passes both tests on
**1.95.0 and on 1.99.1** (the engine checkout defaults to 1.99.1, APFM pins 1.95.0: the earlier runs were on the other one); debug fails
both on both, with the same digest (`ca5cbbb31a06b69b` against the pinned `91d61058e30fea73`). So release-to-release equivalence
across toolchains holds and the difference is debug against release only. A profile-setting bisect on the digest test: the pinned digest is
reproduced by opt-level 3 with debug-assertions and overflow-checks **both on or both off** and not by either alone, and not by opt-level 0 at
all: it is a build-configuration sensitivity, not a `debug_assert` side effect (none exists in the engine). **The cause is not
established.** Nothing was re-pinned and no coefficient changed. Contract: the shipped app is a release build; a `tauri dev`
build plays different matches from the same seed, so replays and **saved mid-match checkpoints are not portable between
profiles, and a mid-match checkpoint from the other profile is refused safely** (above). No private-engine source change was needed
or made.

**Real replay suites** (release engine, newly exported): `replayDerived.real.test.ts` and `replayConsistency.real.test.ts`, 10 tests, **0
skipped**, on a replay of a **career** match (arbitrary player ids, 97 MB, from the gate-world career; this is the previously rejected
case). The fault was the test fixture's assumption that player ids start with `home-` or `away-`; the sides now come from a
sidecar the exporter writes (`export_career_replay`), else the fixed fixture's prefix, else an even half-split checked against the
events, else a refusal. The simulation was not touched. The fixed-fixture replay was exported by the gate run (section Gates). **Extra time
was not exported:** the gate world has no cup tie for the manager within 200 days and the exporter does not build the FM24 world.

**Psychology confirmation** (model unchanged: morale 0.15, calm band 45–80, no settled bonus). N = 48 pairs was fixed from the
disclosed variance of seeds 9–16 before any run. **Study A, ten seasons, 48 pairs (seeds 101–148, fresh), the imported world, Bayern, unattended, against the pre-psychology build
`c64204f2`** (`base_aggregates.bin`, as DYNAMICS27 built it) and the candidate built from the GAMEPLAY28 functional tree. Intervals:
Student t, 47 degrees of freedom, the seed as the unit; 48 of 48 runs on both builds kept every season invariant and none was
dropped or rerun.

| Criterion (margin) | Tenth season: difference [95 % interval] | Mean of ten: difference [95 % interval] | Verdict |
|---|---|---|---|
| Senior morale below 45 (±0.05) | +0.004 [−0.008, +0.015] | +0.002 [−0.006, +0.009] | **PASS, PASS** |
| Senior morale above 80 (±0.05) | −0.003 [−0.010, +0.004] | −0.002 [−0.007, +0.003] | **PASS, PASS** |
| Matches won by three or more (±0.015) | +0.002 [−0.004, +0.007] | +0.004 [+0.001, +0.007] | **PASS, PASS** |
| Goals per match (±0.10) | +0.039 [+0.003, +0.075] | +0.023 [+0.007, +0.038] | **PASS, PASS** |
| Spread of league points (±8 %) | −0.04 [−0.21, +0.14] | +0.02 [−0.03, +0.06] | **PASS, PASS** |

The other six metrics as the mean of ten, all **PASS**: home share +0.0002, draws −0.002, shots +0.008 per match, yellow cards +0.008,
dismissals +0.001, injuries −0.001 per match. **All ten predeclared cells pass; the three cells DYNAMICS27 left INCONCLUSIVE
(morale below 45, wins by three or more, goals per match, tenth season) now pass.** The goals-per-match interval does not include zero
(+0.023 as the mean of ten, +0.039 at the tenth season), well inside the margin of 0.10; it is reported, not argued away: a 2 %
rise in goals over ten seasons of one club, below a tenth of the margin. The interaction arm (`dynamics_career` on seeds 101–108) was **not run**:
the three-season, ten-season and match-level studies cover the unattended and the talk effects, and the full-interaction tool
prints only the morale shares; recorded as not done. **A change after the candidate binary was built** (the concern answers,
leader departures and statistics presentation, all outside the daily football) could in principle touch the contract; they draw no
random number and move no rating, and the final tree was checked against the study's candidate run for seed 101 (identical for seasons 1 and 2, every figure except the wall-clock time).

**Study B, the managed engine (M12), 2,400 fixture-sides per arm** (generated gate worlds 2001–2006, the first 200 competitive
fixtures of each, both sides treated; **0 fixtures skipped**; fresh worlds), each arm paired with its own neutral control on the
same fixture, seed, squads and tactics:

| Arm vs neutral | Goal difference | Goals for | Goals against | Shots for | Shots against | Win probability |
|---|---|---|---|---|---|---|
| **up** (+100) | +0.098 [−0.002, +0.199] | +0.033 [−0.037, +0.102] | −0.065 [−0.133, +0.002] | **+0.29 [+0.09, +0.49]** | **−0.29 [−0.49, −0.09]** | +2.5 pts [−0.2, +5.1] |
| **down** (−100) | **−0.195 [−0.291, −0.099]** | **−0.125 [−0.189, −0.060]** | **+0.070 [+0.002, +0.139]** | **−0.63 [−0.83, −0.44]** | **+0.25 [+0.05, +0.44]** | **−3.0 pts [−5.6, −0.5]** |
| **talk+** (+50, the interaction arm) | +0.010 [−0.085, +0.106] | −0.015 [−0.082, +0.052] | −0.025 [−0.092, +0.042] | +0.04 [−0.16, +0.24] | −0.21 [−0.41, −0.01] | +0.4 pts [−2.1, +2.9] |

Against the frozen criteria: **(2) mechanism** — shots for rise with `up` and fall with `down`, intervals excluding zero: met.
**(3) goal effect** — detected for `down` (−0.195), **not detected for `up`** (+0.098, interval touching zero); not a blocker, as written.
**(4) bound** — |Δ goal difference| 0.098 and 0.195 against 0.30, |Δ win| 2.5 and 3.0 points against 12: met. **(5) scale** — the
talk arm (0.010) is smaller than `up` (0.098): met. **(6) direction on shots against**: consistent. **(1) neutral identity — not
tested by this run:** in the managed path the control *is* the cleared-mindset session (nothing to compare with); the engine's own digest
test that pins a neutral match passes in release (section above). The classic engine's identity check was done by DYNAMICS27 (0 of
1,520 mismatches) and the classic path is unchanged. Nothing here was tuned, no seed dropped and no margin moved.

## 6. Browser and owner saves

**Browser.** Headless Chrome on the page harness at 960×640 and 1440×900, English, French and German, light and dark (six
combinations), screenshots read: the Dressing Room (concerns with their answers, the record of answers, partnership evidence, a
leader's departure among the recent events, the refusal of an answer shown in an alert) and the Data Hub players table with a
player's detail. **What is real and what is not:** the answers are the *real* answers of the commands for a copy of the owner's
Bayern save (`export_the_analysis_answers_of_a_saved_career`); because that save's matches predate provenance and it has no
recorded dressing-room evidence, the Dressing Room's concern, replies, partnership and event fields and one player's mixed pass
split were **written by a script into that real shape**, and the harness has no handler for `respond_to_concern`, so the refusal
path is what the answer button shows. Result: 24 of 36 view checks clean, the other 12 are exactly that unanswered command; no
sideways scrolling, no past-the-edge elements, no leaked translation keys, no placeholder text, no clipping; the keyboard walk
(50 stops from the top at 960×640) had no stop without a ring, label or visibility, **but never reached the answer buttons**
(the hierarchy list comes first), so keyboard access to the answers rests on the unit tests (the buttons are in a `fieldset`
with a named legend, focus moves to the player's row after an answer). **Not run in a browser:** the job refusal and recovery
screens, the recruitment card (the exchange is off), the half-time flows and post-match screens (nothing in them changed), the
fast-forward dialog for an unemployed manager (unit-tested; no harness state without a club).

**Owner saves** (two saves, copied and hashed; originals unchanged, SHA-256 in the scratch ledger): each was upgraded by the build
(v079 to v080), advanced one season through the real daily turn, saved and reloaded: Bayern 219 days, 0 violations, save 61 MB, a
room read 5.6 ms; the second save 217 days, 0 violations, 49 MB. This is the **library** path (`dynamics_career`), not the packaged
binary, which was only launched isolated (Package).

## Gates

Functional tree `5133f6b9` (the tests ran at `01e3cb48`, the clippy and format gates at `5133f6b9`; between them only a test file's
formatting changed). Nothing was run from a dirty tree.

| Gate | Result |
|---|---|
| `cargo fmt --check` | clean |
| clippy `--locked --workspace --all-targets -D warnings`, default and `--features mcp` | **clean** (the first run **failed** on `unnecessary_sort_by` in a new test, fixed; both rerun clean) |
| `cargo test --locked --workspace --no-fail-fast`, default | 189 suites, **6,673 passed, 0 failed**, 178 ignored, no `SKIPPED` line (GAMEPLAY28: 6,630) |
| the same with `--features mcp` | 189 suites, **6,739 passed, 0 failed**, 178 ignored |
| FM24 source-backed (`cargo test --release -p fm24-adapter -p season-harness`, copy of the source database, revision-11 world) | 94 suites, **447 passed, 0 failed**, 104 ignored, no `SKIPPED` line |
| `fm24-adapter -- --ignored` | **16 passed**, 0 failed |
| reload and calendar studies (`fm24_reload`, `foreign_calendar`, `--ignored`) | **3 passed**, 0 failed |
| frontend `npm test` | 452 files passed, 2 skipped; **3,949 passed**, 10 skipped (the two real-replay files, run separately below) |
| the two real-replay suites, newly exported release-profile replays | **10 passed, 0 skipped**, on the career replay (arbitrary ids) and on the fixed fixture's |
| `npm run build`, `lint` (7 infos, one new: a `role="group"` that became a `fieldset`), `format:check`, `knip`, `check:docs`, `src/i18n` (12 locales) | pass. **Correction:** the GAMEPLAY28 table says lint passed; at its last commit `TeamAnalysisSections.tsx` had a `noRedundantRoles` error (an added `role="list"`). Fixed here |
| private engine, exact pin, release, toolchains 1.95.0 and 1.99.1 | both tests **pass** on both; debug fails on both (section 5) |
| fresh checkout, empty `CARGO_HOME`, no `.cargo/config.toml`, authenticated git | `cargo build --locked -p ofm_core -p db` **succeeds**, fetching `apfm-match-lab` at `ca04f05d` (an earlier machine-local path or cache could not have hidden it) |
| browser journeys (headless Chrome, page harness) | section 6 |
| owner saves, two copies | section 6 |

**Ignored tests:** 178 in the default and MCP runs, as in GAMEPLAY28 (studies, probes, the `mcp-e2e` display tests, which were not
run). **Negative controls recorded:** the old every-table fallback (the staggered test stalls at 520 days); the unemployed
"fired" guard (red without it); the pass-definition tags swapped (two tests, one on the real recording path); the cooldown
bypass (regression test); the checkpoint digest rewritten with a valid checksum (refused with one notice); a returning manager's stale leaders; the exchange
predicate's four edges. **Not recorded:** a mutation of the provenance stamping code, or of the trust-claim fix of GAMEPLAY28.

**The five reviewers ran on the integrated diff** (`848918d2..62ce112c`; findings fixed, listed here).
*Architecture:* the concern lockout reused `talk_cooldown_until`, which other code treats as a same-day flag, so an ordinary talk
could reopen an answered player (fixed, regression test); stale leaders across a spell without a club (fixed); `cargo fmt` (fixed).
*Tests:* the checkpoint test reached the checksum, not the digest; the new-club test could not fail; the exchange tests did not
discriminate; no frontend test of the comparison's definition logic (all four fixed or added, except that the exchange fixture
cannot offer a forecast-better decoy: the matched careers are the evidence). *i18n:* a gendered Czech form, Turkish and Indonesian
register, a pt-BR word (fixed); the word for "concern" differs between the old and the new keys in seven languages and the
translations speak of "him" (left, recorded). *Accessibility:* focus lost after an answer, a silent repeat announcement, `role="group"` for
a `fieldset`, a duplicated heading level, a separator read aloud (all fixed, with a focus test). *Duplication:* `seniors`, the open
job offers predicate (fixed); the team export lacked the pass split the screen shows (fixed); the pass-family aggregation in three
Rust places and the `Unknown` policy, the `homeIdsFrom` half-split copy, a repeated button class (recorded for epic #589).
**The late fixes were not re-reviewed by the agents** (they were tested and gated).

## Package

`~/apfm-scratch/gameplay28-1/release/AP-Football-Manager_0.3.0_arm64.dmg`: a **new** installer; the GAMEPLAY28
(`4bf6fc7f…988cd`) and DYNAMICS27 (`8f6afc25…c14e30`) installers were not touched.

| | |
|---|---|
| Functional commit | `5133f6b92744946cc7a207e6cdc0ae3a24d2f97c` (built from an empty `git status`; the commits after it change `docs/` only) |
| SHA-256 | `34830a983b1db95736c87e48d3112630c4e8de7d87eb1f27beaf667eb3250b80` |
| Size | installer 18,800,667 bytes; app 36,040 KB |
| Checks | `hdiutil verify` valid; ad-hoc signature verifies (**not notarised**); Mach-O **arm64** only; the bundle holds `Info.plist`, the executable, the signature resources and two data files (`default_names.json`, `default_nations.json`), no database, save or engine source; **0** occurrences of a home-directory path in the binary; `Cargo.lock` and `Cargo.toml` unchanged since GAMEPLAY28 (engine pin `ca04f05d`) |
| Isolated launch | with a temporary `HOME`: the window loaded, `get_settings` and `get_active_game` answered, the app created its own data folder (`Library/Application Support/com.apfootballmanager.app/saves`), ran 15 s and was stopped by its pid. **The native window was not operated** |
| Save and world | save schema **v080 (no migration in this mission)**, world revision 11; the two owner saves were upgraded and played through the library path (section 6), not through the packaged binary |
| Rollback | **back up the whole app-data folder before the first launch.** A save opened by this build is v080, readable by the GAMEPLAY28 build and not by DYNAMICS27's. The earlier installers are intact |
| Not done | native window, notarisation, any public upload |

## Open issues

| # | Severity | Issue | Affects the owner's playtest? |
|---|---|---|---|
| 1 | P2 | The ambitious exchange is **off**: the model values swaps true ratings do not show; cause (position fit?) unproved | Only as an absent feature: a full senior list is as in GAMEPLAY28 |
| 2 | P2 | The private engine plays differently in debug and release; cause unproved (private repository) | No (release build); a `tauri dev` run is not portable to a release save mid-match |
| 3 | P2 | A manager dismissed mid-season sees England's calendar drift to October–August | Only after a dismissal |
| 4 | P2 | Season and career pass totals of old saves read `unknown`; a mixed career shows a split from the first match under a recording build | Mixed-engine careers |
| 5 | P2 | The pass-family aggregation exists in three Rust places and the `Unknown` policy differs in the match review | No |
| 6 | P2 | The psychology interaction arm was not run; neutral identity of the managed path is evidenced by the engine's digest test only | No |
| 7 | P2 | A leader moved to the youth or reserve list is recorded as having left the room | Rare |
| 8 | P2 | Answering a concern with "listen" is worth +2 trust every 14 days at no cost while the grievance stands (bounded, clamped) | Possible farming of a small number |
| 9 | P2 | Browser evidence is a page harness with partly synthesised answers; keyboard access to the answer buttons not walked in a browser; extra-time replay not exported; job, recruitment, half-time, post-match screens not re-shot | Yes: the native window was not operated |
| — | P0/P1 | none known | |

## Residual risk for the owner's V1 playtest

| Area | Risk | Why |
|---|---|---|
| Opening the package | Medium | Isolated launch only; the native window was not operated; not notarised |
| Saves | Low | No schema change; both owner saves ran a season on copies; **back up the whole app-data folder anyway** |
| Dressing Room answers | Low–medium | New surface, bounded effect (trust only), covered by tests and the harness; not seen on a real mixed career |
| Statistics | Low | Pooled figures cannot appear; old saves read `unknown`, which may look like missing data |
| Unemployment | Low–medium | New fast-forward and job-offer stops, unit and harness tests; no native run |
| Delegated recruitment | Low | The exchange is off; the rest is unchanged from GAMEPLAY28 |
| Match determinism | Low in release | Do not load a release save in a development build mid-match; the checkpoint is refused safely if you do |

## Owner checklist (by hand; none of it was done here)

1. Back up the whole app-data folder. Install the new DMG beside GAMEPLAY28's and DYNAMICS27's (both untouched).
2. Open the Bayern career; under Staff → Recruitment with Ambitious buying and a full list, confirm no "Exchange in hand" appears.
3. Dressing Room after some matches: partnerships show "since" and a line about the likely eleven.
4. When a leader or an influential player raises a serious concern: answer with each choice on different days; the record lists
   it, the grievance and the wage are as before, and a second answer within two weeks is refused with a reason.
5. Let a leader go (sell or loan); the next weekly look adds one inbox note naming who leads now.
6. Play a match managed, simulate others; Data Hub → Players: a player in both shows each definition and no accuracy; export the CSV
   and read the definition columns; compare two players of different definitions.
7. Get dismissed or resign; use Fast forward with no club: it stops at a job offer and at the season end; the end-of-season screen
   shows no foreign table and no dismissal dialog.
8. Play a match, talk at half time, **save mid-match**, quit, reopen: the talk is held once.
9. With VoiceOver, move to the answer buttons of a concern: the group is announced with the player's name; focus returns to his row.
10. Note anything odd in the inbox history or the delegation log and send it back.

## What was not done (GAMEPLAY28.1)

The interaction arm of the psychology study; the managed-path neutral identity run; an extra-time replay; browser journeys for the
job refusal and recovery, recruitment status, half-time (successful and refused) and post-match screens; a native window; a packaged-binary
run of the owner saves (library path only); per-manager trust history; consolidating the pass-family aggregation; a re-review by
the agents of the late fixes; a mutation of the provenance stamping and of GAMEPLAY28's trust fix; RELEASE28 (not started, as instructed).
