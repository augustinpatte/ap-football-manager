# CLOSURE21 — final confirmed defects and acceptance closure

> **Historical report.** Moved from `docs/APFM_CLOSURE21_FINAL_DEFECT_RESOLUTION.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Baseline `00c54182` (BALANCE19 + RELEASE20, accepted). Branch `apfm/main`. M12 stays pinned at `06d59fb1`. Evidence and tools: `~/apfm-scratch/closure21/`.


## 0. Verdicts

| # | Workstream | Verdict | In one line |
|---|---|---|---|
| A | Post-match report | **GO** | reproduced on a real managed M12 match (shots 1 v 3 shown, 11 v 16 recorded); the stored report is now the only source of recorded figures; red before green, mutation-checked |
| B | Historical presentation | **GO (presentation)** | made-up pasts of real clubs and managers are marked, classified from facts on creation and load, and never shown as results; outcomes proven identical to `00c54182` over two revision-11 seasons |
| C | Financial residual | **GO** | an optional AI free-agent signing or raise must be carried by the club's own books; matched five- and ten-season careers: fewer clubs in debt, no shortage, no loss of recruitment; observer untouched |
| D1 | Selling policy | **GO, one fix** | 36 matched runs: stances differ monotonically in listings, sales and price, never in squad quality; switching to very firm now takes the assistant's own surplus listings off |
| D2 | Free-agent knowledge | **GO (small)** | a free agent from the manager's own division is known; a genuine, unstaged free-agent signing happens at Osasuna in three seeds; 4 of 3,000 qualify |
| E | Balance experiment | **REJECTED, baseline kept** | the pre-registered candidate preserves the keeper and fixes LaLiga's dominance but fails G1/G2/G4/G8; evaluation seeds never run |
| F | Final acceptance | **GO for the owner's playtest** | every automated gate green at `512c350d`; five reviewers run, findings fixed or listed; native GUI **NOT VERIFIED** |
| G | Package | **GO (ad hoc)** | arm64 app and DMG built from `512c350d`, signature, bundle, pin and isolated launch audited; not notarised |
| – | Open defect found | **P1, not fixed** | a league-phase draw can be refused for a whole edition (2 of 6 guarded careers); see §C |

Overall: **CONDITIONAL GO for the owner's real playtest.** Conditions: native macOS GUI never operated (no display here), the open continental-draw refusal, and the limits listed in §H.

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

**Evidence (natural, not staged).** Revision-11 world, `balance19_freeagents`, Full delegation from 1 June, seeds 1–3: 4 of 3,000 free agents become known (they were 0); at Elche 2 of the 41 who would make the best eighteen, at Valencia 1 of the 15. At Osasuna the assistant offered a free agent on 1 June, he signed on 2 June (`FreeAgentSigning`, a Senior, rated 76, gain 1) in all three seeds and never before the rule (the commit message of `676f8df8` says Valencia; the club is Osasuna, `fm-c-1087`). It is a small effect by design (the pool is mostly foreign): the route works in ordinary progression, it does not fire often.

## C. Financial residual: a targeted safeguard

**Finding.** RELEASE20 showed the observer's remaining wage-rise counts were not a regression: the guard `SigningBooks::can_add_wage` asks for cash ≥ 0 and a bill inside the budget, and its income estimate counts the gate and the sponsor and *no other cost*, so a club whose staff, upkeep and facilities eat what the wage budget leaves still looks profitable. The decision-level books were recorded for the first time: `C10|…|decision|…` lines (observation only, read by no rule) carry the club's cash, bill, budget and the trailing recurring income and non-wage costs behind every discretionary signing and renewal raise.

**Evidence from the baseline (three revision-11 five-season careers, 32,945 discretionary decisions).** Optional free-agent signings and raises: 27,320 by clubs that stay in profit after the wage; 3,617 by clubs that would run a recurring loss that their cash carries (a season of it in hand); 1,201 signings + 512 raises by clubs that would run a loss they could not carry; 29 by clubs profitable before the wage and not after with too little cash; 36 signings with the cash already negative at the previous close (RELEASE20's crossing-zero case); 230 required (squad-floor) signings, exempt. Clubs that took such a decision in a season were later in debt in 60 of 493 club-seasons (12.2 %), against 44 of 3,064 (1.4 %) for the others — associated, not proven causal.

**Rule (reuses the existing affordability architecture).** `ai_finance_guard::ObservedBooks` reads each club's own cash journal once per pass: the 365 days of recurring income (gate, sponsor, campaign, prizes — `CashKind::is_recurring_income`) less staff, upkeep and facilities, per week, with the deals agreed and awaiting registration on the bill. A club that still earns what it pays after the new wage passes whatever its cash (a profitable club with little cash is not stopped); one that would run a loss needs `SAFETY_WEEKS` (a season) of that loss in cash, the test purchases already use; a club whose books are under 90 days old is not judged ("unknown" is not "loss"). Applied to a free-agent signing nobody required (`squad_floor::best_signing`) and to a renewal raise (the player is kept at his present wage, `ai_contracts::renew`). Untouched: the squad floor's required signings and its emergency exceptions, existing contracts, the scope-independent AI wage ceiling, the 20 % transfer-envelope ceiling, transfer purchases (already `can_carry`).

**Matched studies (identical seeds, baseline = the same tree without the guard, both with the observer).**

| career | seasons | clubs in debt at the end (all seasons) base → guard | observer breaches | free-agent signings | optional raises | squad / floor | verdict |
|---|---|---|---|---|---|---|---|
| Elche (revision 11) | 5 | 12 → 9 (11 14 17 16 12 → 11 13 13 11 9) | 11 → 9 | 2,828 → 2,814 | 5,339 → 5,287 | min group gk 3 def 5 mid 4 fwd 2 → gk 2 def 5 mid 5 fwd 2; floor top-ups 0 → 0 | PASS both |
| Ligue 3 club (revision 11) | 5 | 12 → 11 (8 13 17 17 12 → 8 12 14 13 11) | 16 → 14 | 2,730 → 2,780 | 5,492 → 5,295 | floor top-ups 1 → 1 | PASS both |
| Real Madrid (revision 11) | 5 | 11 → 6 | 10 → 7 | 2,767 → 2,802 | 5,379 → 5,311 | 0 → 0 | PASS both |
| Real Madrid (revision 11) | 10 | 2 → 1 (12 13 18 18 15 10 7 6 2 2 → 12 11 12 14 8 7 5 5 3 1) | 24 → 14 | 6,150 → 6,030 | 11,106 → 11,129 | 0 → 0 | PASS both |
| generated everything scope, seed 1 (the historical-collapse scenario) | 10 | 0 → 0 every season | 55 → 47 | 7,799 → 7,627 | 10,868 → 10,796 | 0 → 0 | PASS both |
| generated everything scope, seed 2 | 10 | 0 → 0 | 61 → 61 (guard never binds) | 7,691 → 7,691 | identical | identical | PASS both |

System cash within ±1.6 % of the baseline everywhere (Real Madrid ten seasons 51.6 → 51.1 bn); no registration overrun, no reload difference, no squad shortage (a floor top-up counts equal). The guard rejected no reasonable recruitment at scale: signings and raises move by a few per cent and mostly not downward. **Accepted.** The observer was not changed to produce this: its counters and rules are the baseline's; the breaches are fewer because fewer decisions break its rule. Tests: unit (a profitable club with little cash passes, a structural loser with little cash does not, a cash-rich loser passes, unreadable books pass), scenario on the real signing path (`squad_floor`; removing the guard makes the structural-loss test fail), and the required-signing exemption.

**Discovered defect (not caused by the guard; open, P1).** Two of the six guarded careers (Ligue 3 seed 3, season 5; Real Madrid seed 1, season 10) hit `be.error.leaguePhase.draw.searchExhausted` for one Champions League edition: the daily retry made 29–30 draws and none was accepted, so that edition was never played (the lifecycle rule `continental-editions-are-played` flags it; the next season draws normally). None of the six baseline careers did. Earlier missions (BALANCE11, BETA13) saw the same refusal. The draw depends on the field's associations, not on wages; the two trajectories differ from the baseline only because the guard changes who is where. Reproduce: `bin/c1_career10 l3_all5 fm24:fm-c-465 5 3 <dir> --delegated --everything` (deterministic). Not fixed here: it is the league-phase solver, a completed system, and the refusal is correctly recorded rather than silent.

## D1. Selling policy

Playtest16 delegated (Total authority) careers, revision 11, 365 days from the opening, **three seeds × three clubs × four stances = 36 matched runs** (elite Real Madrid, mid-table Elche, constrained Cannes of Ligue 3), only the stance differing (`~/apfm-scratch/closure21/d1/RESULT.txt`). Means over the three seeds:

| club | stance | listings | sales | listed sold: fee / value (n) | days listed → sold | sold, no same-group arrival ±45 d | final XI / best 18 | wage bill (open → end) |
|---|---|---|---|---|---|---|---|---|
| elite | flexible | 14.3 | 7.0 | 0.90 (15) | 17.9 | 3.7 | 90.30 / 88.63 | 4.46 → 4.75 M |
| | balanced | 8.7 | 6.0 | 0.90 (11) | 16.5 | 2.7 | 90.42 / 88.70 | 4.82 M |
| | firm | 7.3 | 5.0 | – (0) | – | 4.3 | 90.36 / 88.70 | 4.77 M |
| | very firm | 5.0 | 5.3 | 1.08 (9) | 14.0 | 3.0 | 90.52 / 88.83 | 4.80 M |
| mid | flexible | 8.3 | 12.7 | 0.88 (13) | 18.0 | 4.7 | 79.33 / 77.91 | 210 → 246 k |
| | balanced | 9.0 | 12.3 | 0.87 (14) | 18.3 | 5.3 | 79.51 / 77.94 | 250 k |
| | firm | 10.0 | 10.0 | 1.02 (1) | 2.0 | 1.3 | 79.48 / 78.02 | 264 k |
| | very firm | 4.0 | 5.0 | 1.08 (6) | 2.7 | 1.7 | 79.45 / 78.02 | 261 k |
| constrained | flexible | 2.0 | 1.3 | 0.80 (4) | 1.5 | 1.3 | 66.70 / 64.39 | 21.7 → 23.4 k |
| | balanced | 1.3 | 1.0 | 0.78 (3) | 1.3 | 1.0 | 66.61 / 64.33 | 23.4 k |
| | firm / very firm | 1.3 / 0.7 | 0 / 0 | – | – | 0 / 0 | 66.42 / 64.33 | 23.5 k |

The stances behave as designed and monotonically: a more flexible seller lists and sells more and sells at 0.80–0.90 of the club's reference value; a very firm one lists a third as many spares and, when it sells a listed player, gets about 1.08 of his value. Squad quality (XI and best 18), registered seniors, wage commitments and the minimum group depths do not differ between stances beyond noise in any club class; no stance emptied a position or overran registration (clubs over the 30-place limit: 0). At the constrained club firm and very firm sell nothing in a year (its two spares were not wanted at 112–120 % of value) without a visible cost in a year; the selling stance is a price and willingness policy, as documented. **No quota was invented and the policies are retained unchanged.** Limits: one year, three seeds, three clubs; "fee / value" is measured only for players the assistant listed (the firm stance's n is 1).

**Switching stance with listings out (Mission D1's specific question).** Demonstrated weakness: switching a flexible seller (three spares listed) to very firm left all three listed, because the stance only limited *new* listings (scenario 12d, red before green). The weekly review now delists a player the assistant listed as mere surplus once the stance does not list that reason; listings for the books, a funded side or a player leaving anyway stay, and the manager's own listings (never in the assistant's list) and a player the manager took off the list are untouched. `8493fa35`.

## E. Competitive balance — one limited experiment (rejected)

Criteria were frozen before any seed was run (`closure21/e/CRITERIA_E.md`, sha256 `5e7bb786…`): one candidate H1, separating team-quality amplification from the keeper's deviation from his own defensive unit — `conversion = 0.32·line + (shooter − D)/250 + (D − keeper)/150` with D the defending side's own `defensive_quality`, accuracy span 300 — scale-invariant, no pivot, no club or league logic; development seeds 801–820 (cells offset 800000), evaluation 901–920 reserved. The keeper criterion was re-derived: instead of "70 % of the baseline's lift" (the baseline was never shown right), K6a retention ≥ 90 % (H1 predicts ≈ 100 % by construction) and K6b a reported, non-gating comparison with a provisional football reference of about 0.10–0.25 goals conceded a match for the best keepers.

**Development result (20 seeds × 5 leagues, fresh seeds).** The baseline reproduces BALANCE19 on independent seeds (LaLiga champion 99.0 points, 40 % of seasons above 100, 4+ margins 12.5 %, 3.32 goals). H1 does what it was designed to: LaLiga champion 92.3 (5 % above 100), 4+ margins 7.6 %, the keeper lift is **preserved** (+0.33 points at +20 against the baseline's +0.29; goals conceded at +10: 0.19 against 0.21 a match, both inside the provisional reference — so the baseline's keeper was not over-valued, the old 64 % would have been fine too) and K1–K5 hold (gap 20: 2.54 points, home − away 0.38, 4+ margins 4.0 %, the stronger side at +10 loses 19.7 %). But **it fails the frozen league criteria**: goals 2.52 in the Premier League and 2.53 in Serie A (below 2.60: G1 passes in 3 of 5 leagues, needs 4), LaLiga draws 21.8 % (< 22 %) and 4+ margins 7.6 % (> 7.5 %), G8 in 3 of 5. Splitting the slopes removed too many goals: the keeper-deviation term has a non-zero mean offset that the uniform slope hid. By the pre-registered rule a candidate failing criteria is not eligible, there is no second round, **the evaluation seeds 901–920 were never run (still clean), and the shipped engine stays**. K7 (tactics) was not run on H1 (ineligible before it).

## F. Final acceptance (functional commit `512c350d`)

Gates at the final functional commit (`~/apfm-scratch/closure21/gates/`; the working tree held only this report as untracked):

| gate | result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | clean, both |
| Rust default workspace, `--no-fail-fast` | **6,180 passed, 0 failed**, 170 ignored |
| Rust MCP workspace | **6,268 passed, 0 failed**, 170 ignored |
| source-backed FM24 suites (`-p fm24-adapter -- --ignored`, scratch copy of the revision-11 `world.db`) | **16 passed** (2 + 10 + 1 + 3) |
| genuine replay: regenerated from the pinned engine (`export_a_real_replay_for_the_viewer_validation`, 77 MB) and `src/components/match` run against it (`APFM_REAL_REPLAY`) | **49 files, 468 passed** |
| frontend `npm test` | **422 files, 3,733 passed**, 10 skipped (2 files skipped) |
| `npm run build` (tsc + vite), `lint`, `format:check`, `knip` | all clean (lint reports 6 infos, all `useSemanticElements` on existing roles plus the new `role="group"`) |
| i18n: `vitest run src/i18n` | 10 files, 37 passed; `npm run audit:i18n` (advisory) exit 0 |
| all 12 locales | the four new keys (`match.afterExtraTime`, `match.statNotRecorded`, `match.redCards`, `teamProfile.earlierSeasonsNotRecorded`) exist in every locale with real translations; `localeCoverage` and `frontendKeyCoverage` pass |
| page layout (`scripts/page-layout-check.mjs`, headless Chrome on the page harness) | **16 of 16** |
| wider matrix (every harness page × light/dark × en/fr/de × 1280×800 and the 960×640 minimum; `visual/layout_matrix.mjs`, not committed) | **240 of 240** |

The Rust test binary of one ignored test was truncated when the disk filled mid-gate (see §H); it was rebuilt and its test, the replay export and the frontend gates that depend on it were re-run to green. The Rust default/MCP/FM24 results above were obtained before that and are unaffected.

**Reviewers (all five, on the A–D diff; fixes are in `c55dc7b2` and `512c350d`).**
* `i18n-auditor`: no blocking finding; fixed the one casing inconsistency (Italian red cards); its dash-only observation went to accessibility.
* `ui-accessibility-reviewer` (mandatory): the dash with a `title` was not reliably announced → `NotRecorded` (aria-hidden dash plus screen-reader text) used in the post-match rows, the managers directory and a vacancy's last season; the "not recorded" goal-source note uses role tokens. Left: the stat group does not name home and away to a screen reader (pre-existing structure), the new sections use static ids, legacy raw-palette classes in the surrounding files (not in a finished folder), `afterExtraTime` is inferred from `total_minutes > 100` (the league phase uses `> 90`: two thresholds for one fact, a backend flag would be better).
* `ofm-architecture-reviewer`: no crate-boundary violation, no simulation read of `origin`, no migration needed; fixed made-up rivalries stamped `Recorded`, the user's manager mirror classified as an AI manager (and a restarted career starting `Unverified`), the insert-only retired-managers archive forcing a resave at every load, helper visibility. Left: `origin` on awards and rivalries is classified but read by no screen; a career begun from a historical snapshot classifies on its start year; `load_game` and `PostMatchScreen` exceed the size ceilings (pre-existing, a few lines added); `historyProvenance.ts` mirrors `presents_as_fact` by hand (fail-closed, no parity test).
* `ofm-test-reviewer`: ran 11 mutations (killed 10; `ManagerTab`'s filter survived → test added); added the club-history filter test, the goal-source positive control, the reload test's marks. Left (P3): the Rust report test is characterisation (the backend was right), the committed fixture has no drift check against the Rust exporter, three Rust tests promise a little more than they assert.
* `ofm-dedup-reviewer`: took the live-match panel onto the one counting rule, `CashKind::is_recurring_income`/`…_non_wage_cost`, one `PLAYED_OUT_PHASES`, `projection_season`, `ListingTerms::lists`. Left: `NotRecorded` and three older dash components with their own keys; the budget review and the transfer envelope keep their own, deliberately different, income definitions; `is_real_club` is a twin of `is_imported_person`.

**Backend command journey.** Real backend operations (no window, no IPC), all in the green workspace runs above: `application::playable_journey` (squad and tactic choices, advancing the calendar, playing the user's match through the interactive engine, a bid, the assistant's proposals, save, reload, play on), the new managed-match report test (play to full time, finalise, save, fresh reader), and twelve delegated careers (six baseline, six guarded) through the production day with a save to SQLite, a complete discard and a reload at every season end (career creation, Total delegation, registration capacity, academy promotion, recruitment, rollover; every reload identical). **Mocked browser operations**: the frontend integration tests of §A drive the real page and the real post-match screen with a stand-in Tauri bridge and a stand-in interactive screen; they are evidence about the page, not about writes. **Not driven:** the click-through, a 2D match with a person's pause, substitution and tactical change, the post-match page on a real display. **Native macOS acceptance: NOT VERIFIED — owner playtest required.**

## G. Package and handover

Built from `512c350d` (tree clean apart from this report), engine `apfm-match-lab` `06d59fb17a69223f52f71f04fa9e4324321fc4a3` from the pinned git revision (`Cargo.toml`, `Cargo.lock` identical to the baseline), recipe as RELEASE20 §12 with `CARGO_TARGET_DIR=~/apfm-scratch/closure21/build-target` and path remapping:

| | |
|---|---|
| App | `~/apfm-scratch/closure21/release/stage/AP Football Manager.app` (33.6 MB), arm64 only; executable SHA-256 `1fdd4e9dbb46e25d965c0111c9facb28ab1e0aeef5a9af9647e8fb6a3b8ac41e`; per-file list `release/app_files.sha256` |
| DMG | `~/apfm-scratch/closure21/release/AP Football Manager_0.3.0_aarch64_closure21.dmg`, 17,818,823 bytes, UDZO, `hdiutil verify`: **checksum VALID**, SHA-256 `d9350427a49a7cf8a605dab533371b4aa748d04d2fcb30d72d72dd5861188643` |
| Signature | ad hoc: `codesign --verify --deep --strict` valid; `Identifier=com.apfootballmanager.app`, `Signature=adhoc`, `TeamIdentifier=not set`. **Not notarised, not Gatekeeper-approved, not published.** |
| Contents | six files: `Info.plist`, the executable, `_CodeSignature/CodeResources`, `icon.icns`, `data/default_names.json`, `data/default_nations.json`. No `.db`, `.fm`, `.sqlite`, world JSON, save or history file |
| Audit of the executable | 0 strings with the build machine's home path, the owner's name or e-mail, or `/build/`; 0 imported club ids (`fm-c-<n>`); no credential pattern (the words "secret" or "password" occur only inside dependency and engine text) |
| Dependency pin | `apfm-match-lab` rev `06d59fb1…` in `ofm_core/Cargo.toml` and `Cargo.lock`; `git diff 00c54182 -- Cargo.lock Cargo.toml` is empty |
| Isolated launch | `scripts/gui-validation/run-isolated.sh --smoke 25 --world-db <scratch copy>`: exit 0; the game wrote only into its sandbox, no protected folder changed, `world.db` byte-identical (`36b6908c…`) |
| World | no schema or data-model change that needs installing: `fm24-adapter` is byte-identical to `00c54182`, the world stays **revision 11** (SHA-256 `fb3204e7…`), its source suites pass; the new `origin` fields default on load, so every older save opens and is classified |
| Rollback references | the RELEASE20 artefacts (`~/apfm-scratch/release20/release/`) and REALISM18's DMG are untouched |
| Owner's data | no save, installed world or `world.db` of the owner was opened or changed: every study used scratch copies |

**Owner procedure.** Start a **new** career to see the corrected report and the club histories: an existing save opens and is classified on load, but its already-played matches keep their stored reports (which are right) and its generated pasts are shown only where they are provably a fictional world's. To compare, the RELEASE20 DMG is the rollback.

## H. Remaining limitations and rejected variants

* **Rejected:** H1, the split-slope balance candidate (§E); no financial variant was rejected because only one was built, from decision-level data. Considered and dropped: reading the whole trailing journal every day in the harness (several times slower; made incremental); a `Known` tier for every scouted-region player (would hand the user free agents the AI can also see).
* **Open P1:** the league-phase draw refusal (§C), 2 of 6 guarded careers, none of 6 baselines; deterministic reproduction given.
* **Not run:** native GUI; a browser journey through the Tauri command layer; K7 tactics on H1; D1 beyond one year, three seeds, three clubs (firm's fee/value has n = 1); free-agent knowledge on more than the four clubs studied; the owner's actual save was not opened.
* **Disk.** The volume filled during the final gates (several build targets and long-career saves of this mission). Only this mission's own scratch build caches and saves were deleted (`base-target`, `orig-target`, `e-target`, probe saves, the per-run `*-saves` of the careers, and `src-tauri/target/debug` after the gates); nothing of the owner's and nothing of earlier missions. The one corrupted test binary was rebuilt.
* Page-harness fixture regenerated (`fixture:pages`) so it carries record origins.

## I. Commits (all on `apfm/main`, from `00c54182`)

| commit | what |
|---|---|
| `775256fa` | A: the post-match report reads the stored match record |
| `c4fd659f` | B: records of the past carry an origin |
| `676f8df8` | D2: a free agent from the manager's division is known |
| `0ab44730` | harness: decision-level books of every discretionary AI wage decision |
| `8493fa35` | D1: a stance that does not list spares takes the assistant's own listings off |
| `c55dc7b2` | reviewers' findings: `NotRecorded`, rivalry and user-record classification, archive resave, tests |
| `cbd02644` | harness: incremental trailing books (observation only) |
| `53afc1c9` | C: an optional free-agent signing or raise must be carried by the club's own books |
| `512c350d` | **final functional commit**: reviewers' dedup findings, regenerated page-harness fixture |
| (this report) | docs only |

## J. Evidence and tools

`~/apfm-scratch/closure21/`: `c/{base,base2,cand}` (career logs: matched C studies, `COMPARE_*.txt`, `DECISIONS_base.txt`), `d1/` (36 runs, `RESULT.txt`), `e/` (criteria, development data), `b_iso/` (A+B against `00c54182`), `gates/`, `visual/`, `release/`, `tools/` (`decisions.py`, `compare_c.py`, `analyse_d1.py`), `bin/` (the study binaries by name).
