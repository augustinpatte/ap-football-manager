# RC30 final release closure

Branch `rc29-1-closure` (local; reviewed on the audit branch named at the end). Save schema **v081**
(unchanged, no migration). Private engine pin **`e950fd95`** (was `ca04f05d`): one additive field,
`prior_leg_goals`. Private evidence (saves, replays, logs, installers) stays in `~/apfm-scratch/rc30/`;
this file holds redacted summaries only. Nothing was published, tagged, notarised or uploaded.

## Decision

* **Gameplay readiness: NOT GO yet, for one reason only: the native rows on the FINAL package were not run.**
  The Mac's screen was locked for the whole second half of the session (`CGSSessionScreenIsLocked=Yes`,
  `loginwindow` frontmost), so no packaged window could be read or driven. The exact action that unblocks it:
  **unlock the Mac** (the session keeps it awake with `caffeinate`; it does not and must not unlock it). Then
  the rows marked *NOT RUN* below are mechanical: the final DMG is built, installed and hashed, the staged
  careers are ready, the tools work (they drove the baseline package for an hour), and nothing else is open.
* **Every defect found is fixed with red-then-green evidence, and every non-native gate is green** (table below).
* **Public distribution: NOT READY, NOT AUTHORISED.** The package is ad-hoc signed and not notarised, the engine
  is private and unlicensed, the world has its own licences. No Developer ID credential was used or sought.

## Artifacts

| | |
|---|---|
| Final DMG (arm64) | `~/apfm-scratch/rc30/release-D/AP-Football-Manager_0.3.0_arm64.dmg`, 19,054,235 bytes |
| SHA-256 | `af1d23074e6df08c192d0cc2a41784f50dce7dc927241d59cac0bb9f3c6c2e27` (`hdiutil verify`: VALID) |
| Executable SHA-256 | `98c789486cec470ea55ddd995e950e06c42ce95aae3d43d1f6ca120867be5746` (in the DMG, the installed copy and the process that was launched) |
| Built from | `11a785109746fbd45b46515bfadf3986f5e1cee2`, clean worktree (empty `git status`), `--locked`, ad-hoc `codesign --verify --deep --strict` OK, arm64 |
| Source HEAD | the commits after `11a78510` change **tests only** (`git diff 11a78510..HEAD --stat`: five test files, then the release-gate script and a test path), so the shipped code is HEAD's code |
| Engine | `apfm-match-lab` `e950fd95548f3ffdf699891dbdc15f6b8c62d223` (private, local branch `rc30/aggregate-tie`, **not pushed**: see "Pushes") |
| Toolchain | rustc/cargo 1.95.0, Node 26.12.1, `package-lock.json` sha256 `fccb0448…cd29fda9`, `Cargo.lock` pinned to the engine rev above |
| Baseline package (c76b07ca) | `~/apfm-scratch/rc30/release-A/…dmg`, sha256 `d7f2bc04c18b3f957f8e523668c5657a5ff71706fab6bc2437f9f0cc18921cd7` |
| Rollback | RC29.1 `~/apfm-scratch/rc29-1/release/…dmg` sha256 `ddbd3ec3…` (kept), and the baseline above; backups first: `docs/user-guide/installation.md` |
| Owner data | the two owner saves, `save_index.json` and the installed world are **byte-identical before and after** (`evidence/owner_fingerprints_{before,after}.sha256`, equal to RC29.1's baseline). Everything ran on copies in an isolated root |

## A. The July 4 path, natively (baseline package c76b07ca): PASS

The packaged app copied out of the DMG (binary `31fde1a3…`, title bar `c76b07c`), launched with
`APFM_TEST_DATA_ROOT`, driven by the Accessibility tree and real pointer events. A generated career (Brussels FC,
demo world, season start 1 June 2026), one `Continue` per day (log in `evidence/A3_advance.log`):

| Step | Observed |
|---|---|
| 1 Jun → 3 Jul | 42 days, each a digest with a `Close` button; the summer window opened on 20 Jun |
| Save immediately before 4 Jul | `checkpoints/jul3/saves` (schema 81) |
| Continue on 3 Jul | "SIMULATING…", then the date reads **Sat 4 Jul** and a digest "DONE" dialog |
| 4 Jul, dashboard | **the `CONTINUE` button is now labelled `GO TO THE FIELD`**. It is the "stall": a script that presses a button called `CONTINUE` finds none; a person sees a different label and a dialog that has no role |
| Press it | a **MATCH DAY** dialog (friendly, Brussels FC v Ghent Athletic, `CANCEL` / `CONFIRM`): nothing is sent until `CONFIRM` |
| `CANCEL` | dialog gone, date still 4 Jul, button still `GO TO THE FIELD`; reopened, then `CONFIRM` |
| Pre-match | team sheet, `START CLASSIC MATCH`, and the three modes. `MANAGE MATCH IN 2D` started the managed match |
| Managed 2D | half-time 0–0 (`SKIP TO THE NEXT BREAK`, then `START SECOND HALF`), full time 1–1, `FINISH MATCH`, post-match team talk `SKIP` |
| Dashboard | **Sun 5 Jul**, `CONTINUE` again; **Mon 6 Jul** after one more day |

So at c76b07ca the July 4 path crosses natively; the earlier "stall" was a relabelled button plus a dialog that
a screen reader could not announce. The dialog is now a real dialog (D1). Classic and delegated modes from the
duplicated checkpoint, Stop during an in-flight day and next-event on the final package: **NOT RUN** (screen lock).

## B. Second legs decided on the aggregate: FIXED, red then green

**Root cause (confirmed in source and by a failing run).** The managed engine decides extra time and the shootout
on the match's own score, and was never told the first leg. A return leg level on aggregate after 90 minutes
therefore ended with no extra time and no shootout; `resolve_tie` (which never invents a winner) returned nothing
for ever, and the bracket stopped. `knockout_leg` also defaulted a missing first leg to 0–0.

**Fix.**
* Engine (`e950fd95`, additive): `CompetitionRules.prior_leg_goals: Option<(u8,u8)>`; extra time and the shootout
  follow this match's score plus those goals; the score, events, replay and player tallies stay the match's own.
  Skipped when absent, carried by the checkpoint (`ConfigSpec`, default `(0,0)`, omitted when zero). Engine suite
  (release, 657 tests) green; **F4 golden digests identical between `ca04f05d` and `e950fd95`** (`f4_golden --n 40`,
  120 lines, same sha256 `da6dc808…`): neutral behaviour and determinism are unchanged.
* APFM: `KnockoutLeg.first_leg_goals` is an `Option`, present only for a completed first leg **of the same two clubs
  with a result**; the adapter and the classic session both read it from that one rule. A second leg without it is
  **refused with one key (`be.error.liveMatch.firstLegUnplayed`, 12 locales) by every entry point** (managed adapter,
  interactive session, classic live/spectator/instant, delegated, kick-off) and **before** the squad top-up, so a
  refusal changes nothing (proved with a short-squad control).
* `stalled_ties`: a tie whose deciding match is recorded with no winner (an older save) is logged on every settle and
  flagged in the bracket (`role=status`, 12 locales). It is never given an invented winner.
* Post-match page: the leg's result (victory/draw/defeat) is judged on the leg's own score; a separate **tie verdict**
  region says who goes through, with the aggregate in the match's home/away order and the shootout. A two-legged
  tie's shootout no longer turns the leg into a win or a loss.

**Evidence** (`tie_aggregate_tests.rs`; each through the real result writer and settlement, both engines):

| Required row | Result |
|---|---|
| First 2–0 / return 2–0; mirror 0–2 / 0–2; 1–1 / 0–0 | extra time played; a still-level tie has a decisive shootout |
| First 2–0 / return 1–1 | no extra time, A through on 3–1 |
| First 2–0 / return 3–0 | no extra time, B through on 3–2 |
| Drawn league match | never extra time (control: a seed that is drawn) |
| Single-leg final drawn at 90 | extra time and shootout; neutral venue (`home_advantage` 0 in the managed input) |
| Missing or mismatched first leg | refused at five entry points with the same key; whole-game JSON unchanged |
| Shootout winner lost the return leg, **both** directions | both occur over 60 level aggregates per engine (asserted > 0) and are resolved correctly |
| Retry of the same report | the **whole game** is unchanged (statistics, standings, messages), fixture stays finalised once |
| Next round | drawn once, the winner in it, the loser not; repeated `settle` draws nothing |
| Checkpoint | interactive session resumed at half-time and at minute 100 (period base 90, inside extra time) equals the uninterrupted report, shootout included |
| Prior goals reach the engine | oriented to the return leg's own home/away, through the engine's own JSON type (a pin that ignored the field would fail) |

**Mutation (one fix removed at a time):** adapter sends no prior goals → matrix and level-aggregate tests red
(`first 2-0, return 2-0 … seed 20: left false`); rollover reads the old reference ladder → red; the continental
wait removed → red under the control; `same_clubs` always true, final's venue, `club_is_still_in`, season bound
and date bound → red (reviewer's runs); tie-verdict shootout rule and aggregate orientation → red (frontend).

**Older saves.** The two owner saves (v74, v75, copies) opened in the library path, upgraded to v081, completed a
season each and reopened identically: **0 stalled continental ties**. A *managed return leg saved mid-match by an
earlier build* resumes from a checkpoint without the prior goals and would be decided on its own score (it would then
show as stalled): none exists in the owner saves; the way back is the pre-match backup. A refused user return leg
(first leg unrecorded) cannot arise from play (a completed first leg always has a result); if a file is edited into
that state the day cannot be advanced past it and the message names the backup.

## C. Season completion and pacing: FIXED

* **C1.** `is_season_complete` waits for the **pacing club's own live continental tie** of the settling season
  (including the sibling tie that draws its next round) and for nothing else: not an eliminated club, not an edition
  already renewed, not another country's, not fixtures the clock has passed. Control: the same world without the
  edition is complete. `season_wait.rs` (5 tests). The waits moved to `end_of_season/season_holds.rs`
  (`is_season_complete` 118 → 42 lines, file 1,498 → 1,394 of 1,500).
* **C2.** `pacing_team_id` audited. The rollover's season, division and last-fixture date are read from the pacing
  club's division when the manager has no division of their own; **standings, awards and payouts stay with the actual
  employed club** (none for a dismissed manager). Both mirror cases are tested (England-first and Argentina-first).
  The existing generated-world gates (`leagueless_staggered`, `foreign_calendar`, `generated_calendar`,
  `career_continuity`, `season_lifecycle`, `continental_lifecycle`) are in the default suite and green.

## D. Dialogs, replay evidence, persistence

* **D1.** `DashboardModalFrame` renders through the shared `Dialog`: accessible name, `aria-modal`, focus in, Tab trapped,
  focus back to the opener. Escape cancels only where cancelling is safe; a save in flight and a running simulation are
  `aria-busy` and cannot be dismissed. Reviewer finding fixed: only the **topmost** dialog answers Tab/Escape (the exit
  confirmation under the window's close guard fought it), and a busy dialog keeps Tab. Double Confirm dispatches once
  (the advance's in-flight guard, existing). 10 DOM tests. **Native keyboard/VoiceOver test of the match-day dialog:
  NOT RUN** (screen lock; VoiceOver itself would need an OS accessibility setting changed, which this work never does:
  the AX tree, which is what VoiceOver reads, shows the dialog heading and `CANCEL`/`CONFIRM` buttons).
* **D2.** `npm run gate:real-replay` (and a CI job) exports **real** extra-time and penalties replays with the pinned
  engine from a generated career and runs the viewer suites with `APFM_REQUIRE_REAL_REPLAY=1`: an absent or unreadable
  replay is a failing test, not a skip (tested). Run on this tree: extra time 3–1 after 120 minutes, and a 2–2 decided
  on penalties; both pass (10 tests each). No owner data and no replay is committed.
* **D3.** `EXCHANGE_ENABLED=false`, untouched; the legacy-plan cleanup keeps ordinary listings (RC29.2 tests, in the
  default suite). CSP reporter extracted and tested with a controlled refused resource (a remote image) in a test page;
  there is no probe in production. **Actual Dock Quit / save-quit-reopen / auto-save recovery on the packaged app: NOT RUN.**
  macOS logout and shutdown cannot be intercepted by an application; a career not saved at that point is recovered from
  the last save or backup, and that is stated rather than promised away.

## E. Gates (HEAD `57dff1b8`; production code equals `11a78510`)

| Gate | Result |
|---|---|
| `cargo fmt --check` | exit 0 |
| `cargo clippy --locked --workspace --all-targets -D warnings`, default and `--features mcp` | exit 0, exit 0 |
| `cargo test --locked --workspace` | **6803 passed, 0 failed, 181 ignored** (RC29.2: 6790) |
| `cargo test --locked --workspace --features mcp` | **6869 passed, 0 failed, 181 ignored** (RC29.2: 6856) |
| Engine `cargo test --release` (private repo, `e950fd95`) | 657 tests ok, 0 failed |
| Release profile (the shipped one), `ofm_core` tie matrix, checkpoints, interactive/spatial/league-phase/end-of-season | **329 passed, 0 failed, 4 ignored** (`evidence/release_profile_tests.log`) |
| FM24 source-backed, `cargo test --release -p fm24-adapter -p season-harness --no-fail-fast`, `APFM_WORLD_JSON` = the rev-11 world with histories (sha256 `fb3204e7…`), `APFM_WORLD_DB` = a byte-identical copy of `world.db` (sha256 `36b6908c…`) | 94 test binaries, **449 passed, 0 failed, 104 ignored, no `SKIPPED` output** |
| Explicitly ignored source-backed tests, release, `--include-ignored` (the 30-season stress studies skipped by name) | `fm24_reload` 1, `integration5_europe` 8 (the 106-of-108 EUROPE league-phase editions), `opening_registration` 1, `foreign_calendar` 3 (the imported-world five-season study: England/Portugal/Argentina calendars, rollover dates, no duplicate awards), `data2_named_players` 10, `real_world_hierarchy` 1, `realism3_value_scale` 3: **all pass**. `fm24_global_market`: 3 pass, 1 fail, the documented owner-decision test (below) |
| Frontend `npm test` | **4040 passed, 12 skipped** (461 files; the skips are the real-replay suites when run without a replay, which the gate above runs) |
| `npm run build` / `lint` / `format:check` / `knip` / `check:docs` | pass / pass / pass / pass / pass |
| 12-locale gates (`src/i18n`) | pass (inside `npm test`) |
| Layout matrix (`scripts/page-layout-check.mjs`, headless Chrome, 23 pages, 144 cases, with the real answers and a real extra-time replay from this engine) | **144 of 144** (without the answers: 126, the 18 failures being the three pages that name what they were not given) |
| `cargo audit` (production) | the same 3 advisories as RC29.1 (below); `npm audit --omit=dev`: 0 |
| Owner copies, library path (`owner_copies_survive…`) | 2 careers v74/v75 → v081, a season each, reopened equal, 0 stalled ties |

**Advisories, exposure only.** `libsqlite3-sys` 0.30.1 (RUSTSEC-2026-0459, bundled SQLite): the database is the
player's own local save file; the fix needs a `rusqlite` major, not taken. `rmcp` 2.1.0 (RUSTSEC-2026-0457, -0462):
OAuth-client and Streamable-HTTP-client code; the game uses the server side, behind the `mcp` feature, off in the
shipped app. Unmaintained crates: warnings only. No dependency was changed.

**Debug/release.** The shipped profile is release; the F4 digests above are release, opt-level 3. The known
debug-vs-release divergence (digest equal only at opt-level 3 with debug-assertions equal to overflow-checks) was not
traced to a first divergent tick here, and is not called a pass: the checkpoint's profile guard from RC29.1 stays, and
the cause remains **unproved**. No unrelated calibration was repeated.

## F. Native acceptance on the final package

| # | Journey | State |
|---|---|---|
| 1 | First use, generated career, FR/EN, keyboard/VoiceOver, 1280×800 | **NOT RUN** (screen lock). Baseline package: career creation and English UI proved (A). Visual layout: 144/144 in the headless harness; no screenshot of the packaged window (Screen Recording is not granted: AX text only) |
| 2 | July 4 classic / managed / delegate; half-time save, quit, reopen, resume; an extra-time replay from the schedule; result written once | baseline package: managed 2D to full time **PASS** (A). Final package: **NOT RUN**. Staged for it: six careers one day before the club's return leg (`staged/seed-4…9`, generated world, first leg with goals, e.g. seed 6: first leg 1–1), so the extra-time/penalties path can be played natively and its replay opened from the schedule |
| 3 | Market round trips, change of job, Data Hub exports, from persisted data | **NOT RUN** (backend journeys in the default suite pass) |
| 4 | Both owner saves as copies in the packaged app; backup/duplicate/restore; pre-upgrade rollback | library path **PASS** (above); packaged app **NOT RUN** |
| 5 | 45–60 minute continuous session | **NOT RUN** |

Because rows 1–5 are not all executed on the final package, **no GO is claimed.** What turns this into a GO: unlock
the Mac; run rows 2 and 5 first (they exercise rows 1, 3 and 4's screens), then 4.

## Residual issues

* **P2** a managed return leg saved mid-match by a build before this one resumes without the prior goals (stalled tie
  flagged, backup is the way back); none in the owner saves.
* **P2** the debug/release divergence cause is unproved (guarded, not fixed).
* **P2** `TieStalled` is derived twice (Rust `stalled_ties` for the log and owner scan, TypeScript for the bracket note):
  a projected flag would remove the copy; named for epic #589.
* **P3** the German "Runde" and Italian "turno" for a tie are generic; a native reader should confirm tr, ru, cs, id, zh-CN.
* `the_market_reaches_its_historical_targets` (forced with `--include-ignored`) fails as documented since ALPHA6.1:
  an owner-decision test (the 30-place list holds loaned-out seniors); it is `#[ignore]`d on purpose.

## Pushes

The commits since the public baseline `19cbc554` are scanned (no database, replay, secret, owner name, e-mail or
absolute home path in added lines; the only private reference is the engine's git URL and rev, already public in
`Cargo.toml`). Pushing them to a dedicated audit branch is within the user's stated authorisation. **The engine commit
`e950fd95` is NOT pushed:** a fresh checkout of the audit branch cannot resolve the new pin until the private engine
repository receives `rc30/aggregate-tie`; that push needs the owner's approval and is requested in the hand-over.
