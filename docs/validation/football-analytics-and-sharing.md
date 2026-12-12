# Football analytics and sharing (ANALYTICS26): validation

*Written 12 December 2026.* Branch `apfm/main`. Start of this completion run
`c57cd016659a2b9be46b1d6706c71fab5e8ca79a` (the earlier partial run started at `620efad5`). Last
functional commit `cd91cab0e03c36e26bb99134ae223bb6d44cb861`; this report is committed after it. World revision 11; match engine pin
`apfm-match-lab` `06d59fb1` (unchanged, `Cargo.lock` engine entry unchanged).

Evidence levels used below: **unit** (Rust or vitest), **backend** (the real Tauri command function on a
real or generated career), **browser** (headless Chrome on the page harness, mocked IPC answering with
what the backend answered for a copy of a real save), **native** (the macOS window). **Nothing here is
native evidence: the window was not operated.**

## Verdicts

| Area | Verdict | Why |
|---|---|---|
| A. IMMERSION25 closure and the A-findings | **GO** | Competition identity, season money, integrity items done and tested |
| B. Data Hub | **GO** | Team, Players and Opponent sections; backend, unit and browser evidence |
| C. Pre-match report and match analysis | **CONDITIONAL GO** | Done and tested; the pre-match button on the match setup screen has unit evidence only; pass counts are the engine's sparse events |
| D. Universal comparison | **GO** | From profiles, the players table and scouting |
| E. Export | **CONDITIONAL GO** | CSV and Markdown, copy and save; the native save dialog was not operated |
| Persistence | **GO** | One additive migration (v078), upgrade tested, two real saves (v074, v075) upgraded from copies |
| Analytics honesty | **GO** | Unmeasured is never zero; observations, readings and suggestions kept apart |
| Knowledge integrity | **GO** | Comparison and opponent answers tested to carry no hidden ability, potential or unscouted attribute |
| Usability | **CONDITIONAL GO** | Browser checks at 960×640 and 1440×900, EN/FR/DE, light and dark; no native run |
| Local package | **GO** for the owner's local playtest | Built from the gated tree, verified, audited, launched in isolation |
| Native acceptance | **NOT VERIFIED** | No native window was driven; owner checklist below |
| Public release | **NOT AUTHORISED** | Private engine licensing and data rights are untouched |

## Requirements

| Requirement | Implementation | Source | Evidence | Verdict |
|---|---|---|---|---|
| A1 competition identity, honest peers | Each recorded line carries its competition id (migration v078); older lines are placed only from an exact fixture record (season, fixture, both clubs), never guessed. Default cohort is the club's own division and edition, by that season's members; worldwide is a separate choice and says so. The same rule drives ranks, the scatter, player percentiles, the opponent report and exports | `domain/src/stats.rs`, `db/src/sql/v078_match_competition.sql`, `ofm_core/src/analysis/{identity,cohort}.rs`, `turn/post_match.rs` | `analysis::identity` (3), `analysis::team` (20), v077→v078 upgrade test, repository round trip, a real save's 3,090 older lines all placed (0 unresolved) | GO |
| A2 opening cash and season money | Opening cash is what the club held on the first day; a later opening credit is a movement, not income; books opened in the summer are read from that day; a folded month or late books give no figure. One journal reader and one movement classifier. Three window defects found by this run are fixed (below) | `ofm_core/src/season_review.rs`, `season_review/{finances,transfers}.rs`, `movement_role.rs` | `season_review` (29 scenario tests); careers: each season's opening plus movement equals the journal's balance at its end | GO |
| A3 same-day sale and re-signing | **Not reproducible**: the arrival is read that evening; a test now holds it | `development_history/tests.rs` | unit | GO |
| A3 stored range vs recomputed flag | A disagreement flag is shown only when the readings reproduce the stored ranges, else "not assessed" | `scouting_dossier.rs`, `scouting_view.rs` | unit and integration | GO |
| A3 stale async answers | One keyed read hook; the career is part of the key | `src/hooks/useKeyedQuery.ts` | hook tests; dossier, review, timeline, analysis | GO |
| A3 intermittent `commands::world` test | Cause: temporary paths named from a clock with microsecond resolution (1577 of 1600 names distinct in a probe). Unique names; no retry added | `src-tauri/src/test_temp.rs` | the suite passed in every later full run | GO |
| A3 size limits on touched code | Rollover split into steps; end-of-season tests split (121 tests unchanged) | `end_of_season/steps.rs`, `tests/end_of_season_tests/` | suites | GO |
| B Team | Results, league points apart, measured detail with coverage, home and away, form, ranks, peer table, shots-against-goals plot with its table, match list into each analysis | `analysis/{team,summary}.rs`, `components/analysis/Team*.tsx` | unit, backend, browser | GO |
| B Players | Sortable, filterable, searchable; per-90 from 270 minutes; percentiles from 450 minutes and 10 peers of the same broad position in the same competition; a transfer moves no figure; retired and departed players keep theirs | `analysis/players.rs`, `PlayersSection.tsx`, `PlayersTable.tsx` | `analysis::players` (9), browser | GO |
| B Opponent | Next or chosen club: form, record, venue splits, league place, registered formation, ranks, late goals, dangers, injuries, optional suggestions; only matches before kickoff and public facts; neutral venues claim no home record | `analysis/preview.rs`, `OpponentBriefing.tsx` | `analysis::preview` (9) incl. `nothing_hidden_is_sent`, browser | GO |
| C pre-match report | The same report, also from the match setup screen | `OpponentReportButton.tsx`, `match/PreMatchSetup.tsx` | unit (`matchDayButtons.test.tsx`); browser only inside the Data Hub | CONDITIONAL GO |
| C match analysis | Recorded observations, a cautious reading, optional suggestions, kept apart; classic, instant, managed and older matches; missing detail said; from the list and after a match | `analysis/match_review.rs`, `MatchReview*.tsx`, `PostMatchScreen.tsx` | `analysis::match_review` (9), real-save browser render, replay suites | GO |
| D comparison | Two to four players, profile visibility rules, no overall winner, notes where figures do not compare | `analysis/comparison.rs`, `components/comparison/` | `analysis::comparison` (6), vitest, browser (profile: three actions) | GO |
| E export | Markdown to the clipboard, CSV or Markdown through a dialog the backend opens (no path from the screen), formula-injection guard, Unicode, sanitised name, 4 MiB cap, no silent replace; comparisons, team, players, opponent, match, season review, timeline, development readings | `commands/export.rs`, `src/lib/exports/` | `commands::export` (5), vitest | CONDITIONAL GO (native dialog unverified) |

## Metric contracts

| Figure | Scope and denominator | When missing |
|---|---|---|
| Results, goals, clean sheets | every recorded match of the selection | a club of the dormant world has no lines |
| League points | domestic league matches only | a cup result earns none |
| Shots, passes, tackles, interceptions, possession | measured matches only, count shown | "not measured", never 0; a line is measured when any detail counter is non-zero |
| Per-90 | minutes of measured matches for detail figures; from 270 minutes | absent |
| Percentile | same competition and broad position, 450 minutes, at least 10 peers | absent, with the reason |
| Ranks | clubs of the same division and edition with 5 matches (5 measured for detail) | absent, with the reason |
| History older than five seasons | folded into totals | not attributed to a season or club |

No expected goals, pass map or shot location exists in the engines' output, and none is shown.

## Defects found by validation in this run, and fixed

| Defect | Found by | Fix |
|---|---|---|
| A season's money and transfers began at its first league match: the close season belonged to no review | reading a real career's reviews | the window starts where the previous review stopped |
| Money or a signing dated on the rollover day, after the review, was in neither review | architecture re-review | the review records the posts it counted (`closingDayPosts`); the next takes the rest of the day |
| After a summer job move, the new club's review counted that club's previous prize money | architecture re-review | the window starts after the manager's last review |
| Removing one of two players closed the scouting comparison, which later reopened by itself | accessibility and architecture re-reviews | the dialog keeps its own list |
| A sending-off for a second yellow showed as 0 red cards beside the timeline | browser check | the figure counts the timeline's dismissals |
| Screen-reader text inside scrolling tables widened the whole page | browser check | the scroll box contains it |
| Focus lost after a link to another screen, at the last page of players | accessibility re-review | focus moves to the screen; buttons stay focusable |

Earlier rounds of the five reviewers (competition season selection, export overwrite, focus and
Escape handling, number-neutral wording, Turkish and French wording, machine-junk Russian position
labels, test gaps) were fixed in `f014138b`, `5c52fb30`, `cd5842e5`, `c19989cc`, `fbd92e2e`.

**Not re-reviewed:** the last three functional commits (`f722c5a4`, `28111074`, `cd91cab0`: the job-move
window, the dismissal count, the page overflow, dialog title and paging range) answer the final review
round and the browser check. They have tests or browser evidence, and all gates ran on them, but they
were not sent back to the reviewers.

## Gates

All on `cd91cab0e03c36e26bb99134ae223bb6d44cb861` unless said.

| Gate | Result |
|---|---|
| `cargo fmt --check`; clippy default and `--features mcp`, `--locked --workspace --all-targets -D warnings` | clean |
| `cargo test --locked --workspace` | 185 suites: **6,495 passed, 0 failed**, 176 ignored |
| the same with `--features mcp` | 185 suites: **6,561 passed, 0 failed**, 176 ignored |
| FM24 source-backed: `cargo test --release -p fm24-adapter -p season-harness` with a copy of the source database and the revision-11 world | 91 suites: **437 passed, 0 failed**, 104 ignored, no `SKIPPED` line |
| `cargo test --release -p fm24-adapter -- --ignored` | **16 passed, 0 failed** |
| frontend `npm test` | 446 files passed, 2 skipped; 3906 tests passed, 10 skipped (the two real-replay files, run separately) |
| real replay: `replayConsistency` and `replayDerived` on a freshly exported managed M12 match | 10 passed on each of two exports (a viewer replay and a managed match) |
| source-backed ignored studies: `fm24_reload`; `foreign_calendar` (imported world, five seasons) | 1 passed; 1 passed |
| revision-11 install from a copy of the source database | 31 checks, **byte-identical** to the owner's installed world (`678718d7…5e72`) |
| `format:check`, `lint` (6 pre-existing infos), `knip`, `build`, `check:docs`, 12-locale gates | pass |

**Ignored tests** (176, the same in both runs; no test failed or was retried). By target: 20 in
`mcp-e2e` (need a display; not run), 16 in `fm24-adapter` (run, see above), 21 in the app library (exporters,
benchmarks and season studies; only the replay and analysis exporters were run), 1 documentation example,
and these measurement studies and probes, not run unless named above: `ai_readiness_probe` 1, `career_load_profile` 1, `continental_competitions` 5, `d6_world_measure` 1, `db` 1, `diagnose_fm24_roster_counts` 1, `doc openfootmanager_lib` 1, `finance_flows` 1, `finance_journal_fold` 1, `fingerprint_hash` 1, `fm24_global_market` 1, `fm24_reload` 1, `foreign_calendar` 2, `integration5_europe` 3, `m3_academy_decisions` 1, `match_consequences` 1, `match_injuries` 2, `match_storage_cost` 3, `measure_ageing` 2, `measure_ai_market` 1, `measure_ai_market_volume` 1, `measure_calendar8` 1, `measure_distribution` 1, `measure_every_match` 2, `measure_fixture_delays` 1, `measure_history` 1, `measure_reputation` 1, `measure_strategy_recruitment` 1, `nightly` 11, `ofm_core` 9, `opening_ratings` 1, `opening_registration` 1, `p45_long_career` 2, `p47_appointments` 1, `p47_formation_engine` 1, `p47_formation_probe` 1, `p47_formations` 1, `p47_loans` 1, `p47_pricing` 1, `p47_profile_cost` 1, `p47_youth_causes` 1, `p4_lineup_gap` 1, `p4_loans` 1, `p4_manager_diversity` 1, `p4_results` 1, `p4_strategy_stability` 1, `p4_youth` 1, `p5_formation_matches` 5, `p61_dials_both_engines` 1, `p61_formation_selection` 1, `p61_formation_stability` 1, `p61_roles` 2, `p61_world_roles` 1, `p6_cross_engine` 4, `p6_finance_study` 2, `p6_formation_contests` 4, `role_distribution_probe` 1, `scenario_tests` 2, `scouting_and_youth` 1, `scouting_calibration` 1, `scouting_displayed_ranges` 2, `staff_training` 1, `strategic_ai_career` 1, `tactical_adaptation_probe` 2, `tactical_identity_probe` 1, `tactical_intelligence_career` 2, `tactical_typical_readings` 1, `thirty_season_finance_study` 1, `thirty_season_squad_study` 1, `watched_equals_unwatched` 1, `world_health_study` 1, `youth_intake_wages_probe` 1. Full names:
`~/apfm-scratch/analytics26/logs/ignored-tests.txt`. The frontend's 10 skipped tests are the two
real-replay files, run separately. `mcp-e2e`'s display tests are the only integration tests not run.

**Stopped runs.** Two pairs of gate runs were stopped part-way when a review finding changed the code;
they are not counted.

## Simulation equivalence and long careers

`career_world_fingerprint` (gate world, seeds 7, 23 and 101, three seasons each) prints the same
fingerprint, cash and counts for every season as the build before ANALYTICS26 (`620efad5`); only run
times differ. Invariants are clean.

Six careers through the real daily turn, saved, reloaded and compared, every analysis read at each
season's end, on copies only; all `violations=0`: the owner's two saves (one with a club change and the
former review kept), an elite, a constrained and an academy FM24 club (two seasons each), and a
generated world (ten seasons). The careers ran at `5c52fb30`–`1d70a0de`; the owner's two saves were run again on `cd91cab0`: the same
game-state hashes as before, each season's opening cash equal to the previous closing cash at the same
club, `violations=0`.

Analysis, export and comparison reads are observers: they draw no random number and write nothing
(tested by comparing the game before and after).

## Performance and storage

| Read (release, long careers) | median | max |
|---|---|---|
| Team | ≤ 4 ms | 11 ms |
| Players | ≤ 38 ms | 48 ms |
| Opponent | ≤ 24 ms | 30 ms |
| Comparison | ≤ 20 ms | 28 ms |
| Match analysis | ≤ 7 ms | 11 ms |

Payloads stay under 32 KB and nothing is added to the game snapshot the screens receive. In the browser
harness a section switch renders in under 10 ms and a comparison dialog in under 80 ms; this is Chrome
on mocked IPC, not the native webview.

Generated world, saves: 52.6 MB after season 1, growing to 179.4 MB after 10 and flattening once old
seasons fold; reviews 58.7 KB at ten; save 1.3–3.1 s, load 0.5–1.3 s. Owner save after two seasons:
72–88 MB. The new column costs one integer per recorded team and player line.

The `AnalysisTab` chunk is 36 kB (9 kB gzipped), the comparison dialog 11 kB (4 kB).

## Browser checks

Headless Chrome, a copy of the Bayern save (8 recorded matches): the Data Hub's three sections, the
match and comparison dialogs at 960×640 and 1440×900 in EN, FR, DE, light and dark; empty, loading and
failed states; season review with its former-club picker and long names; comparison from a profile; 80
Tab stops, all with a visible ring, a name and in view. No sideways page scroll; wide tables scroll
inside their own box and are keyboard reachable. Screenshots are private (a real career) and kept in
the scratch folder.

Actions from the screen concerned: the Data Hub is one click in the navigation; a match analysis or the
opponent report two more at most; an export one; comparison from a profile three (Compare, type a name,
pick); a former club's review two choices in Manager.

Not rendered: the match setup and post-match screens' new buttons (unit evidence only), contrast
measurements, screen-reader output, WebKit. The harness cannot answer some dashboard reads for a saved
career; those are not product behaviour.

## Storage, migration and rollback

Schema v078 adds `match_stat_fixtures.competition_ref` (one column). Season reviews gain the finance
and `closingDayPosts` fields in their existing JSON, `serde(default)`. A career saved by this build
**does not open in an older build**. To go back: quit, restore the backup of the app-data folder,
install the previous `.dmg` ([installation guide](../user-guide/installation.md)).

## Package

Built from `cd91cab0e03c36e26bb99134ae223bb6d44cb861` with a clean source tree, path remapping and its
own target directory, in `~/apfm-scratch/analytics26/release/`.

| Item | Value |
|---|---|
| Installer | `AP-Football-Manager_0.3.0_arm64.dmg`, 18,581,649 bytes, `hdiutil verify` VALID |
| Installer SHA-256 | `8108388d382fc0b3a61b51aaddd565bf49e9d62e16261724c83708a0e1a61f43` |
| Executable SHA-256 | `f931d85698249ce43110e892f1395f389f1bbb646a38c8b81b5a8f51e8e925d7` |
| App size | 35 MB, arm64, ad-hoc signature, `codesign --verify --deep --strict` passes |
| Contents | `Info.plist`, the executable, `default_names.json`, `default_nations.json`, icon, signature (`app_files.sha256`) |
| Audit of the executable | no home path, name, e-mail, private key, API token or save id; no engine stub; no database or save in the bundle |
| Isolated launch | 25 s smoke run: started as `cd91cab`, no error in its log, wrote only inside its test folder |
| Rollback | `~/apfm-scratch/playtest24/release/AP-Football-Manager_0.3.0_arm64.dmg`, SHA-256 `4aaf2b8ed2dad24b34786a218e173c134a5033ec2060dd3045b71a9de1992bd9`, untouched |

Previous installer 18.0 MB; this one 18.6 MB. The optional world file and saves are separate and not in
the installer. Not notarised, not distributed. The owner's saves, installed world and source database
were read only, from copies; their hashes are unchanged.

## Open findings

* **P0, P1:** none known.
* **P2:** native behaviour is unverified (window, save dialog, clipboard, focus in WKWebView).
* **P3:**
  * The engines record very few passes (about 36 attempts a side in the sample match), so pass figures
    describe the engine's events, not a real match's pass count.
  * Elsewhere in the game the red-card total still leaves out second yellows (only the new match
    analysis corrects it).
  * A match line from before v078 with no exact fixture record is left out of competition-scoped figures;
    in a save upgraded mid-season a cup tie can be missing from comparison and opponent figures while the
    players table counts it.
  * A save from before the cash journal, first loaded in a summer, shows that summer's money from the
    load day only.
  * The player percentiles here use a different definition from the profile card's percentile panel
    (owner decision).
  * The comparison's player search ignores accents; the players table search does not.
  * In a tall comparison the names scroll away; section headings step from level 1 to 3; focusing a
    pinned name scrolls the players table back; player and club links that open a profile leave focus on
    the page.
  * The opponent report can offer one suggestion, not two to four, when the record supports only one.
  * A few small duplications remain for epic #589 (points formula in the opponent report, a second
    match-outcome enum, the sortable header, ISO-date parsing).

None blocks further work. A public release stays blocked for the reasons it already was.

## Owner checklist (native; not done here)

1. Back up the app-data folder. Install the new build, open the Bayern save.
2. Analysis → Team: change competition, venue, season; open a match from the list; save the CSV and open
   it in a spreadsheet.
3. Analysis → Players: sort, filter, search, tick two players, Compare; press Escape and check focus
   returns.
4. Open a player's profile → Compare; add a player from another club; check unknown figures say unknown.
5. Before a match, open the opponent report from match setup; after it, open the match analysis.
6. Copy a summary and paste it elsewhere; cancel a save dialog (nothing should be claimed).
7. Manager → season reviews: pick a former club's season; export it.
8. Check 960×640, light and dark, and the French or German texts. Try VoiceOver on one table.
9. Finish a season and check the new review's opening cash equals last season's closing cash.

## For DYNAMICS27

Integration points, none implemented: `ClubSeasonLedger` knows who played each match for the club;
`InteractionRecord` is where a bounded sporting effect of a talk would be recorded; the match analysis's
observation list is where a morale observation would be shown. The engines read no morale.

## The earlier open items, reconciled

| Item (IMMERSION25 / PLAYTEST24) | State |
|---|---|
| Held-out calibration not untouched | Done on new namespaces (below) |
| `seal()`, loan-net, hook and wiring tests missing | Written and mutation-checked |
| Former-club reviews unreachable | Fixed |
| Legacy `meeting:<date>` key at commit | Could not reproduce; characterization tests hold it |
| Size limits (`capture`, `observe_match`, review view, rollover, end-of-season tests) | Extracted. Still over: the Development card and `scouting.rs` (not touched by this mission's changes to them beyond wiring) |
| Duplicates (journal reader, movement classifier, fetch hook) | One of each now. The two normal draws stay: the calibration is frozen against one |
| Real-replay cases skipped | Run on freshly exported matches |
| No visual pass | Browser pass done (below); the native window is still unseen |
| Native acceptance of talks, press conferences, meetings | Still not operated; unchanged by this mission |
| Assistant log capped at 120; pre-match conference files no article; no dashboard link to the team meeting | Unchanged, P3 |
| Matches equivalence shown for only four of ten careers | The world fingerprint is compared for three seeds over three seasons each; the ten-career matched study was not repeated |

## Section A as delivered on 11 December

The results of the first run, kept here because they are the evidence for reviews, attribution and the
scouting calibration.

### Season reviews

**Decision.** A review is a *club-season* of the career, identified by `(club_id, season)`. Reviews stay
readable after leaving a club and while unemployed. The list can be limited to one club; the screen
defaults to the current club, or to everything without one. A club the manager left mid-season is **not**
reviewed for that season (the game never saw its end); his earlier reviews of it and of every other club
stay. Returning to a club gives a new review for a new season.

**The bug reproduced.** `leader` read the players' season counters for whoever is on the roster. A player
who joined mid-season with 12 goals scored elsewhere led the club's table; a departed or retired top
scorer was missing. The statistics live outside `Game`, so `capture` could not read the per-match lines.
**Fix:** a compact `ClubSeasonLedger` (`domain::season_review`) fed once per finished competitive match of
the manager's club by `career_memory::observe_match`, counted for the club the player played for. The
review's leaders, best-rated line (floor: the greater of 5 rated matches and 40 % of the club's matches)
and academy breakthrough come only from it. With no ledger the leaders are **unavailable and named**, never
the counters. Old reviews are kept as written and labelled `seasonCounters`. Scope is stated: competitive
matches of this club, with the number of matches and the date they start from; a ledger that saw fewer
matches than the league season says so (`leadersCoverage`).

**Transfers.** Loan purchases (`LoanToBuy`) are a line of their own and one head, not two; retired
players' archived movements are read; dates are bounded to the season; a missing fee is counted apart
(`permanentMovesWithoutFee`) and is not zero; loan fees are a separate net; a free signing is not "missing".

**Finances.** A compact section from the cash journal for the season's days, computed at the seal (the
prize money is paid between capture and seal): income and expenses by the club's own season-total kinds,
wages, opening cash, net cash movement, closing cash, transfer fees paid and received as cash. It is
**absent and named** when the books opened after the season's first league match or a month of the window
was folded. (Updated on 12 December; see the A2 row above for the window.)

**Cups.** The furthest round and "lost the final" where the archived edition has rounds; otherwise nothing.

**Retention.** 40 club-seasons; reviews more than 12 seasons behind the newest keep every summary fact and
list what was compacted (`transferLines`, `milestones`). Measured: one detailed review 9.9 KB; 40 with
compaction 162 KB.

**Evidence.** 19 scenario tests in `season_review/tests.rs`, 7 in the domain crate, a production
save/reload round trip with non-default values for every new field, command-level tests. Every rule has a
test that fails with the rule removed (the reviewers' mutations and mine; the survivors they found were
closed).

### Milestones and development

Reproduced and fixed, each with a failing test first:

* **Season counters carried across a transfer or a loan** inflated the new club's baseline tally. A
  mid-season arrival's and a loanee's earlier matches are no longer claimed (a loan's appearances since it
  began are; its goals were never snapshotted, so none are). What is not claimed reads as *first recorded*.
* **A match delivered twice counted twice** (tally 3 appearances / 9 goals; manager 3 matches / 3 wins).
  `CareerMemory.observed_matches`, keyed `season|competition|fixture`, now stands in front of the observer,
  and only for matches the club or a followed player was in (an earlier version recorded every fixture of
  the world; the architecture review caught it).
* **A retired player's moves** were not on his timeline; now they are, with `movementsKnown` (unknown is
  not "never moved"). Two same-day moves have distinct keys.
* **A player sold and signed again** was read only at the next month's first. His return now gets an
  arrival reading, and the chart breaks there. (The same-day case could not be reproduced.)
* The 19-attribute stored order is a contract file (`src/lib/developmentAttributeOrder.contract.json`)
  tested by name in Rust and TypeScript; the dossier's different order is tied to its slots by a by-name test.

### Scouting calibration (the model is frozen; nothing in it changed on 12 December)

**Changes** (frozen before the final evaluations, commit `72c58164`): `ranges_of` returns
`DisplayedRanges` with separate ability and ceiling disagreement flags (a contested ceiling is no longer
shown as consensus); readings more than 120 days older than the newest no longer narrow a range; the
ceiling range never starts below the ability range; the academy's ceiling range is never a point.
The normal draw and the model's constants were not changed.

**Contract.** Each range is its own 80 % statement about its own quantity; no joint guarantee is claimed.

**Trials, all disclosed.**

| Trial | What happened |
|---|---|
| 0 (dev) | D5 (a contested ceiling is flagged) was mis-specified: a 5-sigma injection gives 94.3 % theoretical power. Corrected to 8 sigma and a 0.995 threshold before any final read. Model unchanged |
| freshness (dev) | Without the window a developing player at 6 points a year had coverage 0.55 to 0.67 (floor 0.72); with it every judged cell passes. This is the demonstrated defect |
| academy 1 (dev) | Lifting the ceiling's low end to his ability collapsed ranges to a point (width 0, coverage 1.0). Fixed; C1 split in two because the first table ignored that the floor adds coverage by construction |
| academy final 1 | **Failed** C1 in two cells (weak department, ages 16 and 19, ceiling 88: 0.9011 and 0.9029 against 0.90). Cause: the criterion. The interval reaches 101.8, the scale ends at 99, so the theoretical coverage is exactly 0.9000 and the bound sat on it (standard error 0.0024). Namespace **discarded**; bound set to 0.93 at ceiling 88 in the open; new namespace generated before re-freezing |
| final runs | Displayed ranges D1 to D11 (`a3-final-cf84f51d2975`, 20 000 per cell): **pass**. The original eight criteria (`…-orig`): **pass**. Academy (`a3-acad-final-c924957dadce`, 15 000 per cell): **pass**. Each read once |

The earlier `holdout` prefix, which a probe and a study had read, is retired and never called independent.

**Figures** (20 000 per cell, a non-final namespace that judges nothing; `a3_report_cells`):

| Ability, judging 60 | Coverage | Signed bias | MAE | Mean width |
|---|---|---|---|---|
| 1 report | 0.800 | −0.002 | 2.39 | 6.7 |
| 3 reports, one scout | 0.798 | −0.002 | 1.96 | 5.3 |
| 3 scouts | 0.811 | −0.011 | 1.36 | 3.6 |

Judging 40 and 80 are within 0.008 of 0.80 in every row (judging 60 within 0.012). Ceiling coverage: 0.808 (age 18, 15 above ability),
0.885 (age 22, 5 above), 0.813 (age 27, at his ceiling).

**Limits.** (1) For a player close to his ceiling the ceiling range's middle sits above the truth by
construction (a ceiling cannot be under his ability): +2.2 at 5 above, +3.9 at 0 above; coverage holds.
(2) A player developing at 10 points a year, read three times 120 days apart, has coverage 0.67 to 0.68;
reported, not judged. (3) Reports saved before this change keep the range they were written with, while the
disagreement flag was recomputed from fresh readings. Closed on 12 December: the flag is now shown only
when the readings reproduce the stored ranges, and otherwise reads "not assessed".

## The earlier partial run

The first run (11 December) did section A and a first Team slice. Its statement that a lightweight match
writes zero lines was wrong: matches of the dormant world write no lines at all. Its A-findings are the
A rows above.
