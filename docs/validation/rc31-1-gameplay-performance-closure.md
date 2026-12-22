# RC31.1: gameplay and performance closure

> **Closing pass (2026-12-22).** The first version of this report left the native rows, four test gaps and the market-study
> accounting open. They are now closed or explicitly failed in **section 10**, which supersedes any "NOT RUN" or "known gap" it
> contradicts in sections 2 to 9 (those are kept as written so the history is readable). Final runtime source `fecad793`, installer
> release-L.

Written for: the owner, who plays the game next, and whoever has to decide whether to hand it to anyone else.

Branch `audit/rc31-1-gameplay-performance`, from `4da0e6318ac751ee7c30606190f39404d0d53240` (RC31). No merge, no tag, no push of
this branch, no change to the private engine (pin `e950fd95548f3ffdf699891dbdc15f6b8c62d223` unchanged), save schema v081
unchanged. Release-J and release-H were not touched.

Every criterion below carries one of **PASS / FAIL / BLOCKED / NOT RUN**. A criterion that was not run is not described as
passing. Study evidence (measured on a harness) is kept apart from code facts (read in the source).

## 0. Verdicts

| | Verdict | Why, in one paragraph |
|---|---|---|
| **Personal playtest (closing pass, section 10)** | **GO** for the owner's own play; **NOT** public | Every required native row was run on the packaged application (40 hands-on matches in all four modes, managed half-time save and resume, schedule replay opens, rejected offer, accepted fee-paying transfer and its registration, job switch, CSV, both owner copies, a real interrupted fast-forward, release-J opening K and L careers). One row is only partly proven (the replay's playback progression cannot be observed through the accessibility tree) and three P2/P3 findings are open; none loses data or blocks play. Public distribution is unchanged: **NOT READY**. |
| **Owner serious-play GO (as written before the closing pass)** | **CONDITIONAL, not the GO the brief asks for** | The two behaviour defects that were real are fixed with red/green tests (the assistant's fresh-signing rule, the Auto-Save "Saved" report), one measured hotspot is removed (the one-day command is about a quarter faster, same bytes), and a long run now says when a checkpoint failed. But the brief's own condition for a GO is that *all core native rows are complete*; they are **NOT RUN** (section 8): no 60 to 90 minute native session, no 20 matches, no Dock-quit test, no UX step counts, no memory session were done on the final executable. Nothing found is a known normal-use P0/P1, but "nothing found" is not "looked". |
| **Public distribution** | **NOT READY** (unchanged) | Ad-hoc signed only, no notarisation; remote CI has no `APFM_ENGINE_READ_TOKEN`; no visual acceptance (Screen Recording declined, not requested again); open RustSec advisories (section 7). Separate verdict, as the brief says. |

What a player gets from this mission:

1. **The assistant can still sell a fresh signing, but only for a reason, and never alone.** A club in the red (or over its wage
   budget) that has a below-fee offer for a player it signed within 180 days now gets a proposal to the manager that names the
   price paid; a healthy club still refuses the flip (the Real Madrid keeper 45.5 M to 35 M case stays closed). A signing dated in the future no longer counts as "recent".
2. **Auto-Save's "Saved" is true.** The screen is told *which* state the file holds and shows "Saved" only if that covers what is on
   screen; a save for another career, or older than a later change, is dropped; the 2-second flash has one timer, cleared on a career switch and on unmount.
3. **A long run says so when a checkpoint fails** (once, not every 30 seconds), says when it recovers, and the recap withdraws
   "saved automatically" if a later save fails.
4. **The one-day screen command is about 26 % faster** (30 % on a mature career) on identical bytes.

## 1. Provenance

| item | value |
|---|---|
| Baseline | `4da0e6318ac751ee7c30606190f39404d0d53240` (`audit/rc31-gameplay-quality`); runtime 6748a221; release-J sha256 `eba88777845d12d755027dbf1b1700cd0081d6991fd54c0fe5fa3a680b4b1ebd` (kept) |
| Candidate runtime SHA | `477a379b698a7ba0e15b164506fa58a653d0563d` (every later commit is documentation only) |
| Engine pin | `e950fd95548f3ffdf699891dbdc15f6b8c62d223`, unchanged, no engine push |
| World for studies | FM24 rev 11 `apfm-fm24-2026.json` (sha256 `fb3204e7c27db03312a5ce059d2b4be5830bb71b04b54a3ff29e10d29f73e354`), read from scratch, byte-identical copy of `world.db`; originals not touched. Generated 440-club world for the performance study |
| Hardware | Apple M4, 16 GB, macOS 27; rustc 1.95.0 |
| Commits | `c27dc145` delegation + study switch; `7c7c1e3f` save/Auto-Save; `c931c11e` typed responses; `9ee0bf1f` width study; `d8a3578b`, `b90263a0`, `c041467c`, `477a379b` tests, reviewer findings |

## 2. Lane A: recruitment

### A1: the opening "floor breaches" were not clubs (PASS: diagnosis; NOT DELIVERED: any recruitment behaviour change, because there is no defect to change)

RC31 reported 544 "new floor breaches" in each first season and 243 of 309 AI clubs blocked in round one by 1,056 loaned-out
seniors. New read-only diagnosis (`season-harness/tests/rc311_opening_floor_diagnosis.rs`, rev-11 world, seeds 1, 2, 3, a whole
first season, release; log `a1_diagnosis.log`):

| measure | seed 1 | seed 2 | seed 3 |
|---|---|---|---|
| AI clubs | 309 | 309 | 309 |
| AI clubs below the squad floor on the first day | **0** | **0** | **0** |
| AI clubs that ever fell below the floor in season one (club-days) | **0 (0)** | **0 (0)** | **0 (0)** |
| AI clubs unable to put out eleven with a keeper, any day | 0 | 0 | 0 |
| clubs below the floor on day 60 (end of the first window) | 0 | 0 | 0 |
| team ids carrying seniors that are **not clubs of the world** | 544 | 544 | 544 |
| of those, below the floor (they carry 1,068 seniors in all) | **544** | **544** | **544** |

The "544 breaches" are **544 borrowing teams outside the world** (the FM24 import lends players to clubs the world does not
contain) being measured as if they were AI clubs by the RC31 volume study. It is a **diagnostic-only floor**, one of the four classes the
brief names. No AI club ever lacks fieldable depth, so the avoidable-deficit-days baseline is zero and the
"reduce avoidable deficient club-days by 30 %" target is vacuous (0 to 0). Consistent with the RC31 rejected-horizon study: freeing the
reserved places doubled turnover with no best-18 gain, because the clubs that were "blocked" were not deficient.

Not built, deliberately: a coordinated recall/replacement plan. With zero deficient clubs there is no plan to prove it better than doing
nothing, and the brief forbids volume for its own sake. The 30 cap, every reservation and the rejected exchange are untouched.
**Not run:** the per-club distribution of *blocked purchase attempts* (the earlier RC31 funnel stands as the only measure of that).

### A1 study switch (PASS)

`set_return_hold_horizon_days` (a mutable global behind a public setter, default off, candidate rejected) is **removed** from
`ofm_core::transfers`; `places_reserved_by` has one policy for every route (AI purchase, free agent, global market, academy
promotion, loan, owner/delegated/manual). The only caller was the volume study, which lost its `APFM_RETURN_HOLD_HORIZON` option; the
rejected candidate is reproducible from `4da0e631`. Existing registration, room-making, reload and delegation suites pass.

### A2: the fresh-signing rule (PASS: code and tests; NOT RUN: paired acceptance)

Source facts (read): `paid_for_recently` accepted a negative age (`<= 180` only); `judge` refused every sub-fee offer before looking at
the club's books; `may_list` blocked a listing on estimated market value alone.

Changes: `delegation_offers.rs`, `delegation_listing.rs`.

* A signing is evidence only if its date is readable and **0 to 180 days old** (the 180th day is protected, the 181st is not). A
  future date or an unreadable one protects nobody; no fee is invented for a movement without one.
* `blocks_loss_making_resale(game, team, player, price)` = (recent signing, price below fee) **and not** a `financial_emergency`
  (cash below zero, or wage bill over the wage budget: the test `sale_leave` already used). Speculative churn is refused as before.
* In an emergency the offer is judged on its merits (derisory, starter, unreplaced still refuse), and a sale *below* the recent fee is
  **never made on the assistant's authority, whatever was delegated**: Total is downgraded to a proposal that names the price paid
  (new reason `delegation.reason.saleBelowFee`, 12 locales; `paid` formatted as money). A manager with no delegation is unaffected.

Tests (`delegation_recent_signing_tests`, 12): future date, no recorded fee, the 0/179/180/181 boundary, bad flip refused (healthy
books), forced sale goes to the manager with the price in the proposal, derisory offer still refused in an emergency (asserts the reason),
wage-bill emergency, listing allowed in the red, old signing, other club's signing. Red controls: with the old files the future-date and
forced-sale tests fail; with `financial_emergency` cut to the cash half the wage-bill test fails; without `checkpoint_failing = false` the
fail-recover-fail test fails (section 5).

**NOT RUN:** the three-seed paired study of Real Madrid / Burnley / a developing / a constrained club / all AI clubs by authority and
stance, and the 64 % versus 55 % cross-border decomposition by country, distance and league. Reason: a paired baseline needs a second
full release build and a day of studies; the unit-level red/green proof above is what exists. The historical market test
(`the_market_reaches_its_historical_targets`) is unchanged and still `#[ignore]`d.

## 3. Lane B: width (study PASS; fix NOT SHIPPED, residual P2 proved)

**Control path (code facts).** Width is stored in `TacticsPhaseSettings`, and the five-zone engine reads it in
`tactics_cross_probability` (0.45 / 0.60 / 0.72) and `tactics_width_versus_shape` (0.93 / 0.95 on the defender's rating for Wide against
Compact / Normal, 1.08 for Narrow); the managed engine's adapter maps it to 25/50/75 and the adapter's tests assert it. Neutral identity:
an explicit Normal and the default give identical matches (`explicit_normal_width_is_identical_to_the_default`, 200 matches, passes).
No control is ignored.

**Frozen design** (thresholds written in the test header before any run): width Narrow / Normal / Wide x opposition (neutral, compact,
wide-attack) x strength (equal, +6, -6) = 27 cells, 4,000 matches per cell, seeds paired across widths, home and away alternating;
iteration set seed 1, untouched holdout seed 2. "Dominated" = same sign with a 95 % interval excluding zero in all nine cells;
practical effect 0.05 points a match. Unavailable: wide progression and wide-player quality have **no engine input** (a flank is resolved
with a "Forward" and a "Defender" snapshot); printed `n/a`, not zero.

| mean points effect against Normal over the 9 cells (se) | iteration (seed 1) | holdout (seed 2) |
|---|---|---|
| Narrow | **+0.029** (0.008); cells -0.03 to +0.09 | **+0.037** (0.008); 9 of 9 cells positive, +0.01 to +0.06 |
| Wide | **-0.060** (0.007); 9 of 9 negative, -0.03 to -0.09 | **-0.041** (0.007); 8 of 9 negative |
| crosses a match | Narrow -3.0, Wide +2.5 | the same |
| shots a match | Narrow +0.2, Wide -0.3 | the same |

Per cell the standard error is 0.03, so the strict "dominated in all nine cells" test is **not met** (no cell-wise exploit), but the
pooled effect is 4 to 8 standard errors and Wide is below Normal in 17 of 18 cells. Wide does a little better against Compact (the shape
matchup exists: about +0.02 to +0.03) but never beats Normal in any context.

**Contrast scenarios** (equal sides, 4,000 matches, both seeds): the subject wins the air (forwards aerial 80 against defenders 60) or
loses it (the reverse). Wide against Normal: wins the air -0.028 / -0.031, loses it -0.062 / -0.091; the gap is +0.034 +- 0.032 and
+0.060 +- 0.032. So the dial *is* context-dependent (aerial duels), but even a 20-point aerial advantage does not make Wide pay.

**Mechanism (code fact, `engine/resolution.rs::resolve_attacking_third`).** After a won duel the ball either goes straight to the box,
where the next action is a shot (certain), or, with probability `cross_probability`, is crossed: a shot only if an aerial duel is won
(about one half at equal ratings), otherwise possession is lost. A cross is a coin flip in place of a certain shot, so more width
means fewer shots, and the compensation (0.93 / 0.95) acts on a different step. That is an implementation asymmetry, and it is why
Narrow >= Normal >= Wide.

**Why nothing was changed.** The honest fix restructures the route (decide wide or central before the duel; let the central route face
the block's shape and the cross route face the flank), which changes the random stream and the scoring of **Normal** too, so it needs a
full recalibration of the five-zone goal rate. A bonus keyed to width would be the arbitrary PPG injection the brief forbids. The
effect is 1 to 2 points a season. Left as **P2 with the mechanism and the design**, not fixed. Not run: shots-by-zone, passing and loss
by zone (no such event in the engine), the managed engine (private, one second a match), substitution/half-time re-application of width
(adapter tests cover the mapping; no new test).

## 4. Lane C: performance (PARTIAL: one hotspot removed and measured; protocol work NOT BUILT)

Instrumented (`commands::perf_baseline`, shipped 440-club world, release): per ordinary day, `process_day` 143 ms, the screen's copy
(`ui_clone`) 5 ms, the game encoded directly 20 ms, **the game turned into a JSON value 53 ms plus that value encoded 26 ms**. The
one-day command (`advance_one_day`) and `skip_to_match_day` / `advance_to_next_event` built `serde_json::json!({"game": ..})`, a second copy
of 28 MB. Fixed: they return a typed `DayResponse` with exactly the same keys (a test pins the key set and literal values; the `*_internal`
Value forms remain for tests only).

Paired and alternating on identical states, 15 repetitions after the first, command plus encoding, release, same machine:

| world | before (JSON value) median / p95 | after (typed) median / p95 | change | bytes |
|---|---|---|---|---|
| early career, 28.4 MB | 207.8 / 214.3 ms | **153.1 / 155.5 ms** | **-26.3 %** | 28,444,579 = 28,444,579 |
| three seasons played, 35.6 MB | 227.2 / 238.8 ms | **158.0 / 162.0 ms** | **-30.5 %** | 35,620,753 = 35,620,753 |

Scope of the claim: Rust-side command plus encoding on one generated world. Not measured: the webview (receive, parse, store, render);
a node parse of the 28 MB payload takes about 48 ms, so the webview is not the dominant share, but the real native end-to-end figure
is **NOT MEASURED**. The "20 % end-to-end" target is therefore *met on the measured path and unproven natively*.

**Not delivered:** payload reduction (50 %) because transport was not shown to dominate (parse about 48 ms against a 143 ms day); a compact
progress / delta protocol (a rewrite with base revision and resync, disproportionate once the largest measured waste was removed);
three 30-day runs per world, the save/load/fast-forward no-regression repeat (those paths are untouched; the figures above are
RC31's), the autosave cancel-latency test, and the 60 to 90 minute memory session. **NOT RUN.** `process_day` itself (143 ms) is the next
cost and was not touched.

## 5. Lane D: save and interaction (PASS in code and tests; native rows NOT RUN)

| defect (source) | change | proof |
|---|---|---|
| `onAutoSaved` discarded the stamp; Dashboard flashed on any event; two timers could overlap | the event carries a typed `SavedStamp`; `fileHoldsShown(shown, stamp)` (same career, screen revision not past the file's); `useSaveFlash` owns one timer, cleared on a career switch and on unmount | `useAutoSaveSaved.test` (6: covers, older, other career, event before the answer, no career, unmount), `useSaveFlash.test` (4); mutation checks by the test reviewer: 8 of 8 one-line mutations killed |
| `after_completed_day` checked eligibility before taking the save manager and the gate | `persist_active_game_if_due` re-checks the career token and "a day is unsaved" **under the gate**; `None` writes nothing and acknowledges nothing | two tests: a manual save lands first (no second write), a replaced career (no write) |
| checkpoint failures only logged | `CheckpointOutcome` reported as it happens: every landed write, a failure only when the previous one had not failed, a recovery as a save | failure x10 attempts = 1 report; fail then recover (file ends at a later date, fresh reader); fail, recover, fail again = 2 failures |
| recap could say "saved automatically" after a later failure | the recap clears the claim on an Auto-Save failure | `withdraws the claim when a later automatic save fails` |

Preserved: lock order (save manager, then the gate), the five barrier tests (`commands::save_lock_order_tests` pass), the manual-save
dirty-revision protocol.

**Known gaps (P3), all closed in section 10.1 to 10.3:** `after_completed_day`'s call of the new boundary function is not proven by a seam test (reverting it keeps the
other autosave tests green); the Dashboard wiring of the flash and the `onAutoSaved` payload guard have no test; the `app.emit` adapter
in `commands/fast_forward.rs` is untested. **NOT RUN:** a safely slowed isolated mid-run termination, a real Dock Quit (still bypasses the
unsaved guard, as in RC31), normal half-time save/quit/resume natively, job switch, CSV save.

**UX lane (the two routes, step counts): NOT RUN.** No redundant step was removed and no reduction is claimed. No baseline or final
native step count exists.

## 6. Independent review

`ofm-architecture-reviewer` (read-only) on the whole diff: two reachable findings, both fixed in `c041467c` (the `paid` parameter shown
as a bare number in the new proposal; the recap's latch surviving a later failed save), none on lock order, the wire shape, or the
removed switch. `ofm-test-reviewer`: frontend mutation-checked (8 of 8 killed); the Rust tests were read, not run, by the reviewer; I then
ran them and added its requests (wage-budget emergency, failure after recovery, derisory reason, literal oracles in the wire test) and
killed two mutations of my own (`477a379b`). `i18n-auditor` and `ui-accessibility-reviewer` were **not run**; the locale gates (below)
and the lint pass.

## 7. Gates

| gate | status | evidence |
|---|---|---|
| `cargo fmt --all -- --check` | PASS (final) | |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | PASS (final) | |
| Rust workspace tests, locked | **PASS on the final runtime source** (head `1675e510`, which differs from `477a379b` by documentation only): default 6,848 passed, 0 failed, 186 ignored; `--features mcp` 6,914 passed, 0 failed, 186 ignored. An earlier run at `9ee0bf1f` had one failure, `finance_journal` (my new test file lacked `#![cfg(test)]`), fixed in `b90263a0`. The ignored tests are the existing long studies, the source-backed FM24 tests (run separately below) and the MCP end-to-end tests that need a built MCP binary; none was newly ignored | `rust_gates.log`, `rust_gates_final.log` |
| locale gates `vitest run src/i18n` | PASS (37) | |
| full frontend suite | PASS: 465 files, 4,063 tests, 12 skipped, 2 files skipped | |
| `npm run build`, `format:check`, `lint` (6 infos, no errors), `knip`, `check:docs` | PASS | |
| layout gate (`page-layout-check`, real answers, real extra-time replay from the pinned engine) | **PASS 144 of 144** | `layout_gate.log` |
| real-replay gate (`gate:real-replay`, extra time and penalties) | PASS | |
| FM24 source gates (real world JSON plus a byte-identical copy of the database): env-gated `fm24-adapter` and `season-harness` suites | **PASS** (exit 0) | `gate_fm24_rc311.log` |
| FM24 explicitly ignored tests: `fm24_reload`, `integration5_europe`, `opening_registration`, `foreign_calendar`, `data2_named_players`, `real_world_hierarchy`, `realism3_value_scale` | **PASS** | same |
| FM24 `fm24_global_market`, 3 of 4 tests | PASS | same |
| **`the_market_reaches_its_historical_targets`** (the historical diagnostic, run separately and left unchanged) | **FAIL, identical to the baseline**: 175 of 272 permanent transfers cross a border (64 %) against the 55 % bar; the 272 total and the 175 are exactly RC31's figures for seed 7, so the candidate did not move the market on that seed. The decomposition by country, distance, league and finances was **NOT RUN**; no quota was introduced and 55 % is not claimed to be real-world truth | same |
| remote CI | **BLOCKED** (no engine token; not requested again) | |
| `cargo audit`: libsqlite3-sys (RUSTSEC-2026-0459, SQLite files the user chooses), rmcp x2 (MCP feature only) | **open, unchanged.** Not patched: the fix is a `rusqlite` major-version step across the save layer, and none is reachable from normal play; distribution risk retained | |

## 8. What was not done (so nobody reads a pass into it)

NOT RUN: paired A3 acceptance; cross-border decomposition; native 60 to 90 minute session with 20 matches, classic/managed/delegated,
scheduled replay, extra-time tie, half-time save and reopen, accepted-fee transfer and registration, job switch, owner copies, rollback J
opens a candidate career; Dock Quit and mid-run termination; native UX step counts; native performance and memory comparison against J;
adversarial/mutation checks beyond those named. BLOCKED: remote CI, visual acceptance.

## 9. Artifact and the native smoke that was done

| item | value |
|---|---|
| Final artifact | `<scratch>/rc311/release-K/AP-Football-Manager_0.3.0_arm64.dmg`, sha256 `f7f852f5c285401cc95170dccfde57d49f8dd5520906d0777e7bf14a883491a8`, 19,073,836 bytes, arm64, ad-hoc signed (`codesign --verify --deep --strict` ok), `hdiutil verify` valid |
| Built from | a clean worktree of `477a379b698a7ba0e15b164506fa58a653d0563d` (build tree status empty), `--locked` dependencies, path-remapped |
| Running executable | `.../release-K/stage/AP Football Manager.app/Contents/MacOS/openfootmanager`, sha256 `81004b70f5d00d702f379a773a56ac5063d4a98f1539eb54b7efa9196a247ddc`; the window title reads `v0.3.0-nightly · 477a379` |
| Rollback | release-J (sha256 in section 1) and release-H, untouched; **rollback J opening a v081 career made by K: NOT RUN** (the save schema did not change, which is the only argument for it) |

Native smoke on that exact executable, isolated data root, accessibility control only (**no screenshots, no visual claim**): new
generated-world career (Brussels FC); four days played with the CONTINUE button, the recap showed "Saved automatically" and **the
save file's date equalled the screen's date after every day** (2026-06-01 to 2026-06-05); process killed with SIGKILL (the closest the
driver gets to a Dock Quit: *not* a mid-run fast-forward and *not* the Dock itself); the file passed `pragma integrity_check`, held
2026-06-05, the application reopened, listed the career, loaded it on 5 June and played on to 6 June, with the file at 6 June again.
That is the whole native evidence of this mission; everything else in section 8 is NOT RUN.

## 10. Closing pass: what was done, with evidence

Scope: the brief for this pass was acceptance only (no new development, no engine recalibration, no market rewrite, no sync protocol).
Starting point `477a379b` (runtime) and `c6a359a4` (report); two commits added: `f9d71cc1` (study accounting) and `fecad793` (tests, and two
behaviour-neutral seams in runtime files, section 10.2). Native work was done on the **actual release-K app** for everything in 10.4 to 10.6,
then, because runtime files changed, release-L was built and the impacted rows were repeated on it (10.7).

### 10.1 Recruitment study accounting (PASS)

`season-harness/tests/measure_ai_market_volume.rs::floor_met_by_club` took its club list from the team ids on player rows. Two faults: a
borrowing team the FM24 import lends players to (not a club of the world) counted as an AI club, and an AI club with no senior at all would
never appear. It now takes the population from `game.teams` (the existing `Volume::ai_clubs`), starting every AI club at zero.

| regression (not `#[ignore]`d, runs in the normal suite) | proves |
|---|---|
| `a_borrowing_team_outside_the_world_is_not_an_ai_club` | seniors on `borrower` never create an entry; the user's club is not an AI club |
| `an_ai_club_with_no_senior_is_below_the_floor` | a real AI club with zero eligible seniors is present and below the floor |
| `a_club_with_the_exact_floor_squad_meets_it_and_one_fewer_in_a_group_does_not` | the boundary (2/5/5/3) is exact |

Red control: with the old accounting restored, the first two fail (the third passes, as it should: it tests the rule, not the population).

Corrected historical study (FM24 rev-11 world, byte-identical, seeds 1, 2, 3, first season, release,
`<scratch>/rc312/evidence/a1_corrected_study.log`):

| seed | "new floor breaches" (was 544) | club-days over the 30 limit | duplicate same-day permanent transfers | invariant violations | top-18 mean, open / before rollover |
|---|---|---|---|---|---|
| 1 | **0** | 0 | 0 | 0 | 72.375 / 73.074 |
| 2 | **0** | 0 | 0 | 0 | 72.375 / 73.080 |
| 3 | **0** | 0 | 0 | 0 | 72.376 / 73.069 |

This matches the independent diagnosis in section 2 (0 AI clubs ever below the floor). Recruitment was **not** redesigned. The RC31 report
(`rc31-gameplay-quality-and-experience.md`) still prints the 544 figure; it is a historical statement and is corrected here, not rewritten.

### 10.2 The four test gaps (PASS)

| gap | change | test | red control |
|---|---|---|---|
| autosave boundary called by the production path | `after_completed_day` now delegates to `after_completed_day_checked_by(.., &dyn Fn())`; production passes a no-op, a test runs an overtaking operation after the cheap checks and before the save manager is taken | `the_production_path_writes_nothing_when_a_manual_save_overtakes_it`; `the_production_path_writes_nothing_when_the_career_is_replaced_under_it` (stale revision and career replacement) | the call replaced by the unconditional write: **both fail** |
| fast-forward `app.emit` adapter | `checkpoint_event(outcome) -> (event, payload)` is the only place an outcome becomes an event; the closure only calls `app.emit` | `a_saved_checkpoint_is_announced_with_the_stamp_the_screen_reads` (literal `{"career_token":7,"state_revision":42}` and equal to the stamp's own serialisation), `a_failed_checkpoint_is_announced_as_its_translation_key` | name/payload are pinned literally |
| checkpoint failure/recovery, replacement | the three failure/recovery tests already existed; added `a_run_whose_career_is_replaced_stops_and_writes_no_further_checkpoint` | the file keeps the first checkpoint's day, the run stops with `careerChanged`, exactly one outcome | token check disabled: **fails** |
| `onAutoSaved` payload guard | none | `sessionService.autoSavedWire.test.ts` (8: both event names, a good stamp passed unchanged, six malformed payloads dropped) | a guard weakened to `true` for one key: the matching case **fails** |
| Dashboard save-confirmation wiring | none (`createDashboardGameState` moved to `test-utils` so `Dashboard.test.tsx` shrinks from 1,044 to 966 lines) | 3 Dashboard tests: a covering stamp shows "saved", a stale revision does not, another career does not; plus 5 malformed payloads | the `useAutoSaveSaved(showSaved)` line removed: **the wiring tests fail** |

The two runtime edits are behaviour-neutral: the production save path, event names and JSON are the same (the new Rust test asserts the
payload equals `serde_json::to_value(stamp)`). Because they touch runtime files the final installer was rebuilt (10.7).

### 10.3 Gates on the final source `fecad793` (PASS)

`cargo fmt --check` ok; `clippy --locked --workspace --all-targets -D warnings`, default and `--features mcp`: no warnings. Rust workspace
tests, locked: default **6,856 passed, 0 failed, 186 ignored**; `--features mcp` **6,922 passed, 0 failed, 186 ignored** (+8 each over the
first version of this report: 3 study, 2 autosave, 2 emit, 1 replacement). Frontend: `npm run build` ok, `npm test` **466 files passed,
4,081 tests passed**, 12 skipped, 2 files skipped; `format:check`, `lint` (6 infos, no errors), `knip`, `check:docs` ok. Not re-run, because
nothing they exercise changed: the layout gate (144), real-replay gate, FM24 source gates and `cargo audit` keep their section 7 results
(the audit findings stay open). Log: `<scratch>/rc312/evidence/gates.log`.

### 10.4 Native acceptance on release-K (executable sha256 `81004b70f5d00d70...`, window title `477a379`)

Driver: macOS accessibility tree plus `AXPress` and CGEvents, isolated data roots (`APFM_TEST_DATA_ROOT`), the packaged `.app` from the DMG
stage. **No screenshots (Screen Recording is not granted): nothing here is a visual claim.** Session on K: 10:22 to 11:58 local time (96 minutes, of which about 20 were
the J/K measurement runs of 10.5 and about 75 were hands-on play and feature rows), memory sampled every 10 s throughout.

| row | verdict | evidence |
|---|---|---|
| 20 or more matches, classic / managed / delegated | **PASS** | **40 hands-on matches on K**: classic quick 10, classic watch 11, managed (2D) 11, delegated 8, in four careers (generated Brussels FC / Groningen City, Real Madrid copy, Bayern copy). Zero unrecognised screens in 465 loop iterations. Logs `session3_*.log`. Mode labels come from the driver's own sequence |
| managed half-time save and resume | **PASS** | at HALF TIME 1 to 0: `SAVE GAME` ("Game saved. The match is stored exactly as it stands."), `SAVE AND RETURN TO MENU`, process quit, relaunch, Load Game: the match is back at **HALF TIME, 1 to 0**; resumed, finished 2 to 0, post-match talk, date 24 Jan |
| schedule replay | **PARTIAL** | Schedule lists "Replay in 2D" for every match; a managed/delegated match answers "No 2D replay was recorded for this match" (the text says only Watch/Quick matches keep one); a Watch match opens the replay view (22 players on the pitch, Pause, speed, timeline, Back to schedule works). **Playback progression could not be observed**: the event list stayed at "Kick-off" for 35 s through the accessibility tree and setting the timeline had no visible effect. Possibly the tree does not update; **not proven either way** |
| rejected offer | **PASS** | bid €0.2M on a €3M player: OFFER HISTORY "REJECTED, Offer dated July 1, 2026"; also listed under "Rejected or withdrawn (last 60 days)". A bid above the transfer budget leaves SUBMIT BID disabled |
| accepted fee-paying transfer + registration | **PASS (with a finding)** | Real Madrid copy: bid €700,000 for Fraser Forster, clubs agreed, `PUT CONTRACT TO PLAYER`: "agreed move, awaiting registration", history "PENDING REGISTRATION, registration scheduled January 1, 2027". On 11 Jan he was **still pending**: "19 of 30 registered, 11 held, 0 usable" (places held for loan returns). The page says why ("No place is usable: give up a held place, sell or release a player..."). After `Give up the place held for Leiva` and two days he is in the squad, "20 of 30 registered". See finding F1 |
| job switch | **PASS** | Brussels FC to Norwich Athletic: "Your application was unsuccessful." (graceful); to Groningen City: confirm dialog ("end your tenure at Brussels FC..."), "You have been appointed manager!", Squad shows "GRONINGEN CITY SQUAD", three days played, save index lists Groningen City |
| CSV export | **PASS** | Analysis, SAVE CSV: native save sheet, `Brussels-FC-–-Analysis-2026.csv`, 2,856 bytes, UTF-8 BOM, 63 lines, "Figures as of January 24, 2027" equals the in-game date, banner "Saved". File kept in `<scratch>/rc312/evidence/csv/` (removed from Downloads) |
| both owner career copies | **PASS** | Real Madrid (Dec 5 save, migrated to v081 on open) loads in 7.2 s at 22 Nov 2026, 2 matches, a transfer, a registration; Bayern München (Dec 10 save) loads in 2.6 s at 31 Oct 2026, 6 matches (managed, delegated, classic). The load list shows both. **Owner originals byte-identical before and after** (sha256 of both `.db` files and `save_index.json`, `owner_originals_*.sha256`) |
| **real interrupted fast-forward across the checkpoint** | **PASS** | career at 27 Apr, "+3 MONTHS, Straight to the date": the file stayed at 27 Apr, then **at +33 s changed to 2027-07-16** (the first 30 s checkpoint, day 80 of 90); the window read "Day 87 of 90 · 2027-07-23" when the process was SIGKILLed at +41 s. `pragma integrity_check` ok; relaunch, Load Game: **16 July 2027**, the last durable state (7 days lost, inside one interval); two days played on, file date followed the screen. (A first attempt finished in 16 s and was discarded: it never reached a checkpoint) |
| release-J opens a disposable K career | **PASS** | copy of the K career (v081, at 18 Jul 2027) opened in **release-J** (title `6748a22`), loads at the right date, 2 matches and 12 days played, saved to 30 Jul 2027, `integrity_check` ok |
| preservation | **PASS** | owner originals unchanged (above); release-J and release-K DMGs and stages untouched (sha256 unchanged, section 1); both previous installers kept |

### 10.5 Measured player experience, release-J versus release-K (PASS as a measurement; the claimed gain is NOT reproduced end to end)

Same disposable career (24 MB, 1 June 2026, generated world, Brussels FC), a fresh isolated root and a fresh process per run, order
J, K, K, J on an otherwise idle machine, twelve ordinary days then a 90-day "Straight to the date" fast-forward. Ordinary day = press CONTINUE
until the recap ("DONE") is on screen (accessibility polling, about 80 ms resolution); fast-forward = START until the REACHED report is on screen.

| run | day median / mean (s) | 90-day fast-forward (s) | checkpoint writes seen | rss after 12 days / after the run |
|---|---|---|---|---|
| J 1 | 0.464 / 0.473 | 91.5 | +31, +62, +91 | 533 / 383 MB |
| K 1 | 0.481 / 0.488 | 92.6 | +31, +61, +92 | 501 / 380 MB |
| K 2 | 0.473 / 0.482 | 92.5 | +31, +61, +92 | 514 / 384 MB |
| J 2 | 0.488 / 0.494 | 91.8 | +31, +63, +91 | 467 / 407 MB |

The two builds are **indistinguishable at the player's screen** (median day 0.47 to 0.49 s on both, fast-forward 91.5 to 92.6 s on both; the
spread between repeats of the same build is as large as the spread between builds). The 26 % Rust-side gain of section 4 (about 50 ms of a
day measured at the command) is therefore **not visible end to end**: the day's visible time is dominated elsewhere. The "20 % end to end" target
is **NOT MET natively**; the Rust-side figure stands as a measurement of the command, no more. Where the time goes (`process_day` 143 ms, the
webview, the recap) was not profiled and is the honest next step. Both builds write a checkpoint about every 30 s (+31, +61 to 63, +91 to 92 s in all four runs; the writes seen per run vary between 3 and 5 only because a write touches the file more than once).

**Memory (main process, 10 s samples, `<scratch>/rc312/evidence/mem_session.log`).** The long K session (42 min, 251 samples): after the first
ramp the resident size is a **bounded sawtooth, not a continuous growth**: 5-minute means 1,763 / 1,334 / 1,580 / 1,179 / 1,088 MB, peaks
2,178 MB (first third) versus 2,026 MB (last third), least-squares slope over the 28 active minutes **-15 MB a minute**, post-collection lows
fall from about 1,078 to 700 MB. It **stabilises**. Two caveats: the peak of 2.2 GB (a 24 MB career, during matches and the day loop) is high
for a desktop game (**P2**, finding F4) and only the main process was sampled, not the WebKit helper processes.

### 10.6 The two UX journeys (recorded, not redesigned)

The brief's definitions of the "two previously requested journeys" are not in the repository, so these are the two a player does most and the
ones this pass exercised. Counts are accessibility presses on the packaged app (an upper bound for a mouse user; no typing is counted).

| journey | presses | unnecessary or confusing |
|---|---|---|
| **A. next match, managed, saved at half time, resumed, finished** (Home: GO TO THE FIELD, CONFIRM, MANAGE MATCH IN 2D, SKIP TO THE NEXT BREAK, SAVE GAME, SAVE AND RETURN TO MENU, then Load Game, career row, RESUME, SKIP, FINISH MATCH, SKIP the post-match talk) | 12 | (1) `CONFIRM` then `MANAGE MATCH IN 2D` asks for the same decision twice when the mode was already chosen; (2) `SAVE GAME` before `SAVE AND RETURN TO MENU` is redundant when the player leaves (the second saves); (3) the half-time button reads **START SECOND HALF** before the save and **RESUME** after reloading the same state (P3, inconsistent label) |
| **B. buy a player, from the dashboard to a registered signing** (Transfers, PLAYERS, TRANSFER filter, BID, SUBMIT BID, PUT CONTRACT TO PLAYER, Back, then SHOW WHO HOLDS THE PLACES, GIVE UP THE PLACE twice, two CONTINUEs) | 12 | (1) the `TRANSFER` filter is needed to hide loans and free agents from the BID rows; (2) after the contract the dialog's `CLOSE` is gone and only `Back` closes it; (3) **F1**: nothing at bid time says that no senior place is usable, so the deal is agreed and then sits pending until the player finds the Transfers page |

No step was removed: none is a blocker, and each change would touch a screen layout, which this pass was told not to redesign.

### 10.7 Release-L and the rows it had to repeat (PASS)

Runtime files changed (10.2), so the installer was rebuilt from a clean worktree of `fecad793061a9123d48dab84aaf6a0bb8ef4ed58`
(tree status empty, `--locked`, path-remapped, ad-hoc signed, `codesign --verify --deep --strict` ok, `hdiutil verify` valid).

| row on release-L (window title `fecad79`) | verdict | evidence |
|---|---|---|
| Auto-Save per day, screen versus file | **PASS** | five days: the file's date equalled the screen's date after every day (2 to 6 June), the recap said "Saved automatically", the SAVE button read "SAVED!" each time (the Dashboard wiring, natively) |
| interrupted fast-forward across the checkpoint | **PASS** | +31 s the file moved to 2026-07-20 (day 44), the run was at "Day 55 of 90 · 2026-07-31" when SIGKILLed; `integrity_check` ok; relaunch loads **20 July 2026**, three matches (one managed) played on to 14 Aug |
| release-J opens a career saved by L | **PASS** | opened at 14 Aug 2026 (v081), 3 matches played, saved to 29 Aug, `integrity_check` ok |
| half-time save and resume, schedule replay, CSV, transfer, job switch, owner copies | **NOT RERUN on L** | the code they exercise did not change between K and L (the diff is the two seams in 10.2 and tests); they stand on K |

### 10.8 Findings (none fixed; each is a P2 or P3 with a reason)

* **F1 (P2)** an agreed signing can sit "PENDING REGISTRATION" with no usable senior place, and the bid flow never warns. The Transfers page explains it afterwards. Fix would be a warning string in 12 locales plus a backend projection: not a straightforward defect.
* **F2 (P3)** a fast-forward report lists the same "A loan request for one of your players" 19 times in 90 days (one per three days for the same player). Noise, not wrong.
* **F3 (P3, not proven)** the Schedule replay view showed no event past "Kick-off" through the accessibility tree; either the tree does not update or the replay does not advance. Needs a person looking at the screen (**BLOCKED**: no visual access, and the owner has declined human actions).
* **F4 (P2)** peak resident size 2.2 GB in the main process during a long session (stabilises, does not leak).
* Unchanged and still open from the first version: Dock Quit bypasses the unsaved guard; width imbalance (post-playtest improvement); public-distribution blockers; three RustSec advisories; `the_market_reaches_its_historical_targets` still fails 64 % versus 55 % (identical to RC31).

### 10.9 Final verdicts

| criterion | verdict |
|---|---|
| 1 Recruitment accounting corrected, regression in place, three seeds re-run | **PASS** (0 breaches; no recruitment change made) |
| 2 The four test gaps (and stale revisions, replacement, checkpoint failure/recovery) | **PASS** |
| 3 Native acceptance on release-K, 60 to 90 minutes, 20+ matches, three modes | **PASS** (96 minutes on K, 40 matches); schedule replay **PARTIAL** (F3) |
| 3 Interrupted fast-forward across the checkpoint, last durable state | **PASS** (K and L) |
| 3 Release-J opens a disposable K career | **PASS** (and an L career) |
| 4 End-to-end day and fast-forward, J versus K | measured: **no player-visible difference**; the 20 % target **FAIL (not met)** |
| 4 Memory over the session | **PASS**: bounded, no continuous growth; peak 2.2 GB is a P2 |
| 4 Two UX journeys recorded | **PASS** (defined by this pass, section 10.6) |
| Final DMG rebuilt and impacted rows rerun | **PASS** (release-L) |
| Remote CI | **BLOCKED** (no engine token), visual acceptance **BLOCKED** (no Screen Recording), unchanged |
| **Personal playtest** | **GO** |
| **Public distribution** | **NOT READY** |

Installer, checksums and rollback are in the delivery message and in `<scratch>/rc312/release-L/`.
