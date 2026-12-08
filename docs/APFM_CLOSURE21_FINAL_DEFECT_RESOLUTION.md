# CLOSURE21 — final confirmed defects and acceptance closure

Baseline `00c54182` (BALANCE19 + RELEASE20, accepted). Branch `apfm/main`. M12 stays pinned at `06d59fb1`. Evidence and tools: `~/apfm-scratch/closure21/`.

(Sections A, B and D2 are final; the others are filled in as their studies finish — see the verdict table.)

## A. The post-match report reads the match's record

**Root cause (reproduced on a real managed M12 match).** `MatchSimulation::handleManagedFinished` hands the page no events, `settleSnapshot` could rebuild only the goals from the stored scorers, and `PostMatchScreen` counted shots, fouls and corners from that list. For a match the engine recorded as 11 v 16 shots, 3 v 3 fouls and 0 v 1 corners the page said 1 v 3, 0 v 0, 0 v 0, "no goals" for a 1–3 and "quiet match" for a match with a caution and two substitutions. The count also left out `PenaltyMiss` and `ShotOnTarget` (the engine's own report counts both). The shootout tally and extra time were read from a live snapshot a managed match does not have.

**Evidence.** The Rust test `the_stored_report_of_a_managed_match_agrees_with_its_timeline_and_survives_a_reload` plays an interactive M12 match to full time, checks the stored `CompactMatchReport` against the canonical timeline (shots, corners, fouls, per side) for the finalised and for a fresh-SQLite-reloaded game, and — when asked — exports the reloaded `MatchResult`. That file (`src/components/match/fixtures/managedMatchResult.json`, a real 1–3 with 27 shots, a yellow card, two substitutions and 23 marks) is what the frontend tests drive through the page's managed-finish path. The backend report was correct throughout; the defect was the page.

**Correction.** One source for what was recorded: the stored report. `postMatchStats.ts` resolves the statistics (report first; the engine's own accumulation rule over a timeline only when it is known to be complete — a classic live match played out; otherwise *unavailable*, never zero); `finalResult.ts` reads key moments (goals, own goals with their player, missed penalties, cards, injuries) and substitutions from the report, keeping a played-out live snapshot's own; `PostMatchScreen` takes the stored result for the shootout tally and "after extra time", and shows shots on target and red cards. Goal sources need the corner or free kick before a goal, which the report does not keep: they read "not recorded" rather than every goal being "open play". A figure nobody recorded is a dash plus screen-reader text (`NotRecorded`), not a zero or a tooltip.

| surface | before | after |
|---|---|---|
| shots / on target / fouls / corners / cards | rebuilt from goals (1 v 3, 0, 0) | stored report (11 v 16, 3 v 9, 3 v 3, 0 v 1, 1 v 0) |
| scorers, key events | empty for a managed match | the report's goals, cards, penalty misses, own goals |
| substitutions | the pre-match snapshot's (none) | the report's |
| shootout, extra time | live snapshot only | stored tally; "after extra time" |
| ratings, possession | already read from the stored report | unchanged (kept) |
| goal sources | every goal "open play" | "not recorded" unless the timeline is complete |

Tests (red before green): `MatchSimulation.managedReport.test.tsx` (real fixture; mutation `storedResult={null}` fails it with `[ '–', '–' ]` against `[ '11', '16' ]`), `PostMatchScreen.report.test.tsx`, `postMatchStats.test.ts`, `finalResult.test.ts`. The reopened report is the fixture itself (it was read back from a fresh reader). No browser journey was driven (see §F).

## B. Historical presentation policy

**Finding.** `generate_past_world_history` gives every career a past (league tables, manager tenures and totals, season awards, rivalries) that the simulation reads as an initial condition (`Manager::rating` reads the manager's win rate; job offers read the last finish). Presented as results, for a real club (`fm-c-` ids) it is a falsehood. Verified: DATA17's player backgrounds are separate (`CareerBackground`) and untouched; the tournament history (`edition_archive`) is only ever written by played seasons; no in-career code writes `world_history` awards or rivalries.

**Design (the lightweight marker the brief preferred, plus facts).** `RecordOrigin { Unverified (default), Recorded, Generated, Invented }` on `TeamSeasonRecord`, `ManagerCareerEntry`, `ManagerCareerStats`, `HistoricalSeasonAwardsRecord`, `WorldRivalry` (`#[serde(default)]`; all JSON columns, no migration). `ofm_core::record_origins` classifies from what is provable — season before the career began; ids in the reserved import namespaces — at creation (Invented for real subjects, Generated for a fictional world) and on every load (a legacy save is never read as verified: a pre-career season of a real club becomes Invented, of a fictional one Generated, a season the career played Recorded; a real manager's totals, where a made-up past and played matches are mixed and no fact separates them, stay Unverified). Presentation shows only `Recorded` and `Generated`: club profile history (with a note that earlier seasons are not recorded), hall-of-fame titles, manager tenures, the managers directory's totals and a vacancy's last season, the job offer's "last finish". Nothing the simulation reads consults `origin` (all reads: `hall_of_fame.rs`, `job_offers.rs` text, `record_origins.rs`).

**Proof that sporting and economic outcomes do not move.** Same world, club, seed (revision 11, Elche, seed 2, two seasons, everything scope): the 00c54182 build and the A+B build produce identical season-end fingerprints (`0b3ca08f1f745a54`, `bb24d77a59c8d027`) and identical finance, market, competitions and ecosystem lines (`b_iso/`). The fingerprint covers tables, fixtures, results, players, staff, managers and the inbox. Unit tests: classifying changes `origin` fields and nothing else (JSON equal with `origin` stripped); a generated real-club world and a fictional one have the same tables and positions.

**Not done / limits.** Awards and rivalries carry `origin` but no screen presents them (nothing to hide); `Generated` is shown as before. A career begun from a historical snapshot classifies on its start year. The page harness fixture (`fixture.generated.ts`) has no `origin` and so shows no history until regenerated.

## D2. Free-agent knowledge

**Rule (narrow, one existing tier).** A free agent whose last club — his release in the game, else the latest senior spell of his recorded past — played in the manager's own division within the last two seasons is `Known` (the tier every player of the division already has): the staff watched him every week. Nothing is granted beyond `Known`, nobody is reserved for the user, no AI club is delayed, the pool is not strengthened (the knowledge function is read only by the viewer's screens, the scouting contest and the delegated assistant).

**Evidence (natural, not staged).** Revision-11 world, `balance19_freeagents`, Full delegation from 1 June, seeds 1–3: 4 of 3,000 free agents become known (they were 0); at Elche 2 of the 41 who would make the best eighteen, at Osasuna 1. At Valencia the assistant offered a free agent on 1 June, he signed on 2 June (`FreeAgentSigning`, a Senior, rated 76, gain 1) in all three seeds and never before the rule. It is a small effect by design (the pool is mostly foreign): the route works in ordinary progression, it does not fire often.
