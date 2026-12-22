# RC31.1: gameplay and performance closure

Written for: the owner, who plays the game next, and whoever has to decide whether to hand it to anyone else.

Branch `audit/rc31-1-gameplay-performance`, from `4da0e6318ac751ee7c30606190f39404d0d53240` (RC31). No merge, no tag, no push of
this branch, no change to the private engine (pin `e950fd95548f3ffdf699891dbdc15f6b8c62d223` unchanged), save schema v081
unchanged. Release-J and release-H were not touched.

Every criterion below carries one of **PASS / FAIL / BLOCKED / NOT RUN**. A criterion that was not run is not described as
passing. Study evidence (measured on a harness) is kept apart from code facts (read in the source).

## 0. Verdicts

| | Verdict | Why, in one paragraph |
|---|---|---|
| **Owner serious-play GO** | **CONDITIONAL, not the GO the brief asks for** | The two behaviour defects that were real are fixed with red/green tests (the assistant's fresh-signing rule, the Auto-Save "Saved" report), one measured hotspot is removed (the one-day command is about a quarter faster, same bytes), and a long run now says when a checkpoint failed. But the brief's own condition for a GO is that *all core native rows are complete*; they are **NOT RUN** (section 8): no 60 to 90 minute native session, no 20 matches, no Dock-quit test, no UX step counts, no memory session were done on the final executable. Nothing found is a known normal-use P0/P1, but "nothing found" is not "looked". |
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

**Known gaps (P3):** `after_completed_day`'s call of the new boundary function is not proven by a seam test (reverting it keeps the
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
