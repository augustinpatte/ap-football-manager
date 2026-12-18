# RC29 release-quality acceptance

Branch `rc29` (from `apfm/main` `2bb92a8b`). Save schema **v081** (one additive migration; was v080),
world revision 11, private engine pin `ca04f05d` unchanged (`Cargo.toml` and `Cargo.lock` untouched).
Local owner acceptance only: this document does not describe the candidate as publicly
distributable, and nothing here is notarised, uploaded or published.

## Decision: **NO GO for owner play**

The hard decision asks for the required native core journeys to be *operated*. They were not. This
session had no way to drive a macOS window (no computer-use or accessibility tool was available to
it), and the brief says a genuine inability to operate the native window is NOT GO. Everything below
was verified through the library, the repository gates and Chrome rendering the page harness; **none
of it was verified in the packaged application**. Five of the audit's findings are fixed and proved
as far as those layers go; the rest of the brief is open, listed in "Not done".

The narrow step that would unblock a GO: a session or person able to operate the packaged
`.app` (permission to drive it through accessibility automation, or an attended run) to run the
first-use journey, the save/quit/reopen journey and the timing runs listed under "Not done".

## What was found and fixed

Each fix was written test-first and seen failing for the stated reason; where a test could not be
made to fail on the old code it says so. The five repository reviewers (architecture, test quality,
i18n, accessibility, duplication) were run on the branch diff, and their material findings were
fixed and the tests they found weak were rewritten (final commits on the branch).

| # | Defect (from the audit unless marked *found here*) | Fix | Proof |
|---|---|---|---|
| 1 | **P1 save acknowledgement.** An older save's success marked a later change clean; save-and-quit could close over a change the file never held. | `save_game` returns the career and revision it wrote (`SavedStamp`); the store's `saveCareer` clears "dirty" only when the shown state is at or below that revision, the career matches and no revision-less inbox edit landed meanwhile; Save & Quit and Save say so (translated alert) instead of closing or flashing "Saved". `exit_to_menu` clears the career atomically only if it is still at the written revision (`clear_game_if_at`), otherwise refuses with `be.error.saveSupersededByLaterChange`. The journal bookkeeping after a write no longer advances the revision. | `src/store/gameStore.saveCareer.test.ts` (9), `src-tauri/src/application/saving/tests.rs` (5), Dashboard tests. Mutation controls: removing the guard fails 3 store tests; an exit that always clears fails the exit test; a revision-bumping bookkeeping fails the "a save is not a change" test. |
| 2 | **Browsing must not upgrade a career.** Listing, the metadata backfill and the index rebuild migrated unopened old saves (a `.pre-v063.bak` appeared beside them); a new game from a save rewrote its source. | `GameDatabase::inspect` (read-only connection, no backup, no migration; refuses newer or self-contradicting files); an older honest save is listed as it is; `new_game_from_save` loads from a scratch copy and refuses an unusable source with its own reason. | `crates/db/tests/save_browsing_is_read_only_tests.rs` (5): byte-and-hash comparison of the folder before and after. Red on the old code: the file was migrated, a `.bak` appeared, the source was rewritten. |
| 3 | **Docs gate failed on a case-sensitive filesystem** (passed on macOS). | The checker matches each path segment against the directory listing, so it is case-exact on every host; the e2e fixture names the real `docs/README.md`. | `scripts/check-doc-links.test.mjs` (5), including a wrong-case path, link and directory segment. These fail on the old checker on macOS; on Linux the old checker already rejected the path, so there they only guard the new one. |
| 4 | **Three overflows** (Youth Academy 1182 > 960; Transfers budget cards clipped; Tournaments History tab) and **a fourth found here** (set-piece taker icon squeezed to 0 px at 1280×800, German, extra large). | Youth: a hidden `sr-only` header escaped an unpositioned scroller. Transfers: budget cards were shown by a *window* breakpoint though the sidebar takes a third of the window; now container-relative and wrapping. Tournaments: tabs wrap. Set piece: the stats wrap under the name in a narrow column (never hidden) and the icon cannot shrink. | All four reproduced in Chrome before and pass after. Component tests pin the classes and fail on the old components (jsdom has no layout; the browser gate is the real check). |
| 5 | **Stored replays showed the wrong sides** (*found here*): a replay opened from the schedule is given no home ids and halved the roster, so on a real engine replay (18 vs 23 players) it read "14 home · 8 away", three away starters drawn as home. | The kick-off frame (eleven a side, home first) and the sides the events name decide the split (`inferHomeRosterSize`); explicit ids still win; a self-contradicting document claims nothing. | `m12Replay.test.ts`, `M12ReplayViewer.test.tsx`; on the real replay the gate reads 11 / 11 and, with the fix removed, 14 / 8. |
| 6 | **Career passes pooled** across incompatible definitions (a classic chain-of-play log and the managed engine's every-pass count), including in the loading fallback. | One rule files a match's passes under a definition (`TeamMatchStatsRecord::player_pass_family`), used by the season rows, the fold and the career line. Folding old seasons now keeps minutes, completed and attempted per definition (schema v081); a team line is kept while a kept player line still needs it. The overview carries the career's passes *by definition* plus the count no definition can claim; the card shows each definition on its own line, a measured zero as `0 / 0` with no rate, unmeasured as absent. The fallback makes no rate. | Tests at every layer (domain, ofm_core, command, card) with swapped tags, an unknown definition, a measured zero, a transfer, folded-equals-unfolded, three definitions in one fold with distinct numbers (killed by an index slip). v081 has an upgrade test from a real v080 save and a distinct-value round trip. |
| 7 | **Concern lockout and farming.** The lockout was read from the 20 newest replies; the same standing grievance paid +2 trust every 14 days; the command carried no career, club or grievance identity. | A `ConcernLock` per (player, kind of grievance) decides ("answered lately", then "already answered"); it ends when the grievance is seen to settle, changes kind, the player leaves, or a new appointment starts. The command carries what the screen showed and refuses a stale or other-career answer without writing (revision included). Locks are in the saved dynamics (old saves load with none). | `dynamics/actions/tests.rs`, `commands/dynamics.rs`, `concern_lock_reload_tests.rs`, `DressingRoomTab.test.tsx`; 25 further answers do not release a lock; a stale career token changes nothing. |

Also changed: the unsaved-changes dialog is now the shared `Dialog` (role, name, focus on open, Escape =
Cancel); the two training sentences set as HTML escape their interpolated values (hardening: built-in
keys cannot be overridden by a world package).

## Verification (final tree)

Commands run from the repository root on this Mac (macOS, arm64, Rust 1.95.0, Node 26.12.1):

| Gate | Result |
|---|---|
| `npm run build` (tsc + vite) | exit 0 |
| `npm run lint` / `format:check` / `knip` | exit 0 (lint reports the same 6 pre-existing infos as the audit) |
| `npm run check:docs` | exit 0, now case-exact |
| `npm test` | 455 files passed, 2 skipped; **3,985 passed**, 10 skipped (the audit's baseline was 452 / 3,949; the skipped are the real-replay tests) |
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | exit 0 both |
| `cargo test --locked --workspace` (default) | **6,715 passed, 0 failed, 179 ignored** |
| `cargo test --locked --workspace --features mcp` | **6,781 passed, 0 failed, 179 ignored** |
| Layout gate, 23 harness pages × 6 windows (960×640, 1280×800, 1440×900; normal and extra-large; en/fr/de; light and dark) + 4 Global Market extras = 144 cases | **144 / 144** on the final tree. The first full run, before the harness had real answers, was 111 / 144: 33 failures, 32 of them missing fixtures and one real layout defect (the set-piece icon). |

Not run: the ignored tests (179 ignored by design, including the FM24 real-source and engine
adapters and the real-replay suites; the harness exporters were run by hand), a clean authenticated
checkout with an empty Cargo home, the repository's release CI workflows (no push was made, so no
workflow ran on this SHA).

### The page harness is not the product

The layout gate mounts the real React pages in Chrome on **answers produced by the real backend
commands** for a disposable generated career (60 days on delegation, 679 results, real analysis,
dressing room and a real M12 replay), written by ignored tests with provenance
(`export_the_answers_of_a_disposable_played_career`). Home, club choice, analysis, dressing room and
live match were previously unanswered fixtures and could not pass; they now do. It is still a
browser rendering a page harness, not the macOS WebView and not the packaged app.

## The candidate package (built, not operated)

`~/apfm-scratch/rc29/release/AP-Football-Manager_0.3.0_arm64.dmg`: a **new** installer; the GAMEPLAY28.1
installer (`34830a98…`) and every earlier one were not touched.

| Item | Value |
|---|---|
| SHA-256 | `dccb2b77fb5fa450f64a2ef8b53cb8e1815e97da5f08ea8914f51d93cbd3418e` |
| Size | 18,841,247 bytes (app 35 MB) |
| Built from | commit `d87adab8` with a clean tree (`git status --porcelain` empty); its only difference from the functional commit `b675fb86`, on which every gate above ran, is this report |
| Binary-reported revision | the source digest `cc555faac55704c0` is in the binary (menu footer `CC555FA…`); the WebView logs `v0.3.0-nightly · d87adab` at startup |
| Checks | `hdiutil verify` valid; ad-hoc signature verifies (**not notarised**); Mach-O arm64 only; the bundle holds `Info.plist`, the executable, the signature resources, two data files (`default_names.json`, `default_nations.json`) and the icon: no database, save or engine source; 0 occurrences of a home-directory path in the binary |
| Smoke launch | started with a temporary `HOME`: ran 10 s, created its own data folder, loaded the WebView, logged its startup line and answered `get_settings` and `get_active_game`; stopped by its PID. **A launch is not an acceptance test**: no window was operated |
| Owner data | both owner saves and the world database were not opened, copied or touched by this work |
| Rollback | **back up the whole app-data folder before the first launch.** A save opened by this build is upgraded to v081 (one additive migration) and the GAMEPLAY28.1 build, at v080, cannot read it back. Earlier installers are intact |

## Not done (open, in priority order)

These are the brief's own requirements that this session did not deliver. None is claimed.

1. **Native macOS operation** of the packaged executable: first-use journey from empty app-data
   (create manager, generated world, choose club, tactics, staff, market, transfer, match, save, quit,
   reopen, load), optional import, file chooser, exports, close/reopen, keyboard/VoiceOver focus,
   resize. *Blocker: no tool to drive a macOS window in this session.*
2. **Timings and memory on the Mac** (launch, creation, load, navigation, Continue, fast-forward,
   save, replay; p50/p95; a long session) and the previous-build comparison.
3. **Workstream 5 studies and investigations:** the managed neutral-identity control, the assisted-talk
   anti-exploit study and the extra-time replay suite on the frozen protocol; the debug/release first
   difference with the pinned private engine; release-checkpoint proofs (half-time orders,
   substitution, resume, extra time/penalties, rapid retries, corrupt checkpoint). No private-engine
   change was made or needed for what was done.
4. **Workstream 1 product features:** a visible backup/recovery and duplicate-save workflow, making a
   migration backup's purpose and version discoverable, and handling of insufficient disk / inability to
   make a backup. (Browsing and copying no longer modify a source; the safety is in place, the in-product
   workflow is not.) Real SQL save and fresh-process reload *after the race* in a packaged process, and
   both owner saves' disposable copies, were not run.
5. **Workstream 2 round trips** through the real UI for incoming offers and approvals, registration,
   comparison and exports, newcomer/leader actions, job search and unemployed fast-forward; fixtures
   remain mocked for those flows.
6. **Workstream 3 breadth:** the Data Hub, universal comparison and CSV/text exports already read the
   family-aware rows, but were not re-audited surface by surface; the real recording/save/reload
   fixture for both engines with extra time was not built.
7. **Workstream 4:** leader departure versus demotion to reserves/youth; the exchange-off verification
   and legacy-plan cleanup; the midseason-dismissal calendar drift (not investigated).
8. **Release safety:** `tauri.conf.json` still has `csp: null`. It was examined, not changed: a policy
   cannot be proved compatible without running the WebView. The capability set is small (`core:default`,
   window destroy/close/title, dialog open/save/message, opener, log); the asset protocol is scoped to two
   app-data folders. `npm audit --omit=dev`: `react-router` (high; six advisories, all about server-side
   rendering, redirects or cross-origin handling that a client-only in-memory router does not expose) and
   `i18next` (moderate, a deep-merge denial of service over the app's own resources). Not upgraded here
   (a dependency change needs its own full regression); `cargo audit` is not installed. Three
   `dangerouslySetInnerHTML` sinks exist: the saves list escapes its value; the two training sentences now
   do.
9. The documentation status pages (`release-acceptance.md`, installation and rollback guide, About /
   build revision) were **not** updated; they still describe schema v080 and the previous build.

## Known limits of what was fixed

- An answer given to a concern in the 14 days before upgrading to this build is not remembered by the new
  lock (at most one extra answer per such grievance).
- A grievance that settles and returns within one week keeps its lock until the next weekly look.
- Passes folded before v081 have no recorded definition: they are counted as "no recorded definition" and
  the headline figure is withheld for those players, not guessed.
- An older, unopened save is listed with blank manager and club names until it is opened (the names need
  the current schema).
- A save with a hot rollback journal left by a crash cannot be recovered by the read-only listing
  connection; whether that hides it from the list was reasoned about, not tested.

## Duplicates accepted for the epic (#589)

`sides_with_passes` is computed in the fold and in the season join; `ScratchDir` hand-rolls what
`tempfile::TempDir` does; `inspect` and `open_save` share a version/layout preamble; one inline
`game_meta` query serves the read-only listing; the playability export loop appears twice in the
harness exporter. None is a second copy of a game rule.

## Evidence

Private (not in the repository), under `~/apfm-scratch/rc29/`:

- `harness/`: the disposable career's real command answers (8.6 MB) and its real M12 replay (97 MB).
- `evidence/overflows-before/` and `overflows-after/`: the three audit overflows as screenshots.
- `evidence/layout-matrix-final/`: all 144 final-tree screenshots; `evidence/real-answers-pages/`: analysis,
  dressing room, club choice and live match rendered on real answers.
- `evidence/final-gates.log` (every command and exit code above), `final-sweep2.log`, and the first sweep's log.

Screenshots are of the page harness in Chrome, not of the native window.
