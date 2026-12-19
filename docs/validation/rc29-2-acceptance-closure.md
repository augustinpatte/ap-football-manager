# RC29.2 source-audited closure

Branch `rc29-1-closure`, continued from `22e54773`. Save schema **v081** (no migration in this work). Private
engine pin `ca04f05d` unchanged (`Cargo.toml` and `Cargo.lock`). World revision 11. Nothing was pushed,
tagged, packaged or distributed. Private evidence (run logs, replays, the study binary) stays in
`~/apfm-scratch/rc29-2/`; this file holds redacted summaries only.

## Decision: **NO GO for owner play**

Product defects were found and fixed in the time, calendar, managed-match and delegation paths, with red
evidence for each, and the frozen psychology and managed neutral-identity studies were run to completion
and pass. But the GO rule needs every critical path to have genuine evidence and **no unexplained native
progression stall**, and:

* **No native session was run.** No installer was built from this tree; the last installer is still the
  RC29.1 one, built from `f28fa3f9`, which does not contain these fixes.
* **The July 4 native stall is not reproduced or resolved natively.** The backend and the frontend's own
  rules cross it in every flow (A1), and the likely cause is identified, but a likely cause is not a
  native crossing.
* Lanes E1–E5, the native halves of C and D1, and D3 were not run (rows below).

None of the unrun rows needs the owner. What turns this into a GO is: build the installer from the final
commit and run the native journeys (July 4 crossing, a live match with half-time save and reopen, quit
paths, the two owner copies, accessibility and layout, CSP detector, a 60-minute session). **Public
distribution remains NOT AUTHORISED / NOT READY** (ad-hoc signature, private engine, world licences), as before.

## Final automated gates, on `d287d922`

| Gate | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo clippy --locked --workspace --all-targets -D warnings`, default and `--features mcp` | pass, pass |
| `cargo test --locked --workspace` (default) | **6790 passed, 0 failed, 181 ignored** |
| `cargo test --locked --workspace --features mcp` | **6856 passed, 0 failed, 181 ignored** |
| `npm run lint`, `format:check`, `knip`, `check:docs`, `build` | pass (lint, format, knip, docs paths, build) |
| `npm test` | **4008 passed | 10 skipped (4018)** (458 passed | 2 skipped (460) files) |

The 181 ignored tests are the long and source-gated ones (real FM24 world and database, owner copies,
multi-season studies). **They did not run**, and "ignored" is not a pass: in particular the two ignored
`foreign_calendar` tests and the FM24 `fm24_reload` / adapter suites need the real source world and were
not run, so the calendar fix is proved on the generated gate world only.

## Register

States: PASS, FAIL, BLOCKED, NOT RUN. *New* = run on this tree in this mission; *inherited* = carried
from RC29.1 on an unchanged contract.

| # | Requirement | State | Evidence / observed value |
|---|---|---|---|
| A1 | The July 4 native stall: reproduce, root cause, native crossing | **NOT RUN natively** (backend and frontend-logic matrix: new PASS) | The RC29.1 stall run was a throw-away isolated root and kept no seed, root or log, so it cannot be replayed (what was lost: all of it). Fresh generated careers on the app's start path, 3 seeds × {Continue, Continue-to-next-event, Skip}, 95 days each (`commands/game/progression_tests.rs`, `--ignored`, ran green): the career starts 2026-06-01, **the first match day is the 2026-07-04 friendly**, the first competitive match 2026-08-01, the window passes Closed → Open → DeadlineDay, no blocker stood in any run, and no two consecutive answers moved nothing. Most likely cause (not proved): on a match day Continue shows the match confirmation and sends nothing until confirmed, and the app's default `live` mode then opens the match screen. A quick 40-day guard runs by default |
| A2 | Stop discards an accepted day | **PASS** (new) | The two supplied tests were red on `22e54773` (9 pass, 2 fail, `apply` called 0 times) and are green. Hook fixed (`useDigestAdvance.ts`): Stop only means "send no further day"; the accepted day's snapshot, recap and dismissal are applied once through the store's stamp fences; a run is fenced to its career and stops on unmount. 11 companion tests. A played day answered with no snapshot made the old hook loop without bound (worker out of memory on the old code): now an error plus a refresh. Real store used, not a mock. Not run: renderer/backend/SQLite agreement after Stop against a running app |
| A3.1 | Match-day claimed at the 60-day cap | **PASS** (new) | Reproduced in source and by test. `skip_to_match_day` and `advance_to_next_event` now answer `arrived` (a match is today, including on day 60), `day_limit` or `season_complete`; the frontend maps each, and an unknown answer is an error, not a match day. Red on the old code: cap, next-event cap, season-complete |
| A3.2 | Missing firing status in the single-day flow | **PASS** (new) | Confirmed: plain Continue and a delegated match day answered `advanced` after a dismissal (silent). Now `fired`; an already-unemployed manager is not re-announced. Digest and batch already did it. Known consequence: a delegated match day on which the manager is dismissed shows the dismissal dialog without the day's result digest (`advance_day_in_mode`) |
| A3.3 | Season boundary in streaming and batch runs | **PASS** (new) | The batch loops and `advance_one_day` played past a completed season, for an employed and an unemployed manager. They now stop (`season_complete`) and never roll over for the player. Open: `is_season_complete` gates league and national cups, not continental fixtures, so a skip can stop short of a later continental match |
| A3.4 | Missing snapshot / stale UI | **PASS** (new) | Blocked and match-day answers apply a newer snapshot and ignore an unchanged one; malformed and unknown answers and rejected calls stop with an error and a refresh |
| A3.5 | Kickoff refusal after the day-start repair | **PASS** (characterised, new) | With a loaded career whose repair moves a match: the refused kickoff plays nothing and does not move the clock or today's match; the repair's move and its notice stay (a correction committed on its own) and are not repeated or announced twice by the retry. The refused call returns no snapshot, so the screen learns of the repair on its next refresh |
| B | Calendar drift after a dismissal | **PASS on the generated gate world** (new); FM24 source gates NOT RUN | Reproduced: after a dismissal at 200 employed days the three rollovers fell on 2034-10-20 / 2035-10-19 / 2036-10-20 and England, Portugal and the Argentine clausura opened on mid-November every season (139 and 108 days off their authored openers), against 2034-04-30 / 2035-04-30 / 2036-05-13 and 1 August for the matched employed run. Cause: with no league of their own the world was paced by the slowest country (Argentina's October). Fix: the season is paced by the last club a league lists (`pacing_team_id`), and the other countries keep renewing on their own calendars as when employed. The dismissed run's editions now equal the employed run's in all three rollovers (`a_dismissal_does_not_move_a_ladders_calendar_for_good`, red on the old rule while every liveness assertion passed). `leagueless_staggered` (6), `foreign_calendar`, `generated_calendar`, `career_continuity`, `season_lifecycle`, `continental_lifecycle` green. A manager with no league club in their history (unemployed from day one) keeps the old whole-world fallback, so that case still opens late; imported FM24 career and rehire in another country rely on the own-club path and were not run on real data |
| C1 | Exchange off, legacy plans | **PASS** (new) | A plan saved by a build that ran the exchange survived while recruitment was Manual or unassisted, and the offers and listing duties still read it. `retire_when_switched_off` removes the plan, the assistant's own listing and its `listForExchange` requests every day and on load, nothing else (a manager's listing, an ordinary proposal about the same player and the target as a candidate stay). Integration tests compile `ofm_core` as a normal dependency (6) and a save-load test reads the file back. Dedicated history line in 12 locales. `EXCHANGE_ENABLED` stays false |
| C2 | Management round trips (transfers, delegation, registration, job search) | **NOT RUN natively**; backend journeys inherited | The existing backend journeys (`playable_journey.rs`, ran in the default suite) pass. No native interaction was performed |
| D1 | Matchday acceptance | **Partly: defect found and fixed (new); native matrix NOT RUN** | **The managed engine never played extra time**: every managed knockout tie that was level after 90 minutes was recorded as a draw (seed 7: 2–2, no extra time, no shootout). The input now carries the engine contract's extra-time and shootout rules for knockout ties. 40 managed ties: 17 reach extra time, 8 penalties, all decided; the steppable session decides them too and a checkpoint taken inside extra time resumes to a byte-identical report (16 seeds). Not done: a second leg after a first leg with goals is still played to 90 (the engine cannot be told the aggregate): known gap, now documented in `engine_decides_the_tie`. The career replay exporter now finds a tie that really reaches extra time (or penalties), verifies it from the replay, and refuses to write otherwise; three genuine replays (extra time 3–1; 0–0 on penalties 2–4; 2–2 on penalties 5–4) pass the real-data viewer suites after three test-side corrections (own-goal side convention, regulation-only period order, injury-aware eleven a side). Those suites are env-gated and do not run in CI |
| D2-A | Interaction arm, frozen protocol, seeds 101–108, 10 seasons | **PASS** (new) | All 16 runs ended `violations=0`. Paired against a matched no-interaction run from the same tree (the old 48 rows predate the RC29 dressing-room changes, so the frozen rule requires fresh matched runs). Interaction − quiet, n = 8, Student t df = 7, margin ±0.05: below 45 at season 10 **+0.0046 [−0.0149, +0.0242]**; above 80 at season 10 **+0.0031 [−0.0124, +0.0186]**; below 45 mean of ten **+0.0003 [−0.0117, +0.0124]**; above 80 mean of ten **+0.0033 [−0.0043, +0.0108]**: all four inside the margin. No claim of a causal effect. The morale shares are across all clubs' seniors, as the test prints them |
| D2-B1 | Managed neutral identity against the production session | **PASS** (new) | `managed_neutral_identity`, worlds 2001–2006, first 200 competitive fixtures each: **1200 fixtures, 2400 fixture-sides, 0 mismatches, 0 skipped**. For each: the production adapter on a neutral state equals the study's zeroed input byte for byte and simulates to identical raw engine output (events in order, frames, score, statistics); the real interactive session plays the identical match from three different neutral states (morale 45, 60, 80); the half-time checkpoint covers every starter and bench player (7600 players per world) with no non-zero mindset. Control at morale 100: non-zero mindsets in 1200/1200 inputs and checkpoints, a different outcome in 1200/1200. Not done: a substitution actually made and then read |
| D3 | Debug/release determinism | **NOT RUN** (inherited bound) | Inherited from GAMEPLAY28.1 at the same pin: release is identical on rustc 1.95.0 and 1.99.1; the digest matches only at opt-level 3 with debug-assertions equal to overflow-checks; plain debug differs; cause unproved. This session added release-vs-release checkpoint equality inside extra time and across neutral states (no inconsistency), but did not trace the first divergent tick |
| D4 | Statistics round trip | **Partly** (new) | A managed tie that goes to extra time and penalties, recorded through the real path: 120 minutes on the lines, goals on the lines equal the match's goals (own goals aside), team lines and fixture result agree, the shootout is stored beside the score. Not done: one career through season fold, club change, save/reload, exports, Data Hub and comparison |
| E1 | Dock quit, close paths, recovery | **NOT RUN** | No native session |
| E2 | Imported-world chooser, backup/restore, both owner copies | **NOT RUN** | RC29.1's library-level result stands for its build only |
| E3 | Locales, keyboard, VoiceOver, sizes | **NOT RUN natively** | Locale gates pass (new keys in 12 locales, reviewed). The accessibility reviewer found no new regression and no improvement: the shared modal frame still has no dialog role, focus trap or live region (pre-existing) |
| E4 | CSP detector, advisories | **NOT RUN** | The 3 Rust advisories were not re-read; no detector self-test |
| E5 | 60-minute native session, timings | **NOT RUN** | |
| F | Gates, reviewers, package | **Partly** | Gates above. Five reviewers ran on `22e54773..HEAD`; findings below. No package was built |

## Reviewer findings and what became of them

Fixed: the managed second-leg rule (architecture P1); the over-length `time.rs` loops, split into shared
stop logic and a response builder (architecture P2); the day limit of the streaming digest (accessibility);
one definition of the exchange reason key; `pacing_team_id` reusing `club_league_table` (dedup); the zh-CN
register and the hard-coded "60" (i18n); a leaked mock queue that made one test pass by accident, a
vacuous kickoff-refusal fixture, a save test that never read the file, missing next-event cases and an
overclaiming progression assertion (test quality).

Left open, by name:

* The rollover summary and payouts still key off the manager's actual club while the rollover is now
  paced by the pacing club (`process_end_of_season`, architecture P2, unproved): a dismissed manager with
  two ended countries could be summarised from the other one.
* `is_season_complete` ignores continental fixtures (A3.3).
* Replay consistency checks run only with a supplied real replay; a small committed fixture with an own goal
  and an injury would put them in CI (test quality P2).
* The default 40-day progression guard takes about a minute in a debug build under load.
* The modal frame's dialog semantics, focus return and live region; the footers use raw palette classes
  like their siblings (accessibility, pre-existing).
* Duplications for epic #589: the `LeagueTable` + `participant_ids` predicate (3 copies besides
  `club_league_table`); the interactive-match play loop (4 copies); the drawn-knockout-tie finder (2);
  the `careerEpoch` guard idiom; "re-read `getActiveGame` after a failure" (3); JSON differs (3).

## Not claimed

No native assertion, no accessibility pass, no installer, no real FM24 source gate, no debug/release
root cause. The private engine was read (its integration contract) and not changed.
