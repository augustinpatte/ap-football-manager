# Football analytics and sharing (ANALYTICS26): what was done, what was not

*Written 11 December 2026. This report covers a mission that was **not completed**. Section A (the
closure of the IMMERSION25 acceptance work) is done and verified at source level. Section B (the Data
Hub) is a first slice: one team analysis and its screen. Sections C, D and E (pre/post-match
analysis, universal comparison, export), the integrated long-career and browser acceptance, and the
local package were **not started**. Nothing here claims otherwise.*

Start: `620efad533a98ad71c289aaa86f4abd9487e176c` (branch `apfm/main`, clean tree, schema v077, world
revision 11, M12 pin `06d59fb1`). Last functional commit: `40bbe980`; this report is committed after it.
Everything is **local**: nothing was pushed (the remote is public, and the mission's push is conditioned
on gates that are not all met).

## Verdicts

| Workstream | Verdict | Why |
|---|---|---|
| A1 season reviews | **CONDITIONAL GO** | Behaviour and tests are complete and mutation-checked; no rendered check, and a duplicate journal reader remains (P2) |
| A2 milestones and development | **CONDITIONAL GO** | Attribution defects reproduced and fixed; same-day re-signing and a few size limits are open |
| A3 scouting calibration | **GO** on the stated criteria | Frozen criteria, three trials disclosed, final namespaces each read once; two limits stated below |
| A4 closure items | **CONDITIONAL GO** | Interaction and wiring tests done; some size-limit violations not extracted |
| B Data Hub | **NO GO as specified** | Team slice only: no Players or Opponent section, no scatter, no per-row navigation to matches |
| C, D, E | **NO GO** | Not started |
| Persistence | **GO** | Additive JSON parts, no migration, production round-trip tested with non-default values |
| Analytics honesty | **GO for what exists** | A lightweight match is never a measured zero; denominators are matched; standings say when they do not exist |
| Knowledge integrity | **GO for what changed** | No new surface shows ability, potential or any scouting estimate beyond the existing range rules |
| Usability | **NOT VERIFIED** | No browser or native window was driven |
| Local package | **NOT DONE** | No app or DMG was built |
| Native acceptance | **NOT VERIFIED** | No display access in this run; owner checklist below |

## What changed, by commit

| Commit | Content |
|---|---|
| `c0ed361d` | A1: club-season ledger, leaders from it, transfers, finances, cup stage, retention, former-club access |
| `afaf3020` | A2: attribution of season counters, one-match-one-count, retired timeline, return-to-club readings, attribute-order contract |
| `72c58164`, `8178742b`, `df955091` | A3: displayed ranges (ceiling disagreement, freshness, coherence), academy ceiling never a point, frozen criteria, report figures |
| `9aa5a885` | A4: legacy meeting key, a commit racing a resume with the live lock held, a stale career, wiring tests, `observe_match` split |
| `40bbe980` | B slice (`team_analysis`, `get_team_analysis`, Analysis tab) and the fixes from the five reviewers |

## A1. Season reviews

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
wages, net cash movement, closing cash, transfer fees paid and received as cash. It is **absent and named**
when the journal opened inside the window or a month of it was folded.

**Cups.** The furthest round and "lost the final" where the archived edition has rounds; otherwise nothing.

**Retention.** 40 club-seasons; reviews more than 12 seasons behind the newest keep every summary fact and
list what was compacted (`transferLines`, `milestones`). Measured: one detailed review 9.9 KB; 40 with
compaction 162 KB.

**Evidence.** 19 scenario tests in `season_review/tests.rs`, 7 in the domain crate, a production
save/reload round trip with non-default values for every new field, command-level tests. Every rule has a
test that fails with the rule removed (the reviewers' mutations and mine; the survivors they found were
closed).

## A2. Milestones and development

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
  arrival reading, and the chart breaks there.
* The 19-attribute stored order is a contract file (`src/lib/developmentAttributeOrder.contract.json`)
  tested by name in Rust and TypeScript; the dossier's different order is tied to its slots by a by-name test.

## A3. Scouting calibration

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
disagreement flag is recomputed from fresh readings, so an old report can show a range built from older
readings beside a flag built from the newer ones.

## B. The Data Hub: first slice only

### B1. Metric contracts (what the Analysis tab reads)

| Metric | Producer | Scope and denominator | Missingness | Simulation modes |
|---|---|---|---|---|
| Results, goals, clean sheets | `TeamMatchStatsRecord` (every match) | per match, 90 minutes plus extra time; a shoot-out is not in the line | none | all |
| League points | derived from the result, domestic league kind only | league matches of the selection | a cup result earns none | all |
| Shots, shots on target, passes, tackles, interceptions, possession | `TeamMatchStatsRecord`, from the match engine's report | **measured matches only**, count shown | a lightweight match writes zeros; a line counts as measured when any detail counter is non-zero (the rule `backfill_detail_minutes` already uses); never a measured zero | engine matches measure; the dormant tier does not |
| Conversion (goals per shot) | derived | goals of the measured matches over their shots | absent when no match was measured | as above |
| Standing | derived over every club's lines | same competition **kind**, same season, clubs with at least 5 matches (and 5 measured for a figure over detail); ties share a rank | absent, with the reason, for a mixed scope, a latest-N window, a venue cut or too few matches | as above |
| History beyond five seasons | `StatsState.fold_old_seasons` | lines older than 5 seasons are folded into per-team totals with no season or club attribution | not available per season | all |

**Known limits.** A line records the competition *kind*, not its id, so two cups of one kind are one scope.
Whether a match was measured is inferred from its counters, not stored (a persisted flag needs a migration).
Penalty shoot-outs are not in the line.

### B2 and B4. What exists

`ofm_core::team_analysis` (pure) and `get_team_analysis` (read-only, computed in place under the lock, no
copy of the history): results, league points apart from cups, measured detail with its coverage, home and
away, a rolling 5-match trend (points only where all five were league matches, shots only where all were
measured), the newest 40 matches, and the standing. The Analysis tab (club navigation) has competition,
venue, window and season filters, summary cards, tables beside the chart, an opponent link, and loading,
empty, error and "nothing selected" states.

**Budget, stated before measuring:** over 250 000 lines median under 25 ms, 95th percentile under 50 ms,
payload under 40 KB. **Measured** (release, 252 450 lines, 21 runs): median 5.86 ms, p95 9.18 ms, payload
14 945 bytes. Rendered page latency was not measured (no browser).

### Not built

Players section, Opponent section, shot-volume scatter, per-row match navigation, peer percentiles on the
screen, historical-season picker beyond the five kept, any export.

## C, D, E and the rest

Not started: pre-match opponent report, post-match explanation, universal comparison, CSV and Markdown
export. `get_team_analysis`, the review reads and the attribute contract are the groundwork they would use.

## Reviewers

All five ran on the diff `620efad5..9aa5a885`; the architecture, dedup, i18n and accessibility findings
and the test review's gaps were fixed in `40bbe980` where real, with the new tests mutation-checked.

| Reviewer | Fixed | Left open (named) |
|---|---|---|
| Architecture | observed-matches growth; one match-identity function; `expect` in domain; double disagreement call; `pub` widened | `capture` near its length limit; a stored range vs a recomputed flag on old saves (A3 limit 3) |
| Dedup | one serde-name helper; finance fee fields instead of frontend enum-name lookups | **the review's journal reader duplicates `simulation_report::finances`**; movement classification duplicates `simulation_report::movements::transfer_kind`; a keyed-fetch hook copied four times; `deferred()` test helper; the ceiling floor differs between scouts and the academy on purpose (commented) |
| Test | 11 mutations that survived are now killed (ledger once-guard through the real path, coverage negative control, best-rated share floor, transfers dedupe, folded journal, free signing, retired flag, pre-season arrival, relevance gate, view wiring, hook late-answer, development card mount) | sleep-based race test (asserts the refusal key; the interleaving relies on a 100 ms wait); statistical tests fold many criteria into one test each |
| Accessibility | arrival marker in the readings table; "and N more" for cut lists; announcement on opening a review; heading levels | list roles in WKWebView; contrast not measured |
| i18n | wording in es, id, cs, it, fr, ru, tr | none |

## Evidence

| Gate | Result |
|---|---|
| `cargo fmt --check` | clean |
| clippy, default and `--features mcp`, `--locked --workspace --all-targets -D warnings` | clean |
| `cargo test` for `domain`, `ofm_core`, `db` (unit and integration) | pass |
| root library tests (`--lib`) | 706 passed, 20 ignored; **one first run failed `commands::world::…rejects_json_that_is_not_a_world`, passed alone and on rerun; cause not found** |
| frontend `npm test` | 3841 passed, 10 skipped; 2 files skipped |
| `npm run build`, `lint` (exit 0; 6 existing infos, none in this work), `format:check`, `knip`, `check:docs`, the 12-locale gate | pass |
| frozen calibration, final namespaces | pass, see A3 |
| **Simulation equivalence** (`career_world_fingerprint`, gate world, seeds 7, 23, 101, 3 seasons each) | baseline `620efad5` and the final build print **identical** fingerprints, cash and counts on every season; invariants clean on both |

**Not run, and so not claimed:** the full `--workspace` and `--features mcp` test suites (`season-harness`,
`mcp-e2e`, `fm24-adapter`, `mcp-results`); the ignored FM24 real-world suites; the real managed-match
replay; the 10-season long-career study, the revision-11 Bayern copy, constrained, elite and academy
worlds; any browser or native rendering; the 960×640, light/dark, EN/FR/DE, long-name checks; screenshots;
contrast and screen-reader checks. The equivalence evidence is three seeds of one generated world kind.

## Storage, migration and rollback

No migration: the migration count is still 77, no SQL changed. The new data lives in the existing JSON
parts (`seasonReviews`, `milestones`), every field `serde(default)`, and a production save/reload test
carries non-default values for each. The wire copy of the game still strips the long memories, so the
ledger is never sent over IPC.

**Rollback.** An older build (`620efad5` or earlier) opens a save written by this one, because no type
rejects unknown fields; the new fields are ignored and are **dropped on the older build's next save**
(the in-progress ledger, the finance section, the leader scope, the observed-match set). Nothing else
changes. To go back: install the previous installer, open the save, and expect the reviews of seasons
played on the new build to lose those parts. Back up the save folder first.

## The IMMERSION25 open items, reconciled

| Item | State |
|---|---|
| Holdout calibration not rerun / not untouched | Done on new namespaces (A3) |
| `seal()`, loan-net, hook, wiring tests missing | Written; mutation-checked |
| Former-club reviews unreachable | Fixed (A1) |
| Legacy `meeting:<date>` key at commit | **Could not reproduce**: `recorded()` already honours it at offer and commit. Characterization tests added, which fail if the lookup is removed |
| Size limits: `capture`, `observe_match`, `record_report`, Development card, SeasonReviewView, rollover module, test files | `capture`, `observe_match`, `SeasonReviewView` extracted; `record_report` is 108 physical lines and is not flagged by `clippy::too_many_lines` (which does not count comments or blank lines); **open:** the Development card, `end_of_season/mod.rs` (two functions), `scouting.rs`, `end_of_season_tests.rs` (over 3 000 lines) |
| Known duplicates (normal draws, attribute order, kind lists, `to_value`) | Attribute order is a contract; the serde-name helper is shared; the two Box–Muller draws are **kept** (the calibration is frozen against one) |
| Native GUI never operated | Still not operated |

## Open findings

* **P1:** none known in what was built. The mission's unbuilt parts (C, D, E, G) block the stated goal and
  any release; nothing built blocks further work.
* **P2:** the unexplained intermittent `commands::world` failure; the duplicate journal reader and movement
  classifier; size-limit violations listed above; measured-detail inferred, not stored; competition filter
  by kind; the Analysis tab covers the manager's own club only and has no match navigation.
* **P3:** same-day sell and re-sign is not re-read; old reports' range and flag can disagree; ceiling-range
  bias near the ceiling; the sleep in the race test.
* **Public release:** remains unauthorised and unaddressed (licensing of the private engine, data rights).

## Owner checklist (native, not done here)

1. Back up the save folder. Open the Bayern save; open Season reviews, choose the former club and a season,
   confirm the leaders say how many matches they cover.
2. Finish a season; on the end-of-season screen confirm the review shows a finance section and, for a cup,
   the round reached.
3. Open Analysis; try each filter; confirm a match that was not measured says "not measured", not 0.
4. Open a retired player's profile; confirm a missing move list says so.
5. In Scouting, open a target scouted by two scouts; confirm a disputed potential is flagged alone.
6. Check light and dark, 960×640, and the French and German texts.

## For DYNAMICS27

Integration points, none implemented: the ledger already knows who played each match for the club (the
place to read squad cohesion without touching an engine); `InteractionRecord` is where a bounded sporting
effect of a talk would be recorded; the engines still read no morale.
