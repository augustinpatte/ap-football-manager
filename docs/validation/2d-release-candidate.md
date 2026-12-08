# RELEASE14 — the 2D release candidate: acceptance, performance, packaging, distribution boundaries, owner guide

> **Historical report.** Moved from `docs/APFM_RELEASE14_2D_RELEASE_CANDIDATE.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner, who will do the final acceptance himself, and the independent source auditor.

Baseline `bfe0c978cd640b002b85cafa029b56e4e1ff2c73`; production code commit `d7023c47` (every gate below names the commit it ran on; the later commits change only one ignored test, `eec81ab4`, and documents).
Companion: `docs/validation/final-2d-hardening.md` (what changed and why). **The game is 2D only; no 3D work was done.**

## 0. Verdicts

| Area | Verdict | Reason |
|---|---|---|
| Economic policy | **GO** | one authoritative envelope, ~0.2 of revenue in every class, reconciled in 60 of 60 season ends of the final careers; volume consequences described (BETA13 §1.4) |
| Long-term market equilibrium | **CONDITIONAL GO** | the cash → envelope link is cut; paid-transfer volume still rises late in the FM24 careers; cash accumulates by design |
| Continental competition integrity | **GO** | 120 of 120 editions (three competitions × ten seasons × four FM24 careers) drawn, played, completed with a champion, none ever refused; a missed edition is now recorded and fails a harness rule |
| Population and registration | **GO** | 0 clubs over the senior limit by registration or by commitments, any season, in 6 careers; the population flow reconciles in 120 of 120 stretches |
| Persistence | **GO** | 60 of 60 season-end saves reloaded identical in content **and** competition order; an older-build save loads, plays 60 days, finishes a watched match once and round-trips |
| Frontend reliability | **GO** | 3 638 tests; the listed synchronisation cases guarded |
| Scouting experience | **CONDITIONAL GO** | the screens render with real projections in every audited state; the journey was not driven in a browser |
| Transfer experience | **CONDITIONAL GO** | same; the 14 backend journeys pass |
| Live 2D match experience | **CONDITIONAL GO** | 427 component tests and the Rust journeys; **not mounted in the visual harness, never seen in a window** |
| Visual coverage | **CONDITIONAL GO** | 18 pages × 4 states; six screens named as not covered |
| Performance | **CONDITIONAL GO** | quiet-machine backend numbers measured (§3); FM24 career creation 9–112 s by club; a three-month fast-forward ≈ 28 s on the generated world; the native window and the application's start-up were not measured |
| macOS build and packaging | **CONDITIONAL GO** | arm64 `.app` and a plain DMG built from the committed tree, checksums below; ad-hoc linker-signed only, not notarised, not Gatekeeper-accepted; Tauri's own DMG script fails without Finder |
| Native macOS validation | **NOT VERIFIED** | no display or assistive access; the owner does it (§7) |
| Active-league (multi-region) generated worlds | **NO GO** | **P1, pre-existing**: wages reach 3× their budgets and 297 of 440 clubs end in debt by season 10 (§2, §8) |
| **Combined 2D release candidate** | **CONDITIONAL GO — for the owner's local acceptance in the default scopes (FM24 and the generated world with its default simulated clubs); not for distribution, and not for a multi-region generated career** | no known P0; one known P1 in an optional configuration; native validation outstanding |

## 1. B1 — integrated acceptance at the final code commit

### 1.1 Commits and gates

| Gate | Commit it ran on | Result |
|---|---|---|
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check` | `eec81ab4` (also `11273017`) | clean |
| `cargo test --locked --workspace --no-fail-fast`, `APFM_WORLD_JSON` and `APFM_WORLD_DB` set (a byte-identical copy of the source database, SHA-256 `36b6908c…439f7`) | `11273017` (production code identical to `d7023c47`) | **5 948 passed, 0 failed, 164 ignored** (183 test binaries) |
| `cargo test --locked --workspace --features mcp --no-fail-fast`, same environment | `d7023c47` | **6 036 passed, 0 failed, 164 ignored** |
| `cargo test --locked -p fm24-adapter -- --ignored` (the source-backed suites the default run leaves ignored: `data2_named_players` 10, `real_world_hierarchy` 1, `realism3_value_scale` 3, the two registry/career benchmarks) | `d7023c47` | **16 passed**, 0 failed |
| `old_saves_load_and_play_on` (ignored; a copy of the saves a build before this mission wrote) | `eec81ab4` | passed after the test was taught to ignore the never-saved top-up log (the first run failed on exactly that, not on the save) |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | `11273017`; `eec81ab4` for the root package | clean |
| `cargo clippy --locked --workspace --all-targets --features mcp -- -D warnings` | `11273017` | clean |
| `npm test` | `d7023c47` (two tests removed afterwards, see BETA13 §6) | **407 files passed, 1 skipped; 3 638 tests passed, 4 skipped** |
| `npm run build` (`tsc && vite build`) | `d7023c47` | clean |
| `npm run lint` | `d7023c47` | exit 0 (three pre-existing *info* diagnostics, `useSemanticElements`) |
| `npm run format:check`, `npm run knip` | `d7023c47` | clean |
| `npm exec --no -- vitest run src/i18n` (12 locales) | `d7023c47` | 10 files, 37 tests passed |
| `scripts/page-layout-check.mjs` | `0da3b1c7` | 16 of 16 |
| screen audit, populated × 2 sizes × 2 themes × 2 languages | `d7023c47` | 144 of 144 |
| screen audit, empty / loading / failed × 960×640 × 2 themes × 2 languages | `d7023c47` | 188 of 216 (the 28: failed refresh not announced, BETA13 §4) |

Between `11273017` and `d7023c47` only scripts changed; between `d7023c47` and `eec81ab4`, one ignored test. After the last functional correction (the pending-cash netting, `8f43daba`) every gate above was rerun except the two clippy runs on the
non-root crates after `eec81ab4`, which that commit does not touch.

### 1.1b Reviewers (run on `955df143`, read-only)

`i18n-auditor`: one finding (Turkish register of `errors.unexpectedRead`), **fixed**. `ui-accessibility-reviewer`: two nits, **not fixed** (the Settings switch's focus-ring offset uses the page colour on a card; the Settings back button has no token focus ring). `ofm-architecture-reviewer`: no blocking finding; a stale module doc and the `PotAdjustment` field doc were **fixed**; **not changed**: `transfer_envelope` and `EditionPhase` are `pub` where `pub(crate)` would do, the journal is scanned once per due country, `end_of_season/mod.rs` is over the file-length ceiling (pre-existing). `ofm-test-reviewer`: fix-removal runs killed 17 of the new tests; three vacuous tests (the unmount test of `usePlayersPage`, the loading-never-settles test, the double-click test) were **fixed or removed**; **open**: `MAX_TRADES` 6 → 12 is unpinned, the draw stress tests use wall-clock bounds, `renew_envelopes` for a promoted or relegated club is untested above the pure function, nothing asserts the harness rule is registered in `EVERY_DAY`, the fixture test checks presence not shape. `ofm-dedup-reviewer` was not run.

### 1.2 Ignored, skipped and unavailable tests

**Rust, 164 ignored in each run, all `#[ignore = "…"]` with a reason; none was run unless listed in §1.1.** By kind: measurement studies and calibration reports run by hand (`measure_*`, `report_*`, `p6_*`, `p61_*`, `economy_priced_before_the_rating_correction`, `what_a_career_costs`, `dormant_fixture_cost`, `frames_cost`, `fm24_workload_reference_study`, `thirty_season_markets_stay_populated_and_credible`, `probe_how_often_boards_turn_the_intake_away`, the benchmarks); the `mcp-e2e` end-to-end suite that needs the built application (`the_app_starts_and_answers_the_handshake`, `catalog_matches_the_live_server`, `a_headless_run_never_maps_a_window`, …) — **unavailable here, not run**; the source-backed suites of `fm24-adapter` (run, §1.1); `old_saves_load_and_play_on` (run, §1.1); `export_a_real_replay_for_the_viewer_validation` (writes a file for the viewer; not run).
**Frontend, 4 skipped tests in 1 file: `replayDerived.real.test.ts`** needs `APFM_REAL_REPLAY`, a real M12 replay JSON; none exists in this environment — **unavailable, not run**.
**Source-backed season-harness suites** (`fm24_*`, `europe4_continental`, `integration5_europe`, `data8_opening_registration`, …) return at once without `APFM_WORLD_JSON`: they were run **with** it set, so they are counted among the 5 948 and 6 036, not skipped (a run without it would have passed vacuously).

## 2. B2 — final career acceptance

The careers run on the release `career10` built from commit `8f43daba` (production Rust identical to the final code commit: every later commit touches tests, harness scripts, the frontend or documents only — `git diff --stat 8f43daba..d7023c47 -- src-tauri/crates/domain/src src-tauri/crates/engine/src src-tauri/crates/db/src src-tauri/src` prints nothing, and `ofm_core/src` differs only in the test modules (`league_phase/tests.rs`, one assertion)). Seeds 51–61 were never used to choose or tune anything; the policy and its constant were fixed before them (BETA13 §1.3, `~/apfm-scratch/beta13/POLICY_PREREG.txt`).

All six careers: **`C10_VIOLATION` 0, harness invariants clean, lifecycle clean, reloads identical 10/10, clubs over the limit 0, population flows 20/20, cash identity 10/10**; in the five FM24 and delegated careers each of the Champions League, the Europa League and the Conference League was drawn, played and completed with a champion in 10 of 10 seasons, with no draw ever refused (the generated world has no continental competition).

| career | permanent transfers per season (summer + winter) | free-agent pool at each season end | newgens in / retired out per rollover | envelope ÷ revenue, major (season 1 → 10) | clubs in debt per season | senior ovr p50 / p95 (s1 → s10) | system cash B (s1 → s10) | day ms p50 / p95 · window day p50 | rollover s (median) | save / load s (median) |
|---|---|---|---|---|---|---|---|---|---|---|
| final-elite-mancity | 324 231 234 157 189 220 291 374 405 481<br>(299+25 220+11 213+21 124+33 148+41 179+41 210+81 272+102 289+116 327+154) | 2822 3715 6089 6712 5553 4142 4613 4233 3323 2816 | 661/1534 1819/990 1200/2080 826/2268 654/2124 1881/1490 1263/1708 788/1599 670/1058 1853/918 | 0.14 → 0.20 | 8 16 17 13 13 11 8 6 3 3 | 72 / 83 → 74 / 84 | 12.2 → 52.0 | 241 / 784 · 541 | 5.9 | 2.8 / 1.2 |
| final-low-thionville | 372 310 271 222 216 159 264 258 422 625<br>(338+34 300+10 246+25 195+27 191+25 132+27 220+44 220+38 298+124 458+167) | 2856 3679 5997 6715 5571 4182 4737 4266 3312 2793 | 661/1542 1856/983 1161/2003 756/2246 632/2141 1940/1490 1311/1858 709/1547 682/1023 1807/932 | 0.14 → 0.19 | 10 14 15 16 12 10 8 7 4 2 | 72 / 83 → 74 / 84 | 12.2 → 50.8 | 244 / 728 · 523 | 5.6 | 2.7 / 1.3 |
| final-mid-westbrom | 277 273 207 178 217 217 256 320 403 609<br>(251+26 258+15 187+20 145+33 192+25 167+50 195+61 248+72 294+109 452+157) | 2830 3776 6001 6723 5592 4184 4624 4182 3346 2736 | 661/1529 1781/993 1179/2080 823/2232 656/2105 1888/1526 1276/1750 762/1535 660/1098 1760/916 | 0.14 → 0.19 | 5 15 14 14 11 9 6 5 6 5 | 72 / 83 → 74 / 84 | 12.2 → 51.2 | 260 / 888 · 662 | 5.9 | 3.0 / 1.4 |
| final-delegated-westbrom | 293 275 226 178 210 222 283 333 408 537<br>(267+26 258+17 212+14 152+26 174+36 180+42 209+74 257+76 338+70 382+155) | 2840 3620 6007 6694 5630 4148 4718 4179 3297 2752 | 663/1525 1847/979 1148/2050 773/2237 640/2100 1926/1562 1316/1799 738/1593 687/1070 1736/863 | 0.14 → 0.20 | 9 15 18 15 13 10 8 6 5 4 | 72 / 83 → 74 / 84 | 12.2 → 50.7 | 253 / 804 · 553 | 5.1 | 3.0 / 1.5 |
| final-gen | 44 40 240 343 305 194 123 107 128 98<br>(40+4 35+5 233+7 329+14 292+13 185+9 109+14 88+19 111+17 68+30) | 3288 2575 2763 3533 3827 3862 4173 4808 4855 4431 | 1399/978 1188/699 1703/732 1505/1075 1119/1127 929/1050 2047/1186 1580/1538 979/1435 904/1226 | 0.10 → 0.20 | 0 0 0 0 0 0 0 0 0 0 | 66 / 77 → 69 / 77 | 4.5 → 16.7 | 314 / 1402 · 917 | 1.8 | 3.0 / 1.0 |
| final-gen-everything | 97 58 117 113 46 20 9 7 10 13<br>(88+9 53+5 104+13 101+12 40+6 18+2 6+3 5+2 9+1 9+4) | 3238 2721 3282 4204 4540 4363 4241 5238 5164 4655 | 1376/1019 1103/774 1564/978 1396/1190 988/1290 897/1144 2137/1051 1574/1571 987/1448 883/1186 | 0.10 → 0.17 | 0 0 2 37 121 184 221 247 277 297 | 66 / 77 → 69 / 77 | 4.4 → -6.7 | 172 / 1842 · 1378 | 0.9 | 3.1 / 1.5 |


What each verdict column means (`scripts/beta13/final_checks.py`): `violations` counts `C10_VIOLATION` lines (harness invariants, lifecycle rules including *continental-editions-are-played*, the probe's own checks);
`reloads` are season-end saves to a real SQLite file, a discard of the game and a reload, identical in content **and** competition order; `over-limit clubs` counts clubs over the senior limit by registration or by commitments, any season;
`population` is the flow identity `opening + newgens + registry − retired − other = closing` per stretch; `cash identity` is "every posted kind named and Δcash equals the journal"; `continental` counts editions that ended with a champion.

What the careers do **not** prove: a career with no manager decisions is not the user experience. The `--delegated` career hands every duty of the manager's club to the assistant and the others leave the manager's club to the autonomous default; neither replaces a person
choosing, scouting, negotiating and managing matches. `user_club_moves_it_did_not_ask_for=0` in every season is the autonomy check of the human manager's club. The `--everything` generated career is the active-league control (every competition of the generated world simulated in full, not the dormant tier).

## 3. B3 — performance

Release builds, one process at a time on an otherwise idle Apple M4 (10 cores, 16 GB; load average 2–4, a dev server and a browser were closed), `apfm_realday`, `apfm_ff_bench` and `career10` of commit `8f43daba` (production code identical to the final one). **These are the game's backend, called directly (the same functions the application drives), not the application and not the window.** The mocked-browser figures are the dev server's, unminified, with a mocked IPC.

| Measure | Value | Source |
|---|---|---|
| Application start-up (process to window) | **not measured** (a launch in isolation starts, writes its data and exits cleanly; its latency was not timed) | — |
| Source-backed career creation (FM24, the harness path from the world JSON; the application loads an installed database instead) | **89 s** for West Bromwich on the idle machine; 9.5 s Thionville, 24.5 s West Brom, 49 s Manchester City when five ran together; CAREER10 recorded 12–112 s before this mission: it depends on the club and is unchanged by BETA13; **not optimised** (the brief allows only demonstrated severe bottlenecks; this is a one-time step behind a progress screen, but it is long) | `career10 … startup_s` |
| Generated-world career creation | 0.15 s | same |
| Daily advance, FM24 | p50 87 ms, p95 195 ms, max 281 ms; a transfer-window day p50 171 ms | `career10`, `apfm_realday` |
| Daily advance, generated world | p50 83 ms, p95 1.08 s, max 1.4 s; window day p50 334 ms | `career10` |
| What the screen then costs per day (FM24) | game clone 7–11 ms, JSON serialisation 32 ms, 44–47 MB of state sent per day (the webview's parse was not measured) | `apfm_realday` |
| Fast-forward 7 / 30 / 90 days (generated world) | 1.2–1.7 s / 7.2–7.7 s / **27.9 s** (the three-month "Simulate 3 months"), 310 ms a day; the same 90 days day by day 30.7 s | `apfm_ff_bench` |
| A whole season including its rollover (generated world, fast-forward) | 58.5 s (MISSION 4 recorded 43 s; the difference was not investigated: winter window, calendar and registry work were added since) | `apfm_ff_bench` |
| A season of days without the rollover (FM24) | 55 s then 64 s | `apfm_realday` |
| Season rollover | 4.6 s (FM24), 0.55 s (generated) on the idle machine; 5–9 s when several ran together | `career10` |
| Save / load (FM24) | 0.47 s / 0.33 s after one season (47 MB), 0.89 s / 0.43 s after two (65 MB); 2.0–3.0 s / 1.2–1.5 s after ten seasons (110 MB, concurrent runs) | `apfm_realday`, `career10` |
| Match simulation | included in the day figures (the batch engine); a live M12 match was **not** timed here | — |
| Main-screen navigation (mocked browser) | median 71–121 ms to first content on all 18 pages (maximum 473 ms on Youth) | `tab-audit` |
| 2D match responsiveness | **not measured** (needs the native window) | — |
| Memory | resident set 613 MB after one FM24 season, 125 MB for the generated world | `career10` |

Severe bottlenecks found: none that this mission fixed or caused. Worth the owner's attention, in order: FM24 career creation (9–112 s), a three-month fast-forward (28 s) and a season (58 s) on the generated world.

## 4. B4 — build and packaging

Built with `npm run tauri build -- --bundles app,dmg` at commit `d7023c47` on a clean tree (6 min 18 s, release profile: `lto = "thin"`, `codegen-units = 1`, `strip = "debuginfo"`). Tauri configuration inspected: product "AP Football Manager", version **0.3.0** (the same in `package.json`, `src-tauri/Cargo.toml`
and `tauri.conf.json`), identifier `com.apfootballmanager.app` (Tauri warns that an identifier ending in `.app` conflicts with the bundle extension; unchanged since the alpha), window 1280×800 (minimum 960×640), bundle targets "all", two bundled resources.

| Item | Value |
|---|---|
| Application | `~/apfm-migration/apfm-main/src-tauri/target/release/bundle/macos/AP Football Manager.app` (33 MB) |
| Executable | Mach-O 64-bit **arm64 only** (no Intel slice); SHA-256 `3be03fbe91bf8d874b4a517d7a129d6c0d921a7704dabb0e629be38b026be86f` |
| Info.plist | `CFBundleIdentifier` com.apfootballmanager.app, `CFBundleShortVersionString` / `CFBundleVersion` 0.3.0, `LSMinimumSystemVersion` 10.13 |
| Installer | `~/apfm-scratch/beta13/release/AP Football Manager_0.3.0_aarch64.dmg` (17.8 MB, UDZO, `hdiutil verify` valid), SHA-256 `0b819910ccc2010ba5c8c661714bc7425243c0769754b4786a874310ea759565`. **Tauri's own DMG script (`bundle_dmg.sh`) failed** (it lays the window out through Finder, which this session cannot drive); the DMG here is a plain `hdiutil` image of the unchanged `.app` plus an `/Applications` link, with no custom window layout. It lives outside the repository and the git-ignored `target/`; rebuild it with the commands in §9 |
| Signature | **ad-hoc, linker-signed only** (`flags=0x20002(adhoc,linker-signed)`, no Team ID, `Info.plist=not bound`, `Sealed Resources=none`); `codesign --verify --deep --strict` fails ("code has no resources but signature indicates they must be present"), as in the alpha. **Not Developer-ID signed, not notarised, not stapled; Gatekeeper was not tried.** No signing credential was touched and nothing was published |
| M12 engine | linked statically as a Cargo git dependency pinned to `apfm-match-lab` revision `28f34b10d4fe7cadacc0030acaaa0cd1aa9fdf5f` (`ofm_core/Cargo.toml`): no sidecar, no separate resource. A clean checkout needs access to that repository |
| Runtime resources | `Contents/Resources/data/default_names.json` (SHA-256 `81e006f6…`) and `default_nations.json` (`5a12958d…`), byte-identical to the repository's; both are also compiled in with `include_str!`, so a bundle with the folder deleted still starts (tried, isolated) |
| Database location and access | the app writes under its own app-data folder; in the isolated launch every write went to the throw-away root (`sync_info.json` appeared there), "no protected folder changed", **the source `world.db` byte-identical** (SHA-256 `36b6908c…439f7` before and after) |
| Fresh installation | an isolated launch starts with nothing and creates its folder: passes |
| Existing saves | a save written by a build before this mission loads, migrates, plays 60 days, finishes a watched match once and round-trips (§1.1); new fields are `#[serde(default)]` (the continental `missed_editions` is absent from old saves and, when empty, from new ones) and no SQL migration was added |
| Isolated launch and shutdown | `scripts/gui-validation/run-isolated.sh --binary … --smoke 25`: starts, wrote its data into the isolated root, exited; **a launch is not a GUI test (§6)** |
| Missing or invalid resource | the bundled data files removed: starts. An invalid definitions file is covered by a unit test (`definitions.rs`) |

## 5. B5 — what is, and is not, in the package

**The package contains no Football Manager data and no personal data.** Verified on the built `.app` and checked by `src-tauri/tests/distribution_guard.rs` (part of the default test run, which passed):

* the bundle holds exactly five files (the executable, `Info.plist`, `icon.icns` and the two JSON resources above); no `.db`, `.sqlite`, `.csv`, `.jsonl` or `.xml` file; no world, no save, no portrait;
* the executable does not contain the SHA-256 of the owner's `world.db`, and the repository tracks no `world.db` or FM24 world file (`git ls-files`);
* the credential-like strings in the binary (48 matches of "token", "secret", "password") are TLS handshake labels and dictionary words from dependencies, no secret;
* **the binary embeds 594 paths under the build machine's home directory** (`/Users/<user>/.cargo/registry/…` and `…/git/checkouts/…`, from panic locations in dependencies). It is not a secret but it names the account: build with `RUSTFLAGS="--remap-path-prefix=$HOME=/build"` before any public release (not done here: it would change the artifact this document checksums).

What is supplied separately by the owner: the FM24 world (read from the player's own save by `apfm-import`, never bundled, `NOTICE-APFM.md`); the player's saves and settings. The generated world needs nothing and works without any imported database (the generated-world careers above ran with `APFM_WORLD_JSON` unset for their world).
No asset with an unestablished licence was added in this mission. **Nothing here bypasses a data or asset licence, and nothing publishes anything.**

## 6. B6 — native GUI sign-off

**NOT VERIFIED.** No native macOS window was operated, by me or by any earlier agent, in this mission either: the session has no display or assistive access to the Tauri window. A process launch is not a GUI test; a mocked Chrome render
(144 + 204 + 34 cases, BETA13 §4) is not a native GUI test; a Rust command journey is not a native GUI test. No native GO is claimed. The owner keeps the final acceptance (§7).

## 7. B7 — the owner's guide

Written so that the owner does **not** repeat a two-season career four times to look at themes and languages: light/dark, English/French, 960×640 and 1440×900 and the UI scales are rendered automatically (BETA13 §4, 348 cases) and the long-career runs repeat the
rollovers, registrations, windows and reloads. What follows is what automation cannot establish: whether it is clear, responsive, good to look at, and whether the real window and the real IPC behave.

### 7.1 Build and launch

```bash
cd ~/apfm-migration/apfm-main
git rev-parse HEAD                                   # the commit you are accepting
npm ci                                               # never `npx biome`: see CLAUDE.md
scripts/gui-validation/run-isolated.sh --world-db ~/apfootballmanager/data/world.db
#   builds the real engine, launches the app with every persistent write redirected to a throw-away folder,
#   and afterwards proves your real saves and world.db did not change.
# or the release bundle built for this candidate (§4), launched from Finder or:
open "$HOME/apfm-migration/apfm-main/src-tauri/target/release/bundle/macos/AP Football Manager.app"
```

### 7.2 Recommended club

**West Bromwich Albion** (FM24, Championship, reputation 647): mid-table, promotion and relegation matter, both transfer windows are live. For the match journey use **Manchester City** (European football, a full squad). The constrained case is **Thionville** (Ligue 3, 0.2 M: the registration limit and refusals are what you will meet). The generated world is the control.

### 7.3 Essential checklist (about 60 minutes, one career)

Tick, with the build's commit, the date and a screenshot for anything that is wrong.

1. **Launch and start.** The window opens at a sensible size; "New game" and "Load game" read clearly; start West Bromwich. The dashboard opens on the club; Home shows the preseason status; **the sidebar never goes blank**.
2. **Every tab once.** Home, Inbox, News, Squad, Tactics, Training, Staff, Scouting, Youth, Finances, Transfers, Global market, Schedule, Competitions, Manager, Settings. Each shows a screen, never a raw `be.error.…` key, never half a table. Resize to the smallest window once: nothing is cut off, no sideways scroll.
3. **Squad and a player.** Open the squad, sort, filter, open a player, go back. *The list is where you left it* (this was fixed in BETA13). Read the profile: facts are facts, estimates are ranges.
4. **Scouting.** Send a scout to a player; see *who is scouting whom*, the progress and when it finishes. Open a finished report: what is known and what is estimated is obvious; nothing hidden is revealed. Shortlist two players, compare them, open a negotiation.
5. **Transfers.** Bid within budget; bid above it (a readable refusal in your language); answer a counter-offer; agree a signing while the window is closed (it says **when** he registers; money and squad change once on that date). Sell a player. Renew a contract. Check the squad, finances, inbox, player profile and Transfer centre all agree afterwards.
6. **An interactive 2D match.** Prepare it (formation, the eleven, set pieces), kick off, **pause**, make a tactical change, make a substitution, resume. Each order must *visibly acknowledge* and apply once. Understand without help when you must pause to give an order. Play to a card or an injury if you can. At full time read the report; return to the career. The score on the pitch, in the report, in the table and in the schedule is the same, once.
7. **Spectator and delegated.** One match each: both finish, one result.
8. **Save, quit, reload.** Save; exit to the menu; load. Same date, club, eleven, table, inbox, finances. Save twice quickly; try to load while a day is simulating (one save; the load waits or is refused with a reason).
9. **January window.** Continue to January. The dashboard names the open window; a club in need shops, a settled club does not flood the market; nothing is paid twice.
10. **Season rollover.** Play to the end of the season: the end-of-season screen, awards, the new calendar, aged squads, European football for the clubs that qualified, promotion or relegation announced. Continue works; you are still employed.

How it *feels* is the point: tell me what was slow (anything over a few seconds that is not a whole-season step), unclear, ugly or surprising.

### 7.4 Extended checklist (once, not four times)

* Look at **three** screens in dark mode and in French (Squad, Finances, the match). The automated audit covers all 17 screens in both; you are checking taste.
* **Career creation** with the generated world and with the FM24 world: club choice, the manager form, the world database step — *not visually validated by the audit*.
* **Match preparation, the live 2D pitch, the post-match report** at 960×640 and at full screen — *not visually validated by the audit*; check the pitch, player names, formation slots and the authoritative score during play.
* **Staff**: the overview, the budget and the candidate search — *not rendered by the audit* (its projection lives in the command crate).
* **Player profile, advanced statistics card** — *not rendered by the audit*.
* A failed refresh on Squad, Tactics, Training, Competitions, News or Manager shows the last known data without saying the refresh failed (P2, BETA13 §4): if you ever see stale data, say so.
* The UI scale (Settings): small and extra-large once.

### 7.5 Reporting a defect

1. `git rev-parse HEAD` and whether it was the isolated dev run or the release bundle.
2. The world (FM24 or generated), the club, the date in the game, the seed if you know it.
3. The exact clicks from a fresh `run-isolated.sh` launch (a scratch career is cheap).
4. A screenshot; the console (`Cmd+Option+I` in a dev build) if a toast or a blank screen appeared.
5. Save the career *before* the step if you can. Do not send a personal save; the scratch folder's save is enough.

### 7.6 Sign-off

A person fills in: name, date, commit, platform, what was covered, the defects filed. Only then may the journey be called natively verified.

## 8. Known issues

**P0: none known.**

**P1 (one, pre-existing, optional configuration).** In a generated world whose every competition is simulated in full (the new-game screen's "simulated regions"), the AI clubs' wage bills grow to three times their wage budgets and the world goes bankrupt: 297 of 440 clubs in debt at season 10, system cash −6.7 B, paid transfers 97 → 13 a season. The baseline `bfe0c978` shows the same (294 clubs), so BETA13 did not cause it and the envelope policy does not cure it. The default scopes are unaffected (the same world with its default 20 simulated clubs ends with none in debt, wage/budget 1.00). **Not fixed; the root cause was not isolated** (under full simulation wages outgrow budgets that move at most +10 % a year). Recommendation: until it is fixed, do not enable more than the default simulated clubs in a generated career, and investigate the AI renewal and signing path under full simulation (`ai_contracts`, `contract_wage_policy`) with `career10 generated 10 <seed> --everything` as the reproduction.

**P2.**

* A failed refresh on Squad, Tactics, Training, Competitions, News, Manager and Staff keeps the last data without saying so (BETA13 §4).
* Six screens were never rendered by the visual audit: staff overview, the player profile's advanced statistics, career creation, match preparation, the live 2D match, the post-match report.
* FM24 career creation takes 9–112 s by club (unchanged); a three-month fast-forward ≈ 28 s and a season ≈ 58 s on the generated world.
* Fields with six or more clubs of one association (never seen in UEFA) can still be refused; they are recorded and bounded (BETA13 §2.4).
* Paid-transfer volume falls 19–46 % under the new envelope; clubs in debt peak 1–3 higher in the middle seasons (one seed each).
* The bundle is arm64 only, ad-hoc signed, not notarised, embeds the build machine's home path; the DMG is a plain `hdiutil` image (Tauri's script needs Finder).
* A deal agreed and waiting to register when the rollover renews the envelope reserves its *cash* from the allowance but not its transfer-budget fee: if the new envelope is smaller than that fee, the deal fails to register for budget (a notified failure, never a silent one). Rare (the rollover is outside the windows), not traced to a test (architecture review).
* `npm run lint` reports three pre-existing *info* diagnostics (`useSemanticElements` in the Global Market) and exits 0.

**Native macOS validation: NOT VERIFIED** (§6). Anything the owner finds in the window is unknown until then.

## 9. Reproduction

```bash
cd ~/apfm-migration/apfm-main && git checkout apfm/main            # the commit named in the delivery message
npm ci
# Rust gates (the source-backed ones need the scratch world and a BYTE-IDENTICAL COPY of world.db, never the original)
export APFM_WORLD_JSON=~/apfm-scratch/alpha6-world/apfm-fm24-2026.json APFM_WORLD_DB=~/apfm-scratch/world-copy.db
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace --no-fail-fast
cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace --features mcp --no-fail-fast
cargo test --locked --manifest-path src-tauri/Cargo.toml -p fm24-adapter -- --ignored
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --workspace --all-targets --features mcp -- -D warnings
npm test && npm run build && npm run lint && npm run format:check && npm run knip && npm exec --no -- vitest run src/i18n
# visual audit (dev server in another terminal: npm run dev)
node scripts/page-layout-check.mjs
node scripts/balance11/tab-audit.mjs --states populated --sizes 960x640,1440x900 --shots <dir>
node scripts/balance11/tab-audit.mjs --states empty,loading,failed --sizes 960x640 --shots <dir>
# careers (release; run_career.sh copies the binary first)
(cd src-tauri && cargo build --release -p season-harness --example career10)
scripts/balance11/run_career.sh <out> src-tauri/target/release/examples/career10 <label> fm24:fm-c-439 10 55
scripts/balance11/run_career.sh <out> src-tauri/target/release/examples/career10 <label> generated 10 59 --everything
python3 scripts/beta13/final_checks.py <out>/<label>.stdout ; python3 scripts/beta13/career_table.py <out>/<label>.stdout
python3 scripts/beta13/compare_economy.py <baseline.stdout> <candidate.stdout> <label>
# performance (idle machine)
(cd src-tauri && cargo build --release -p season-harness --example apfm_realday --example apfm_ff_bench)
src-tauri/target/release/examples/apfm_realday fm-c-439 2 out.json --seed 12
src-tauri/target/release/examples/apfm_ff_bench 12 shipped 2
# the bundle, then a plain DMG
npm run tauri build -- --bundles app
hdiutil create -volname "AP Football Manager" -srcfolder <folder holding the .app and an /Applications link> -format UDZO out.dmg
# isolated launch (proves your real saves and world.db are untouched)
scripts/gui-validation/run-isolated.sh --binary "<app>/Contents/MacOS/openfootmanager" --smoke 25 --world-db ~/apfootballmanager/data/world.db
```

Retained in `~/apfm-scratch/beta13/`: `POLICY_PREREG.txt` (the rules written before the evaluation seeds), `base/` `dev/` `eval/` `final/` `everything/` `quiet/` (every career log), the `career10_*` binaries (each under its own name), `matrix*/` (screenshots of every case), `perf/`, `release/` (the DMG), `gate-*.log`.
