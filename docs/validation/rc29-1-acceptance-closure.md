# RC29.1 acceptance closure

Branch `rc29-1-closure`, from `apfm/main` `19cbc554` (RC29). Save schema **v081** (unchanged: nothing
here needed a migration; the two new persisted fields are `serde(default)` values in JSON that
already existed). Private engine pin `ca04f05d` unchanged (`Cargo.toml` and `Cargo.lock` hold the
same git source). World revision 11. macOS arm64 only; nothing here is notarised, uploaded or
published, and no push was made.

## Decision: **NO GO for owner play**

This session found and fixed a real P1 that RC29 never saw because RC29 never operated the app, and it
operated the packaged app natively for the first time. The persistence lane is closed with proof. The
brief's GO rule asks for *every* mandatory packaged-app journey and every correctness gate to have run;
several did not. They are listed individually under "Not run" and are not claimed. A separate
**PUBLIC DISTRIBUTION NOT AUTHORIZED / NOT READY** status holds regardless (ad-hoc signature, private
engine, world data licences: unchanged from RC29).

What would turn this into a GO is short and specific (see "What remains"): the native match journey
with a half-time save and resume, the real-UI market/registration/job round trips, the managed-engine
studies, the calendar-drift reproduction, and one more review pass on the last fixes. None of them
needs the owner.

## The RC29 "native blocker" was not a blocker

RC29 reported that no tool existed to drive a macOS window. Measured here, on the owner's Mac:

| Check | Result |
|---|---|
| Host / session | Apple M4, macOS 27, arm64; Aqua session owned by the same user as the shell |
| `AXIsProcessTrusted()` from a compiled helper run in this session | **true** |
| `osascript` System Events: list processes, read windows | works |
| `osascript ... click at {x,y}` | refused (-25211): `osascript` itself is not trusted for synthesized input |
| Synthesized mouse and keys from the compiled helper (CGEvent) | works, once the app is frontmost |
| WKWebView content in the AX tree | invisible until `AXEnhancedUserInterface = true` is set on the app element (a supported opt-in); then the real DOM (headings, buttons, text fields, checkboxes) is readable and `AXPress` works for most controls |
| Screen Recording (`screencapture`, `CGPreflightScreenCaptureAccess`) | **not granted** to the host (VS Code): no screenshots; evidence is AX-tree text, file contents and logs |
| Screen lock | the screen locked once mid-run (`CGSSessionScreenIsLocked`); native work paused until it was unlocked; a process-scoped `caffeinate -d -i` was used afterwards. Nothing was bypassed and no setting was changed |

One control did not respond to `AXPress` (the country picker opener in Create Manager) and did to a
real click. Whether that is a VoiceOver defect was not established (the press may have toggled a list
the AX tree did not show); it is recorded as an open question, not a finding.

The tools (`axd`, `axinput`, the runner scripts) live in `~/apfm-scratch/rc29-1/tools` (private).

## Acceptance register

States: PASS (evidence in this mission, or inherited with an unchanged contract), FAIL, BLOCKED,
NOT RUN. A harness PASS is never transferred to native.

### A. Persistence and lifecycle

| # | Requirement | RC29 | Now | Evidence |
|---|---|---|---|---|
| A1 | The app must not close over a change the file does not hold: window close, Cmd+W, Cmd+Q, Save & Quit, explicit discard | open (P1 suspected) | **PASS (native)** | See "The close boundary" |
| A2 | Backend, not a frontend cache, makes the decision; barrier tests not sleeps | open | **PASS** | `application/saving/tests.rs` (18), `close_guard` tests (5), `match_effect` tests (4); 15 mutation controls killed (across this report) |
| A3 | Hot rollback journal: recoverable career stays discoverable; no repair on browse; never hide | open (reasoned only) | **PASS** | `db/tests/hot_journal_listing_tests.rs` (5) on a real crash image |
| A4 | Copy-based reads include sidecars; busy/disk/permission is not "corrupt" | open | **PASS** | same file; `classify_open_failure`; index not persisted after a transient failure |
| A5 | In-product backup, duplicate, restore as new career, bounded retention, failure leaves no partial file | not built | **PASS** (tests, and natively for backup/duplicate/restore) | `save_recovery_tests.rs` (7), `save_backups` unit test, native run below |
| A6 | Older unopened careers show real names without upgrading, or say why not | open | **PASS** | `save_browsing_is_read_only_tests.rs`; native list showed names |
| A7 | Both owner saves: browse, duplicate, back up, upgrade to v081, a full season, save, close, fresh reopen, invariants; originals unchanged | not run | **PASS (library, copies)** | "Owner copies" below |
| A8 | Rollback: an untouched previous-schema copy opens in the previous DMG | not run | **PASS (native)** | "Rollback" below |
| A9 | Cmd+Q from the **Dock menu**, logout, shutdown | n/a | **NOT COVERED** | they call `terminate:` directly; `forbid(unsafe_code)` rules out hooking it; auto-save is the mitigation |
| A10 | Classic (non-interactive) live match in progress when closing | n/a | NOT RUN | a classic live session is not checkpointable; unchanged from before, not re-examined |

### B. Matchday, statistics, engine

| # | Requirement | Now |
|---|---|---|
| B1 | Real managed-engine neutral-identity control | **NOT RUN** (frozen study not executed) |
| B2 | Psychology interaction / assisted-talk anti-exploit study | **NOT RUN** |
| B3 | Debug-vs-release determinism root cause | **NOT RUN** this session. Inherited from GAMEPLAY28.1: release identical on rustc 1.95.0 and 1.99.1; debug differs; bisect says identical iff opt-level 3 with `debug-assertions == overflow-checks`; cause unproved. The pinned engine source has no `cfg(debug_assertions)` and one `debug_assert!`. A checkpoint from another build is refused (`world_digest`) with a translated restore notice. The shipped build is release only. **Bounded, not explained** |
| B4 | Release match-checkpoint matrix (kickoff, half-time orders, substitution, extra time, penalties, rapid double actions, corrupt checkpoint) | partly: library tests exist (`match_effect`, `interactive_match`); the new `save_and_close_during_a_running_match` test stores a running match; the full matrix was **NOT RUN** |
| B5 | Real exported extra-time replay inspected | **NOT RUN** |
| B6 | Mixed-mode statistics across a season, exports re-read | **NOT RUN** (RC29's definition-aware fold and tests stand) |

### C. Management defects

| # | Requirement | Now | Evidence |
|---|---|---|---|
| C1 | Leader demoted to academy/unregistered is not a departure | **PASS** (fixed) | red on old code: `a_leader_moved_out_of_the_senior_list_has_not_left_the_club`; retirement and loan each noted once |
| C2 | Concern lock: ends the day a grievance settles; legacy answers count for their own fortnight; no farming | **PASS** (fixed) | `actions/tests.rs`; 5 mutation controls killed; `locks_since` round-trips through SQLite |
| C3 | `EXCHANGE_ENABLED = false` and legacy plans cleaned safely | **PASS** | const assert test `the_exchange_is_switched_off_in_the_game`; `a_changed_situation_cancels_the_plan_safely`; unchanged code |
| C4 | Midseason-dismissal calendar drift with imported staggered calendars | **NOT RUN** (not reproduced, not investigated) |
| C5 | Real incoming offers, registration, job offers, delegated recruitment through the real UI | **NOT RUN** |

### D. Package, native journeys

| # | Journey | Now |
|---|---|---|
| D1 | Clean first start, creation of a generated world, club choice | **PASS (native)**: created through the real window; 1–3 s world creation |
| D2 | Imported world, invalid import rejected, file chooser | NOT RUN |
| D3 | Language change (English, French, long/RTL) | NOT RUN |
| D4 | Management: market/offers/registration/team selection/dressing room/Data Hub/exports/jobs | NOT RUN (the sidebar's 18 pages were only navigated by the performance run, which reads headings and does not exercise their actions) |
| D5 | Classic and 2D match, substitution, half-time talk, post-match, replay; half-time save and resume in a new process | **NOT RUN** (a driving attempt reached July 4 and stalled on Continue; not resolved) |
| D6 | Save/continue, Cmd+Q, cancel, discard, reopen, list, load, duplicate, backup/restore | **PASS (native)** |
| D7 | Both owner saves operated in the packaged app | **NOT RUN** (library journey only) |
| D8 | Performance budget and extended session | **PASS within the frozen budget; the "extended session" part is PARTIAL**: see "Performance" |
| D9 | VoiceOver, keyboard focus return, scaling, 1280×800 resize | NOT RUN (the dialog's role/name/buttons were observed through AX; no VoiceOver run) |

### E. Release hygiene

| # | Requirement | Now |
|---|---|---|
| E1 | CSP instead of `csp: null` | **PASS with limits**: policy set and pinned by tests; the packaged WebView ran under it through the menu, creation, club choice, the dashboard (18 pages × 10 rounds × 3 launches), Load Game and the recovery panel with **zero** `[csp] blocked` log lines. Limits: no screenshots (fonts, portraits and layout not seen), and the violation logger was not shown to fire (no negative control) |
| E2 | npm production audit | **PASS**: 0 vulnerabilities after `react-router-dom` 7.18.8 and `i18next` 26.7.2 (targeted bumps) |
| E3 | Rust advisory audit | **PARTIAL**: 18 → 3 vulnerabilities; see "Dependencies" |
| E4 | Docs: status, install/migration/rollback, About/build | partly: this report, `SAVE_SYSTEM_DESIGN.md` closing/recovery section, `release-acceptance.md` pointer; About shows the commit already (`v0.3.0-nightly · <sha>`) |
| E5 | Final DMG built from a clean commit, verified | **PASS (local package)**: see "Package identities" |
| E6 | Five reviewers on the final diff, re-review of fixes | **PARTIAL**: all five ran; findings fixed (below); the last fix commits were not re-reviewed by an agent |

## The close boundary (A1/A2)

**Reproduced on the RC29 package** (`dccb2b77…`, operated natively): with a live career whose state
was newer than its file, **Cmd+Q ended the process with no prompt**. The log showed no save and the
file still held the creation date. The frontend guard (`onCloseRequested` in the Dashboard, a second
one in the match screen) never saw it, because macOS's own Quit calls `terminate:`, which sends no
window close and no refusable exit request.

**The design** (all in the backend):

- `StateManager` keeps a `SavedMarker`: career token, state revision, interactive-match progress (clock,
  commands, orders, events, assistant) and a revision of the stats lines (which carry none). The marker
  is built in the same lock hold that encodes the checkpoint, and stored only after the file is written.
- `application::saving::close_session(ifSaved | save | discard)` is the one boundary. `ifSaved` and the
  clean case of the guard clear the career **under the game and match locks** only when the live state
  equals the marker; `save` repeats save-then-compare (four passes at most, after pausing a running
  match), then reports `be.error.saveSupersededByLaterChange`; `discard` is only ever the player's choice.
  After `closed`, a late write finds no career.
- Rust intercepts the window's close request, and the application menu's Quit is replaced by the app's own
  item with the same Cmd+Q (so it reaches the guard). One global dialog (`AppCloseGuard`) asks:
  Save & Quit / Quit Without Saving / Cancel. It ignores Escape while an attempt runs and returns focus
  to a choice if the attempt ends without closing.
- The Dashboard's and the match screen's own guards were removed; their scenarios moved to the backend
  tests and `AppCloseGuard.test.tsx`.

**Race proof** (controlled barriers via the existing `after_the_snapshot` seam, no sleeps):

| Scenario | Test |
|---|---|
| clean-looking screen plus an unseen accepted write | `a_clean_looking_screen_cannot_close_over_a_write_the_file_does_not_hold` |
| write lands after the snapshot, during Save & Quit | `save_and_close_keeps_a_write_that_outran_the_first_snapshot` (file read back from SQLite) |
| every save outrun | `save_and_close_gives_up_without_closing_when_every_save_is_outrun` |
| failed save | `save_and_close_does_not_close_when_the_file_cannot_be_written` |
| repeated close | `a_repeated_close_is_harmless` |
| active match checkpoint | `play_after_a_save_is_an_unsaved_change…`, `the_marker_records_the_progress_of_the_checkpoint_it_was_taken_with`, `save_and_close_during_a_running_match…` |
| stats appended outside the game revision | `stats_appended_after_a_save_are_unsaved_changes` |
| different career | `a_marker_of_another_career_clears_nothing` |
| a freshly created or opened career | `a_career_installed_with_its_save_is_saved…`, `an_opened_career_that_was_not_touched_closes_without_a_question` |

Mutation controls (each removed one guard in a copy and the named test went red, then was restored):
`IfSaved` always clearing; save-close clearing without the marker; the marker ignoring the stats
revision; the install not noting the career saved; the guard never waiting; progress ignored in the
marker; and the frontend Escape-while-busy.

**Native proof**, first on the interim candidate (`82819cde…`, commit `9899b969`) and then **repeated
step for step on the final DMG** (`ddbd3ec3…`, commit `f28fa3f9`, banner `F28FA3F`), which gave identical
observations:

| Step | Observed (AX tree, file contents, process) |
|---|---|
| Create a career, press Continue (date moves June 1 → 2, file still June 1), **Cmd+Q** | process alive; dialog `UNSAVED CHANGES` with SAVE & QUIT, QUIT WITHOUT SAVING, CANCEL |
| Cancel | dialog gone, process alive, dashboard and date unchanged |
| **Cmd+W** and the **red close button** | the same dialog both times |
| Cmd+Q → Save & Quit | process exits; file `game_date` is June 2; the runner's isolation check: no protected folder changed |
| Fresh process, Load Game, load | dashboard date June 2 |
| Cmd+Q on that untouched load | exits at once, **no prompt** |
| Continue (June 3), Cmd+Q → Quit Without Saving, relaunch, load | June 2 (the discard dropped only the unsaved day) |

## Hot journal and the read-only listing (A3/A4)

`crash_image` (test support) starts a write transaction on a disposable copy of a real career that is
large enough to spill the page cache, changes real rows, then copies the file and its journal while the
writer is still inside its transaction: exactly what a killed process leaves. On the RC29 code, all three
tests failed: the career **vanished from the rebuilt list and the reduced index was persisted**, and
`load_game` said "not found". Now `GameDatabase::inspect` looks at a recovered *copy* when a journal is
pending, copies carry their journal, and a lock, permission error or full disk is "could not be read
now", never "corrupt"; the index is not persisted while a career is transiently unreadable. The
committed state is distinguishable from the torn one in the fixture (a reader that ignores the journal
reads "Torn"), and removing the sidecar copy fails the two listing tests. Disk-full itself cannot be
simulated safely here; a read-only target folder stands in for it (no partial file, source intact).

## Backups, duplicates, restore (A5)

Snapshots use SQLite `VACUUM INTO` (the committed state), proved readable and integrity-checked under a
temporary name, then renamed. Manual copies live in `saves/backups/`; ten are kept per career; only the
oldest *usable* ones beyond that go, never the newest, never an unreadable one, never the automatic
upgrade copy. Duplicate and restore install a **new** career with its own id (identity rewritten before the
file takes its name). The Load Game screen has the panel (Back up, Duplicate, Restore as new career, each
copy described by kind, date and schema). Native run on the candidate: Back up → "Backup made of …";
Duplicate → "Created … (copy)"; Restore as new career → "Restored as … (restored)"; three careers
listed; the files exist under the isolated root.

## Owner copies (A7) — redacted

Both original saves were copied to private scratch; copy hashes equalled the originals. Originals'
SHA-256 (saves, index, world JSON) are identical before and after every step of this mission
(`evidence/owner_fingerprints_{before,after}.sha256`).

| | Career 1 | Career 2 |
|---|---|---|
| Schema found | v74 | v75 |
| Browse (index present and rebuilt from nothing) | listed with manager and club names; file byte-identical | same |
| Duplicate, back up | original byte-identical; backup usable at the old schema | same |
| Open for play | upgraded to v081; one automatic copy kept at the old schema | same |
| A full season in the career's own delegation setting | completed in 217 days; fixture ids, pairings, standings and world invariants clean | 219 days; clean |
| Save and close through the one boundary, reopen in a fresh manager | equal to what was live (persisted fingerprint) | equal |
| Duplicate independent; upgrade copy restores as a new career | yes | yes |

This is the ignored test `owner_copy_journey` (library, not the packaged app). The packaged app was **not**
operated on the owner copies (D7).

## Rollback (A8)

The automatic copy of career 1 (still v74) was placed in a clean isolated root and opened in the previous
build (the GAMEPLAY28.1 DMG, `34830a98…`, schema v080): listed, loaded to the dashboard in 2 s; the
previous build upgraded only its sandbox copy to v080; the source copy's hash was unchanged. The guidance
is in `docs/SAVE_SYSTEM_DESIGN.md`.

## Management fixes (C1/C2)

- **Leader demotion.** `leader_departures` read "still here" as "on the senior list", so a captain sent to
  the academy or left off the 30 places was announced as having left. It now means "the club's player and
  not retired"; loan, sale and retirement are each one event and one note, and a free demotion is none.
- **Concern locks.** A lock ended only at the weekly look, so a grievance that settled and returned within
  the week stayed locked; and an answer from before locks existed lived only in the display record. A
  daily release ends locks the day the grievance is seen to settle; `locks_since` marks when locks began
  and an earlier answer still binds for its own fortnight. Nothing new is paid: a standing grievance stays
  locked through thirty daily ticks, trust unchanged. Known edge: an old-build answer dated the very day
  tracking starts is not counted (at most one extra answer).

## Security and dependencies (E1–E3)

- **CSP** set in `tauri.conf.json` (`default-src 'self'`; scripts `'self'` only, no eval; styles
  `'self' 'unsafe-inline'` because the UI sets 79 inline style attributes; images from the app, `data:`,
  `blob:` and the scoped asset protocol; connections only to `ipc:`; objects, frames closed). A separate
  `devCsp` allows the dev server. The app logs `securitypolicyviolation` events as `[csp] blocked …`.
  Verified on the packaged app with the limits in E1. Capabilities unchanged (small set); asset scope unchanged; the two `dangerouslySetInnerHTML`
  sinks escape their values.
- **npm production audit: 0 vulnerabilities** (was 3: react-router, i18next). The full `npm audit` still
  reports 8 in development tooling (vite, vitest, undici, zod, nanoid, semver); none ship in the app (the
  bundle is static output). Not upgraded here; a dev-tooling decision.
- **Rust (`cargo audit`, 1662 advisories): 18 → 3 vulnerabilities.** Patched by targeted update:
  serde_json, url, zstd (+safe/sys), tokio, rustix, cookie; and `zip` 2 → 9 (six advisories), adapted
  deliberately: zip 9 returns entry names as a `Result`, so a non-UTF-8 name is now refused during package
  extraction instead of used. (The package reader already did its own zip-slip, symlink and size checks and
  never called `ZipArchive::extract`, so those advisories were not on a used path either.) **Remaining:**
  `libsqlite3-sys` 0.30.1 (RUSTSEC-2026-0459, the bundled SQLite C library; patched at ≥ 0.39 = a rusqlite
  major upgrade, not attempted: SQLite opens only the player's own save files and files they choose to
  import), and `rmcp` 2.1.0 ×2 (the optional `mcp` feature, **not in the shipped build**). 15 further
  warnings are unmaintained/yanked notices (chrono, unic-*, proc-macro-error…; `glib` is Linux-only).
  No blanket ignore was added.

## Gates

| Gate | Result |
|---|---|
| `npm run build`, `lint` (6 pre-existing infos), `format:check`, `knip`, `check:docs` | exit 0 each |
| `npm test` | 458 files passed, 2 skipped; **3,986 passed**, 10 skipped |
| `cargo fmt --check`, clippy default and `--features mcp` (`-D warnings`, `--locked`, all targets) | clean |
| `cargo test --locked --workspace` (default) | **6,760 passed, 0 failed**, 180 ignored, 193 result groups (RC29: 6,715 / 179) |
| `cargo test --locked --workspace --features mcp` | **6,826 passed, 0 failed**, 180 ignored, 193 result groups (RC29: 6,781 / 179) |
| FM24 source-backed and adapter ignored suites | **NOT RUN** this session |
| 12-locale gates (`vitest src/i18n`) | pass (inside `npm test`) |
| Layout matrix 144/144 | **NOT RE-RUN** (no browser harness run; the new panel/dialog were not in it) |

Ignored tests are the repository's own (real-source, adapters, replay suites, the owner-copy journey,
which was run by hand against copies as described above).

## Reviewers

All five repository reviewers ran on the branch diff. Material findings and what was done:

| Reviewer | Finding | Disposition |
|---|---|---|
| Architecture | marker's match progress read in a second lock hold (could claim more than the file holds) | **fixed** (progress taken with the encode); property test |
| Architecture | Save & Quit outrun by a running match | **fixed** (match paused first); test |
| Architecture | `MatchProgress` missed the assistant flag; catch-all classified permission errors as corrupt; duplicate `save_id` window; listing cost under the save mutex; stats revision bumped only before | **fixed** each |
| Test quality | hot-journal fixture did not distinguish torn from committed; install-saved wiring unpinned; legacy rule only half pinned; guard route untested; vacuous locale test; picker never exercised; weakened SavesList assertions | **fixed** each; 3 more mutation controls |
| i18n | Quit label one language behind; French "backup" = "save"; Czech phrasing | **fixed** |
| Accessibility | Escape during a busy attempt dismissed the dialog; focus lost when choices disable; no per-row restore name; live region mounted with its text; busy only dimmed | **fixed** (status line with focus, per-row description, persistent status region) |
| Duplication | second verified-copy implementation; the `.bak` name encoded twice; `copy_active_save` plain copy; save-entry type in three places; notice markup repeated | type centralised; the rest **accepted for epic #589**, listed below |

Not re-reviewed by an agent: the final commits (`d751733a`, `30114744`, `f28fa3f9`), whose findings were
each backed by a new mutation-checked test instead.

**Duplicates accepted for #589:** `snapshot_to` vs `copy_verified_backup`; the pre-upgrade file-name rule
(`game_database.rs` writer, `save_backups.rs` lister); `report.rs::copy_active_save`'s plain `fs::copy`;
the `SaveEntry { schema_version: … }` literal at seven sites; the inline error-notice markup.

## Package identities

| Item | Value |
|---|---|
| Final package | `~/apfm-scratch/rc29-1/release/AP-Football-Manager_0.3.0_arm64.dmg` |
| SHA-256 | `ddbd3ec3f802338ee56c22a717f39f1abdaea85e9cd914f533b7bf1b127b8752` (19,057,822 bytes) |
| Built from | commit `f28fa3f94f5ffb21a214235b6a9a0bf3ddadae50`, `git status --porcelain` empty at build time. The commit that adds this report differs from it by documents only |
| Engine pin | `apfm-match-lab` `ca04f05d4536f1b02484cab5e047a4ae5f5d0ccd` (git dependency, `Cargo.lock` source unchanged) |
| Schema / world | save v081; world revision 11 |
| Binary-reported revision | the WebView logs and the menu footer show `v0.3.0-nightly · f28fa3f` / `F28FA3F` |
| Checks | `hdiutil verify` valid; `codesign --verify --deep --strict` passes; **ad-hoc** signature (`TeamIdentifier=not set`); `spctl` rejects it (not notarised, as expected); Mach-O arm64 only; the bundle holds `Info.plist`, the executable, two data files, the icon and the signature resources: no database, save, engine source or credentials; 0 occurrences of the home directory in the binary. Three strings match "Real Madrid" in the binary: the compiled-in FM24 club-name mapping tables (public names; the RC29 package has the same three), not owner data |
| Rollback DMGs, untouched | GAMEPLAY28.1 `34830a98…` (schema v080), RC29 `dccb2b77…`, and every earlier installer; the interim candidate `82819cde…` is kept in `release-B/` |
| What this is not | not notarised, not Developer-ID signed, not uploaded, not tagged, not published; the private engine and the world data licences are unchanged blockers for any public build |

## Performance (D8)

Protocol and budget were written **before** measuring (`evidence/perf_protocol_FROZEN.md`). One
instrument bug was found after a first partial run (the latency timer read 0 ms for a change seen on its
first poll); that run's numbers were discarded unread as results, the timer was fixed, and the protocol,
inputs and budget were not changed. Inputs: generated Demo world, no backstory, first offered club,
isolated roots, default settings, window 1280×800, M4 arm64, quiet machine; three launches of each build,
interleaved (baseline = the RC29 DMG, candidate = the final DMG). Resolution of the timer is one AX tree
walk, so latencies are upper bounds.

| Metric | Baseline (RC29) | Candidate (final) | Ratio | Budget |
|---|---|---|---|---|
| Launch → main menu readable | 0.63–0.66 s | 0.39–0.40 s | 0.6 | ≤ 1.25 |
| World creation (START CAREER → club list) | 1.09–1.20 s | 1.11–1.22 s | 1.01 | ≤ 1.25 |
| Club chosen → dashboard ready | 0.87–0.97 s | 0.87–0.89 s | 0.95 | ≤ 1.25 |
| Continue, 60 presses: p50 / p95 | 213 / 257 ms | 216 / 264 ms | 1.01 / 1.03 | ≤ 1.25 / ≤ 1.5 |
| Page navigation, 537 navigations: p50 / p95 | 46 / 167 ms | 46 / 169 ms | 1.00 / 1.01 | ≤ 1.25 / ≤ 1.5 |
| Main-process RSS, after round 1 → round 10 | 716–850 → 311–586 MB | 848–871 → 501–539 MB | growth 0.58–0.64 | ≤ 1.20 |
| Peak main-process RSS | 785–854 MB | 850–872 MB | 1.02 | ≤ 1.25 |
| Crashes, frozen windows (> 5 s), `[window] Uncaught`, `[csp] blocked` | 0 | 0 | | 0 |

(Each series lost one navigation to a 20 s wait for a heading that cannot change: pressing Home while on
Home; the same in both builds, excluded.) **Not met:** the "extended native session with repeated
navigation **and matches**": each run was about two minutes, with no match played; RSS covers the app
process only (the WebView's content process is separate and was not measured); the world was generated, not
the imported FM24 world; managed-fixture and replay startup were not timed; save latency was not timed.

## Not run, and what remains

Individually, not hidden: B1–B6 (engine studies, the checkpoint matrix, replay, mixed-mode statistics),
C4 (calendar drift), C5 (real-UI market, registration, job and delegated-recruitment round trips), D2, D3,
D4, D5 (native match, half-time save and resume), D7, D9, the FM24 and layout gates, and a final agent
re-review. These are the brief's own requirements; none is claimed.

## Residual risks

1. Quit from the Dock menu, logout and shutdown bypass the guard (A9). Auto-save is the only mitigation.
2. The debug/release determinism cause is unproved (B3); the shipped build and its checkpoint refusal
   are bounded, not explained.
3. A classic live match in progress cannot be saved; closing mid-match drops it (the career keeps its
   pre-match state). Unchanged, not re-examined.
4. Bundled SQLite advisory (E3) until a rusqlite major upgrade.
5. The native evidence is AX-tree text and file contents; no screenshots exist (no Screen Recording). Visual
   regressions, fonts and layout under the new CSP are unobserved.
6. The measured performance is of a generated world, not an imported FM24 world.

## Evidence (private, outside git)

`~/apfm-scratch/rc29-1/`: `evidence/` (fingerprints before and after, `cargo audit` logs, owner-copy
journey log, gate logs, mutation logs, the frozen performance protocol), `release/` (candidate DMG,
`package.out`), `release-B/` (the interim candidate), `tools/` (native driver). The RC29, GAMEPLAY28.1
and earlier DMGs are untouched.
