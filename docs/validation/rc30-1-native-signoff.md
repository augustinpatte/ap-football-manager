# RC30.1: native sign-off and the two audit corrections

Start: `audit/rc30-closure` at `2ab8ff7e90198a5b82b4efba066e0dd68d4cd0e3` (packaged RC30 code `11a78510`).
Branch: `rc30-1-signoff`. Written 2026-12-21.

> **Superseded package, 2026-12-21 (Auto-Save hotfix).** The final package is now **H** (section 8):
> DMG SHA-256 `f96ce8814402748ee730fc8dd764075c564af2455b13a5d3f230c8780fe15b88`, built from `ac5e412a`.
> Package G, described in sections 1 to 7, is the one the native matrix was run on and is kept only as the
> previous installer. Section 8 replaces the two Auto-Save and Dock Quit statements in section 6.

**Verdict.** **GO for the owner's own play of the final package below. NOT a public distribution.**
The package is ad-hoc signed and not notarised. No known P0 or P1 remains for career continuity, match
settlement, accessibility/control or persistence. Residual P2/P3 items and the evidence that was not
available are listed in sections 6 and 7; read them before playing.

## 1. The artifact

| Item | Value |
|---|---|
| Package build commit | `e20043a4f7e8bc673cb07022e8df7fe5cd052c92` (clean worktree, `git status` empty at build) |
| DMG | `~/apfm-scratch/rc301/release-G/AP-Football-Manager_0.3.0_arm64.dmg` (19.0 MB) |
| DMG SHA-256 | `a37740c5f3c423f5ae5bd74bfc6910978030b901ae70f310fa268b29e78e0fff` |
| Executable SHA-256 | `a18f9a643756e733ee53b8f1c73ecc30680386aea4465816840358bec8cbcdf4` |
| Signature | ad-hoc (`codesign --verify --deep --strict` ok), arm64 only, `hdiutil verify` valid |
| Private engine pin | `apfm-match-lab` `e950fd95548f3ffdf699891dbdc15f6b8c62d223`, now on the private branch `rc30/aggregate-tie` |
| Save schema | v081 (unchanged; no migration added) |
| Dependencies | no change to `Cargo.lock`, `package-lock.json`, `Cargo.toml` or `package.json` |
| Rollback | RC30-D `~/apfm-scratch/rc30/release-D/AP-Football-Manager_0.3.0_arm64.dmg`, SHA-256 `af1d23074e6df08c192d0cc2a41784f50dce7dc927241d59cac0bb9f3c6c2e27`; older rollback DMGs untouched |

Later commits on the branch (this report, tests) change no runtime code; the package is G, built from
`e20043a4`. Intermediate packages E (`803bf003`) and F (`66014422`) were built, exercised and discarded; each rebuild
was caused by a defect found natively (section 4).

Reproducibility: `e950fd95` was pushed to `augustinpatte/apfm-match-lab` branch `rc30/aggregate-tie` (private
repository, non-force; `git ls-remote` shows `e950fd95…`). A clean clone of `2ab8ff7e` with an empty `CARGO_HOME`
ran `cargo fetch --locked` and exited 0 (`~/apfm-scratch/rc301/fresh-fetch.log`, no credentials in it).

## 2. Source defects fixed (red, then green)

| # | Defect | Fix | Evidence |
|---|---|---|---|
| P1 | A lower dialog's rerender moved it back above the top dialog and stole Escape/Tab (hook effect depended on `onEscape`). | `useDialogKeyboard` registers once per dialog lifetime and reads the newest callback from a ref; everything outside the top dialog's layer is made `inert` (the browser does not enforce `aria-modal`). | `Dialog.test.tsx` 7 new tests (the brief's test verbatim plus busy→idle Tab/Shift+Tab, non-cancellable top, opener focus after upper then lower, inert and restore). Red on RC30 (4 of 24 failed), green after. `AppCloseGuard.test.tsx` over the real match-day confirmation: red on RC30, green after. |
| P1 | A checkpoint stored by a build that did not decide ties on the aggregate decodes, passes the engine digest and resumes a return leg with no earlier-leg score, which finishes level with no winner. | `saved::check_against_career` compares stored sides, extra-time policy and earlier-leg score with `knockout_leg` (absent equals goalless) **before** the live session is rebuilt; a disagreement is the existing one-shot `savedMatchDiscarded` notice and a restart from kick-off. | 3 application tests with real checkpoints (both orientations of a 2–0 first leg; wrong score 3–0 over a recorded 2–0), 3 `ofm_core` tests, mutation: removing the guard turns the three application tests red. |
| P1 | A deciding match could be recorded level on the tie with no winning shootout. | `competition_flow::report_decides_its_tie`, checked before anything mutates in `finish_taken_live_match` (new key `be.error.liveMatch.tieUndecided`, 12 locales, session kept for retry) and in the unwatched path, which settles it as an unplayable fixture. | Test: refused, game unchanged (ignoring the lock's own revision counter), session kept, genuine report then accepted once. Mutation red. |
| P2 | Schedule "Replay in 2D" said no replay existed for a watched domestic match: a generated world's fixtures carry an empty `competition_id`, the replay is filed under the competition's id. Found natively. | `query_user_schedule` fills the holding competition's id when the fixture has none. | `schedule.rs` test, red/green. |
| P2 | The schedule's replay read `HOME 0 – 0 AWAY` and "a player" (viewer rendered with no teams or player names). Found natively. | `ScheduleTab` passes `teams` and `playerNames`; the name helper moved to `src/lib/replayNames.ts`. | `ScheduleTab.test.tsx` red/green. Native: `SPORTING CHARLEROI 3 – 0 BRUSSELS FC`, scorer named. |

Legacy-checkpoint provenance. The unit-test payloads are this build's encoder output with the one field an
older engine pin never wrote removed. The native row uses a **real** checkpoint written by the RC30 baseline package
`c76b07ca` (engine `ca04f05d`): a managed return leg saved at half-time 2–0 over a first leg of 0–1
(44,334 bytes, no `prior_leg_goals`; copy kept as `~/apfm-scratch/rc301/native/legacy-keep`).

The background wiring in `turn/mod.rs` (an unwatched match whose report leaves the tie level) is covered by the
shared predicate's test and by review, not by a behavioural test: the engines do not produce such a report, so
there is nothing to feed it. The live and managed path has the behavioural test above.

## 3. Gates on the final tree

| Gate | Result |
|---|---|
| `npm test` | 461 files, **4048 passed**, 12 skipped, 0 failed |
| `npx tsc --noEmit`, `npm run format:check`, `npm run check:docs` | clean |
| `npm run lint` | 0 errors; 6 informational findings, all in files this work does not touch (existing `useSemanticElements` and one `.mjs` template) |
| `cargo test --locked --workspace` | **6812 passed**, 0 failed, 181 ignored (`~/apfm-scratch/rc301/rust-final.log`) |
| `cargo fmt --check`; `cargo clippy --locked --workspace --all-targets -D warnings`, default and `--features mcp` | clean |
| Release profile: application `interactive_match` tests | 36 passed, 3 ignored |
| Release profile: `ofm_core` tie aggregate (14), schedule (16), competition flow (5) | all passed |
| i18n gate `vitest run src/i18n` | 37 passed |
| `npm run gate:real-replay` (local, final pin) | passed: real extra-time replay (seed 7) and real penalties replay (seed 1), 2 suites each, 10 tests passed and 2 skipped per replay |
| Remote CI, `build-check` via `workflow_dispatch` on `audit/rc30-1-signoff` @ `e6ed3a0a` (run 50800527872) | **failed, for a reason outside the code**: `frontend`, `format`, `toolchain-pin` passed; `backend`, `real-replay`, `tauri-smoke`, `dependencies` failed at the engine fetch because the repository secret `APFM_ENGINE_READ_TOKEN` is not set ("revision e950fd95… not found", "APFM_ENGINE_READ_TOKEN is not available to this run"). Nothing was altered in branch protection or secrets. To get a green remote run, set that secret to a read-only token for `apfm-match-lab` and re-run the workflow; the exact local outputs above stand in for it until then. |

Not rerun, because nothing they depend on changed: FM24 five- and ten-season calibration, the 144-scenario layout
suite, golden engine digests (no engine change). Previous evidence: RC30 report `rc30-final-release-closure.md`.
The ignored `the_market_reaches_its_historical_targets` is the documented design conflict with the held senior
places (target ≥120 AI transfers and <55% cross-border against the active floor test); no threshold was edited.
The market volume limitation stands for this playtest.

The `ofm-test-reviewer`, `ofm-architecture-reviewer`, `i18n-auditor` and `ui-accessibility-reviewer` agents were
**not run** (they were not requested in this session). The i18n gate and the layering tests ran.

## 4. Native acceptance matrix

Method: the real packaged app, driven through the Accessibility tree and real pointer/keyboard events from a
compiled helper (`~/apfm-scratch/rc30/tools`), isolated data root per row (`APFM_TEST_DATA_ROOT`), screen unlocked
throughout. **Screen Recording is not granted, so nothing below is a visual check; VoiceOver was not run.** "E" is the
package before the two schedule fixes; those rows touch code the later commits did not change. "G" is the final package.

| Row | Package | Outcome | What was observed (evidence in `~/apfm-scratch/rc301/native/`) |
|---|---|---|---|
| Generated first use, create → July 4 | E | pass | New generated career created; June 1 → July 4 by CONTINUE with the blocker dialog handled. |
| July 4 match-day dialog: Tab/Shift+Tab, cancel, reconfirm | E | pass | Tab cycles CANCEL → CONFIRM; Shift+Tab reverses; the page behind disappears from the AX tree (inert); CANCEL and Escape leave July 4 unchanged; reconfirm opens the match. |
| Layered close dialog over match day (English) | E | pass | Cmd+W: "UNSAVED CHANGES" over the match-day dialog; Tab cycles only SAVE & QUIT / QUIT WITHOUT SAVING / CANCEL; Escape closes **only** the close dialog; match-day dialog stays, date July 4; second Escape cancels it. |
| Same, French | E | pass | `MODIFICATIONS NON SAUVEGARDÉES` over `JOUR DE MATCH`; same behaviour; French UI strings throughout. |
| Window 1280×800 and larger | E | partial | Default window is 1280×800; the dialog's CONFIRM sits inside it; at 1600×943 the dialog stays on screen. Measured from AX frames, **not seen**. |
| Close paths on an unsaved copy: Cmd+W, red button, Cmd+Q, Save & Quit, reopen | G | pass | Each shows the dialog; Save & Quit persisted July 5 and the reopened career is at July 5. |
| Dock → Quit on an unsaved copy | G | **bypasses the guard** (known limitation) | The app quits with no prompt; the unsaved day is lost; the file is byte-identical to its last save and reopens at the saved date. macOS delivers Dock Quit as an Apple Event that the Rust side cannot intercept under `forbid(unsafe_code)`. See section 6. |
| July 4 classic ("Watch simulation") | E, G | pass | Plays, Go to result, July 5, one result, one replay stored. |
| July 4 managed | E | pass | Manage match in 2D to half-time 2–0, save. |
| July 4 delegated | E | pass | Day plays instantly, summary, July 5, no replay, no checkpoint. |
| Managed half-time → save → quit → reopen → resume → final once | E (generated), G (owner copy) | pass | Resumed at HALF TIME with the same score; finished once; checkpoint row removed; date advanced once. |
| Return leg, nonzero aggregate, decided in regulation | E | pass | Staged seed 4: aggregate on the schedule row 3–1, tie resolved `Aggregate`, one record. Seeds 5–9 played too (decided in regulation). |
| Return leg level on aggregate → extra time | E | pass | First-leg score edited in a **disposable copy** of staged seed 6 so the deterministic 1–0 return leg is level: played to 120', 2–0, tie resolved `ExtraTime`, one record. |
| Return leg, mirror orientation, level after extra time → shootout | E, G | pass | Disposable copy of seed 5 (first leg 3–0 in return orientation, away club ahead): 1–4 after 120', aggregate 4–4, shootout 2–4, tie `Penalties`, winner is the away club, one record. G repeat identical. |
| Legacy incompatible checkpoint | E, G | pass | The real RC30-baseline checkpoint: one notice "…could not be restored, so it will start again from kick-off. Nothing was changed."; fixture scheduled; original save file hash unchanged (`541b3d77…`); kick-off, 3–0, tie `Aggregate`, recorded once. |
| Replay from schedule: opens, named sides, seeks to the end | G | pass | `SPORTING CHARLEROI 3 – 0 BRUSSELS FC` at 90' matches the schedule row; scorer named. (Found broken on E; fixed; section 2.) |
| Replay from schedule for a managed match | E | as designed | "No 2D replay was recorded…" (only Watch/Quick simulation keep one). |
| Replay playback speed | E | note | 1× is real time (a 90-minute replay takes 90 minutes); 4× reached 90' from 86' in about 60 s. |
| Market: bid, real answer, incoming offers | E | pass | Bid €400K and €600K on a €621K-value player: both answered REJECTED with the round history; €950K blocked by the displayed budget projection. The three incoming offers were already stale: Accept/Reject said "Talks cooled off… Nothing was changed". **No accepted deal and no registration round trip was achieved natively.** |
| Club/job switch | E (French) | pass | Postuler → "Quitter votre club actuel ?" (Escape cancels) → accept → "Vous avez été nommé entraîneur !"; saved file's manager team = the new club. |
| Data Hub export: copy | E (French) | pass | Markdown on the clipboard, French, correct club and season. |
| Data Hub export: save CSV to a file | E | **not verified** | The save panel opened on "Macintosh HD" (read-only) under the isolated HOME and the app showed its localized "could not write the file" error; nothing was written. Not confirmed on the owner's real home. See section 6. |
| Owner copy 1, copy 2 (final package) | G | pass | Both load in about 2–3 s; copy 2: managed match resumed from a half-time save, finished, next day played, saved; copy 1: three days advanced, saved, reopened; club identity, player counts (13383 / 16609) intact; no checkpoint left. |
| Backup, duplicate, restore as new career | G | pass | Backup file created, duplicate and restored careers listed; the source file unchanged by restore. |
| Rollback | G → D | pass | RC30-D opened a career saved by G (schema v081 both). |
| Owner originals | — | untouched | SHA-256 of both owner saves and the save index identical before and after (`owner-originals-*.sha256`). |
| Ongoing play (45 min, final package) | G | pass | 12:25–13:10: 33 matches (Watch simulation, managed to half-time then finish, Quick simulation in rotation, tactics applied), calendar July 12 2026 → March 23 2027, every tab visited and saved every 15 iterations. 0 unrecognised screens, 0 crashes, 0 panics in logs, no stall. Day step 3–4 s. Save 124 MB. Reload restored the saved date. |
| Memory over that session | G | observed, no budget | RSS 0.9–1.95 GB with a peak after Quick simulation; median by thirds 1344 → 1433 → 1466 MB (+9%); after quit and reload 634 MB. No application memory budget exists in the docs to compare with (RC29.1's 850 MB peak was navigation without matches). |

A first run of this session script stalled after two matches (a post-match screen it did not recognise) and a second
stalled on a disabled button at half-time; both were script faults, not application faults, and are not counted
above. Only the 45-minute run that produced the rows above is evidence.

## 5. Defects found natively, and what was done

1. Schedule replay lookup for domestic fixtures: fixed (P2).
2. Schedule replay unnamed: fixed (P2).
3. Both were reproduced with the shipped package before the fix. Reproduction: load any generated career, play a day
   with Watch simulation, save, Schedule → Replay in 2D.

## 6. Residual P2/P3 and limits

- **P2: Dock → Quit, logout and shutdown bypass the unsaved-changes guard** and lose everything since the last save.
  The file is never corrupted. Use the menu Quit, Cmd+Q, Cmd+W or the red button, or save with SAVE first.
- ~~**P2: the "Auto-Save: automatically save your game after each day" setting did not save anything.**~~ **Fixed in package H (section 8).** Original finding: After a
  delegated day with it on, the career file was byte-identical to its previous save. The setting is only read by the
  settings screen. Not changed (no new features this iteration); it makes the Dock Quit limit worse because players
  will believe days are saved.
- **P2: saving an export to a file was not verified natively** (section 4). Copy works; the CSV writer is covered by
  unit tests.
- **P2: no native accepted transfer and no registration round trip.** Stale offers are refused gracefully.
- **P2: memory is high in match-heavy play** (peak 1.95 GB, back to 0.63 GB on reload).
- **P3: the schedule's embedded replay viewer places its timeline below the fold at 1280×800** (scroll to reach it).
- **P3: the ET/penalty rows use a disposable copy with an edited first-leg score** (no natural level aggregate occurred
  in seeds 4–9); the engine path and bracket are the real ones.
- Not available: Screen Recording (no visual checks), VoiceOver readout (not run, would need your permission),
  agent reviewers (not run), owner playtesting (not used as evidence), language switching inside the app's Settings
  list (the select cannot be driven through Accessibility; French was set in the settings file).
- No change to authentication or screen-lock settings; `caffeinate` only.

## 7. Reproduction and recovery

- Dialog stack: `npm exec --no -- vitest run src/components/ui/Dialog.test.tsx src/components/app/AppCloseGuard.test.tsx`.
- Legacy checkpoint and tie finalisation: `cargo test --locked --lib interactive_match::tests` and
  `cargo test --locked -p ofm_core --lib tie_aggregate` from `src-tauri/`.
- Replay keying: `cargo test --locked -p ofm_core --lib slices::schedule`.
- Roll back: install the RC30-D DMG above (schema is the same); saves made by G open there.
- A tie recorded level with no winner by an older build stays flagged (`stalled_ties`); restore the backup made
  before the match. History is not rewritten.
- Remote: see the delivery note in the session hand-off for the pushed SHA and the CI result.

## 8. Hotfix: Auto-Save now saves every completed day (package H)

**Defect (P1, persistence).** The Auto-Save setting was stored and shown, and nothing read it. After a delegated
day with it on, the career file was byte-identical to the previous save; any exit that skips the unsaved-changes
guard (Dock Quit, logout, a crash) lost every day since the last manual save.

**Fix.** `application::autosave::after_completed_day` writes through the manual path (`persist_active_game`: same
gate, snapshot, journal flush and saved-marker, so the close guard, backups and recovery see an ordinary save).
It writes only when the setting is on and no match is still to be played. `commands::autosave::then_autosave`
wraps the commands that complete a day: `advance_time_with_mode`, `advance_time`, `advance_one_day`,
`skip_to_match_day`, `fast_forward_to_date` (one save at the end of the run, so it holds the latest completed day),
`finish_live_match`, `finish_interactive_match`, `simulate_spatial_match` (quick) and `finish_spatial_replay`.
A failed write is logged and announced with the `autosave-failed` event; the screen shows a notice in all 12 locales
(`autoSaveFailure.*`). The day itself is never failed by it. Schema v081, the save format, the manual save and the
backup/recovery code are untouched. MCP tool calls do not auto-save (the setting is the desktop player's).

**Tests.** `application::autosave` (6): delegated match day saved once with each club on exactly one game played;
setting off writes nothing; failed save returns its key, the day stands, the file is at the last save, and a manual
save after fixing it writes the day; a match still to be played is not saved, and is once finished; a multi-day skip
saves at its latest day; a reloaded automatic save plays on without repeating a day. Mutation (setting ignored): 4
of 6 red. `AutoSaveFailureNotice.test.tsx` (2). Lib suite 799 passed, 0 failed; frontend 4050 passed, 12 skipped;
clippy (default and `mcp`) and fmt clean; `vitest run src/i18n` and lint (6 pre-existing informational findings) clean.

**Native, package H (generated career, isolated data root, file read with sqlite after each step).**

| Row | Result |
|---|---|
| Auto-Save on (default), advance one day, no manual save | file date = on-screen date after every one of 5 days |
| **Dock → Quit with no manual save**, reopen | app gone, no prompt; reopened career at the same date (June 5) |
| Auto-Save turned off in Settings (settings file `auto_save: false`), advance 2 days | screen June 5 → 7, **file stays June 5** |
| Turned back on, advance a day | file jumps to the latest day (June 8) |
| Save file made read-only, advance a day | native alert "Auto-Save failed… that day exists only in memory: Failed to save game data. Fix the problem, then use SAVE."; log line `[autosave] the career could not be saved`; the day stands |
| Permissions restored, next day | file = latest day (June 10), including the day whose save had failed |
| Multi-day ("Advance until date", 92 s) | stopped at 2026-09-08, file at 2026-09-08 |
| Watched (classic) match | file stays at match day while it runs; after Go to result the file holds the next day |
| Managed match | file stays at match day through half-time; after Finish the file holds the next day |
| Delegated match | file holds the next day immediately |
| Reopen after the last Dock → Quit | Sept 20; 12 completed matches of the club before and after (no duplicate effects); file hash identical across the quit |
| Manual SAVE, then Cmd+Q | no error; quits without a prompt (the file is current) |

**Package H.** Built from clean `ac5e412a1372ae1db939dd67db72a3c3ea415600`
(`git status` empty at build). DMG `~/apfm-scratch/rc301/release-H/AP-Football-Manager_0.3.0_arm64.dmg`,
SHA-256 `f96ce8814402748ee730fc8dd764075c564af2455b13a5d3f230c8780fe15b88`, executable SHA-256
`2504d9f8392c2c6a2fea73b644087cd1e6520c8f8283b81d8bc680518ac3c0fd`, ad-hoc signed, arm64, hdiutil valid, schema v081,
engine pin `e950fd95`, no dependency changes. Previous installers kept: G (`a37740c5…`, built from `e20043a4`) and
RC30-D (`af1d2307…`).

**Updated limits.** Dock → Quit, logout and shutdown still skip the unsaved-changes prompt, but with Auto-Save on
they now lose at most the day in progress (a match that is still to be played), never completed days. With Auto-Save
off they lose everything since the last manual save, as before. Not rerun for this hotfix: the full previous
validation (ET/penalty rows, owner copies, the 45-minute session); nothing they exercise was touched, and the
Auto-Save path adds one save after each day (a 25 to 125 MB write of about 0.2 to 1 s on this machine; no stall was
seen across the 92 s multi-day run and the match days above). Remote CI is still red only for the missing
`APFM_ENGINE_READ_TOKEN`.
