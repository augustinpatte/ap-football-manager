# Release acceptance (consolidated)

> **Superseded for the current state (19 December 2026):** see [`rc30-final-release-closure.md`](rc30-final-release-closure.md).
>
> **Superseded for RC29.1 (18 December 2026).** This page describes the 8 December
> release candidate and is kept for its gate record. The current state is
> [`rc29-1-acceptance-closure.md`](rc29-1-acceptance-closure.md): save schema **v081**, a backend-decided
> close boundary, in-product backup/duplicate/restore, and a **NO GO for owner play** with the exact
> list of what was and was not run. Nothing here is a public-distribution claim; the only package is an
> ad-hoc-signed local arm64 build.

*8 December 2026. The one page to read first: the current state, the exact tested commits, every gate and its result, the reviewers' findings, what was skipped, the artifacts, and what is still open.*

**Written for:** the owner, deciding whether to start the next 2D playtest, and the next maintainer.

## Verdicts

| Area | Verdict | Basis |
|---|---|---|
| Continental draw and scheduling reliability | **GO** | Root cause found and fixed; 1,242 witnessed feasible fields, 800 ranked fields, impossible set, golden fast-path equality ([continental-draw-reliability.md](continental-draw-reliability.md)) |
| Long-career competition completion | **GO** (one caveat) | Four careers × 30 European editions, none missed. The exact Ligue 3 failure could not be reproduced, so that one career is matched by club and seed, not by trajectory |
| Match-report and accessibility corrections | **GO** | Extra time read from the recorded match, not a threshold; screen-reader team names; per-instance ids; drift guards. Reviewer findings fixed (below) |
| Financial, registration and persistence integrity | **GO** | Harness invariants clean in every career; save/reload fingerprints identical 50 of 50; CLOSURE21's financial guard untouched; old saves load (tests) |
| Repository structure and renamed files | **GO** | 214 files moved or renamed (133 reports, 59 harness examples and tests, 22 script files), as moves only, with a complete map |
| Documentation and broken-link checks | **GO** | `npm run check:docs` clean; in CI |
| Future AI co-author metadata configuration | **GO** | Repository setting in place; the next commits carry none |
| Historical contributor cleanup feasibility (not executed) | **CONDITIONAL**: possible, not done | Cause is 38 commits' primary author, not the trailers; plan written, awaits the owner ([plan](../development/historical-metadata-cleanup-plan.md)) |
| Licence and upstream attribution preservation | **GO** for local use; **a decision is open before any public build** | Upstream history, licence and notices intact; the private, unlicensed M12 engine blocks a public distribution claim |
| Integrated automated acceptance | **GO** | Every automated gate passes on the final functional tree (table below) |
| Local macOS package | **GO** | arm64 `.app` and `.dmg` built from the final functional commit, ad-hoc signed, checksum valid, bundle audited, isolated launch clean, world revision 11 installs safely with and without histories |
| Native owner acceptance | **NOT VERIFIED** | **Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.** |
| Combined readiness for the owner's next 2D playtest | **CONDITIONAL GO** | Everything that can be checked without the native window passes; the condition is the playtest itself |

## Tested commits

| | |
|---|---|
| Baseline | `0138e6beb3c8568c9ef2606131ca56bdc59b6dae` (CLOSURE21) |
| Accepted M12 dependency | `apfm-match-lab` `06d59fb17a69223f52f71f04fa9e4324321fc4a3`, unchanged (`Cargo.toml` and `Cargo.lock` identical to the baseline) |
| Match-report corrections | `a462a936` |
| Future-commit attribution setting | `9b9b857f` |
| Continental draw fix | `f0ebe619` |
| Repository reorganisation (moves only) | `fcbd5d1d` |
| Reviewer fixes | `07364821`, `7e19a7e6` |
| Migration restored | `390b3511` (a checksummed SQL migration the reorganisation had touched; the guard test refused it) |
| **Final functional commit** | `7e19a7e66859a009a9776e956ab82715dc73f5fe` (the gates ran on this tree: its `src` and `src-tauri` are identical to the earlier commit `a6a54591`, which the first gate runs and the package were taken from before a local re-split of unpublished commits renumbered it) |
| Documentation commits | after the functional commit; they change no code |

## Gates, on the final functional tree

All run from the working tree at `7e19a7e6` with a clean `git status` apart from untracked documentation.

| Gate | Command | Result |
|---|---|---|
| Rust format | `cargo fmt --all -- --check` | pass |
| Rust lint, default features | `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass, 0 warnings |
| Rust lint, `mcp` feature | the same with `--features mcp` | pass, 0 warnings |
| Rust workspace, default | `cargo test --workspace --locked --no-fail-fast` (183 result groups) | **6,223 passed, 0 failed**, 170 ignored |
| Rust workspace, MCP | the same with `--features mcp` | **6,311 passed, 0 failed**, 170 ignored |
| FM24 source-backed suites (scratch copy of the revision-11 `world.db` and world JSON) | `cargo test --release --locked -p fm24-adapter -p season-harness --no-fail-fast` (91 result groups) | **437 passed, 0 failed**, 104 ignored; no `SKIPPED` output |
| FM24 adapter ignored suites | `cargo test --release --locked -p fm24-adapter -- --ignored` | **16 passed, 0 failed** |
| Continental lifecycle and calendar | in the workspace runs: the `league_phase` suite (the corpora, the golden fast path, the edition check), `continental_lifecycle`, `continental_competitions`, `foreign_calendar`, `generated_calendar` | pass |
| Financial, population, squad-floor, registration | in the workspace runs (`squad_floor_seasons`, `finance_flows`, `financial_stability`, `opening_registration`), and the harness invariants in every career | pass; 0 non-observer violations |
| Save compatibility and migrations | `db` suite (incl. `shipped_migrations_are_never_edited_in_place`, which caught one edit and was satisfied by restoring it), `a_pot_adjustment_saved_before_its_reason_was_kept_still_loads`, `a_state_saved_before_pot_adjustments_loads_and_writes_the_same`, the managed-match fixture drift test | pass |
| Frontend suite | `npm test` (includes the M12 replay viewer and view tests) | **423 files, 3,742 tests passed**, 10 skipped (2 files) |
| TypeScript and production build | `npm run build` (`tsc && vite build`) | pass |
| Format, lint, dead code | `npm run format:check`, `npm run lint`, `npm run knip` | pass; lint has 6 pre-existing infos (`role="group"`); knip has 2 pre-existing configuration hints |
| Locales | `npm exec --no -- vitest run src/i18n` (12 locales) | 10 files, 37 tests passed |
| Documentation links and paths | `npm run check:docs` | pass (2,244 files scanned) |
| Visual and layout | `node scripts/page-layout-check.mjs` against the dev server in headless Chrome | **16 of 16** cases (960×640 to 1440×900, normal and xlarge scale, en and de) |
| Long careers (draw acceptance) | `long_career_study` × 5, see [continental-draw-reliability.md](continental-draw-reliability.md#matched-long-careers) | 120 European editions drawn and played in four careers, none missed; generated world clean |
| Review | five read-only reviewers | below |

A first run of the Rust workspace caught the migration edit (one failure) and a source-backed run was stopped by me when the disk fell to 1.6 GB; the build output was removed and both were re-run to completion. A stopped run is not counted.

## Reviewers

Five read-only reviewers ran on the diff since the baseline. All substantive findings were fixed and re-verified (commits `07364821`, `7e19a7e6`).

| Reviewer | Verdict | Findings and what became of them |
|---|---|---|
| Architecture | no boundary, layering or save-compatibility violation | Low: a misleading doc on the proof error's club (fixed); stale `exchanged_club_id` doc (fixed); silent early exit in the layout replay (a `debug_assert`); test-only knobs public (`edition_check` made crate-private; `DrawStrategy` stays public and documented because the harness measures with it); the extra-time rule mirrored in the frontend (a shared contract file, tested both sides) |
| Test quality | **three P1s, all fixed** | The production exact-fallback route, the edition-check wiring and the engine-to-stored-report flag each survived a mutation. Now each has a test that fails without it (re-run: all three killed). Also: a brute-force oracle for the pot layout (200 small fields) and for the exact search with two opponents per pot; edition-check controls one per scenario with the unreachable faults said so; corpus mix asserted; wall-clock assertions removed. The wiring test found a real defect: a refused edition kept the table it had just built (fixed) |
| Deduplication | two real duplicates and two weak guards | Home/away grouping copied three times (now `HomeAwayRule::group_of`/`group_count`); `rank_distance` copied (one home); date parsing through the schedule helper; the record-origin guard is an exhaustive match; the extra-time contract. Left, by design: the association-cap rule restated in the repair search, the exact search and the verifier (different algorithms; the verifiers are deliberate independent oracles) |
| i18n | no blocking defect; the new key is in all 12 locales with real translations | Russian and Turkish wording changed to match their neighbours (fixed) |
| Accessibility | tab and panel ids were still static; the round digest still announced bare numbers | Both fixed (per-instance ids with a two-report uniqueness test; the digest names its teams, and the names are now required props). Not changed, pre-existing and in a folder not yet on the finished list: `text-[10px]` labels, raw palette classes, tab buttons without a focus ring or arrow-key handling (P3) |

**Red before green.** Each defect fix has a test that fails without it: the pot layout (3 tests red with `relax` neutralised), the exact fallback (2 red), the production fallback route (1), the edition-check wiring (1), the engine-to-stored-report flag (1), the extra-time rule (the stoppage-time tests red against the old `> 90`), the migration (the existing guard caught it). The mutations were applied in place and restored; `git status` was clean afterwards.

## Skips and what was not run

- **Native macOS GUI:** not operated. A packaged app was launched in isolation (below) and the layout harness was run in headless Chrome; neither is native acceptance.
- **MCP end-to-end smoke** (`mcp-e2e --test smoke`, 10 tests): `#[ignore]`d, they need a built MCP binary and a display and are run by the nightly job. Environmental skip; the rest of `mcp-e2e` (24 tests) passed.
- **Ignored studies:** 170 tests in the workspace are long measurement studies marked `#[ignore]`; they are run on demand, not as a gate.
- **Browser journeys and screenshots of real pages:** not re-driven; the `post-match-audits` scripts need a live match and were not run.
- **The exact Ligue 3 trajectory of CLOSURE21:** not reproducible (draw report §2).
- **The careers were not re-run on the very last commit** (`7e19a7e6`), only on `f0ebe619`; what changed after is tests, a shared rule and the state a refused edition keeps, all covered by the suites above.

## Artifacts

> **Newer build.** The package of 10 December 2026 (ambitious recruitment, squad meetings, talks and press conferences; migration v076) is recorded in [delegated-recruitment-and-manager-interactions.md](delegated-recruitment-and-manager-interactions.md#8-package). The build below is its rollback.

Built from the source tree of `7e19a7e66859a009a9776e956ab82715dc73f5fe` (identical `src` and `src-tauri` to `a6a54591`, which was HEAD when it was built; the working tree held only documentation and a formatting fix to `scripts/check-doc-links.mjs`, neither in the bundle), engine `apfm-match-lab` `06d59fb17a69223f52f71f04fa9e4324321fc4a3` resolved from the pinned git revision (`Cargo.lock` identical to the baseline; no `.cargo/config.toml`, only the `.example`, so no local path override). Recipe as in [final-2d-acceptance.md §12](final-2d-acceptance.md), with its own target directory:

```bash
CARGO_TARGET_DIR=~/apfm-scratch/europe22-cleanup23/build-target \
RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo" \
npm run tauri build -- --bundles app
codesign --force --deep -s - "<stage>/AP Football Manager.app" && codesign --verify --deep --strict "<stage>/AP Football Manager.app"
hdiutil create -volname "AP Football Manager" -srcfolder <stage: the .app and an /Applications link> -format UDZO AP-Football-Manager_0.3.0_arm64.dmg
hdiutil verify AP-Football-Manager_0.3.0_arm64.dmg
```

| | |
|---|---|
| Release directory | `~/apfm-scratch/europe22-cleanup23/release/` (a new directory; no earlier artifact was overwritten) |
| App | `release/stage/AP Football Manager.app` (33.7 MB), **arm64 only**; executable `Contents/MacOS/openfootmanager` 34,884,032 bytes, SHA-256 `47a5f45bde7799a614147aa8dfe4e26bda2cb2b1de0aff16f65f0dbf1b0261df`; per-file list `release/app_files.sha256` |
| DMG | `release/AP-Football-Manager_0.3.0_arm64.dmg`, 17,883,244 bytes, UDZO, `hdiutil verify`: **checksum VALID**, SHA-256 `b70b40bac05d343d60df3d273b4f64bd85a3ad72d7137947c44e12ae61fb8b18` |
| Signature | ad hoc: `codesign --verify --deep --strict` valid; `Identifier=com.apfootballmanager.app`, `Signature=adhoc`, `TeamIdentifier=not set`. **Not notarised, not Gatekeeper-approved, not published** |
| Contents | six files: `Info.plist`, the executable, `_CodeSignature/CodeResources`, `icon.icns`, `data/default_names.json`, `data/default_nations.json`. No `.db`, `.sqlite`, `.fm`, world JSON, save, history file or credential |
| Audit of the executable | 0 strings with the build machine's home path, the owner's name or e-mail, or `/build/`; 0 imported club ids (`fm-c-<n>`); no token or private-key pattern |
| Isolated launch | `scripts/gui-validation/run-isolated.sh --binary <executable> --smoke 25 --world-db <scratch copy of world.db>`: exit 0; the game wrote only inside its sandbox, no protected folder changed, `world.db` byte-identical (`36b6908c…`) |
| World | **revision 11**. The installer rebuilt from this tree and the CLOSURE21 baseline install **byte-identical** worlds (SHA-256 `4fa5de60f9e5a772…`, 38,968,945 bytes), so nothing in this work changes the world. (Earlier reports record `fb3204e7…`, which predates CLOSURE21's record-origin fields; CLOSURE21's "byte-identical" statement was already stale, and is corrected here.) Install scenarios (`release/g_install.log`): with histories (7,347 recorded careers) and without (none); an outdated revision-4 world upgraded to 11; an invalid history file, a history file for another `world.db`, and a corrupt `world.db` are each refused with the previous world left byte-identical; a second install equals the first |
| Contracts | `tauri.conf.json`, the save location, every SQL migration, `Cargo.toml` and `Cargo.lock` are unchanged since the baseline: no migration, save-path or identifier change from the file moves |
| Rollback references | `~/apfm-scratch/closure21/release/AP Football Manager_0.3.0_aarch64_closure21.dmg` (SHA-256 `d9350427…`) and `~/apfm-scratch/release20/release/AP Football Manager_0.3.0_aarch64_release20.dmg` (`99bedb6b…`) are untouched |
| Owner's data | no save, installed world, `world.db` or history file of the owner was opened or changed: every study used scratch copies |

**Owner procedure:** [../user-guide/installation.md](../user-guide/installation.md). **Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.**

## Remaining issues

**P0:** none.

**P1:**
- **Native macOS GUI not operated.** Every check that does not need the native window passes; the playtest does.
- **A public build is blocked by the private match engine.** `apfm-match-lab` is private and `UNLICENSED`; the GPL would require it to be published under compatible terms first ([repository-maintenance.md](../development/repository-maintenance.md#the-private-match-engine-m12)). Not a problem for local use.

**P2:**
- The Ligue 3 (season 5) failure of CLOSURE21 could not be reproduced on any saved build, so its field was never exported; the fix is argued from the cause and shown on the Real Madrid field and the corpora (§2 of the draw report).
- The exact fallback never had to draw a field the local search could not: the two historical failures were undrawable pot layouts. It is a proof engine and insurance, tested as such.
- The 38 commits whose primary author is the coding tool still list it as a contributor (plan awaiting the owner's decision).
- The harness still prints "unauthorized AI wage increase" observer lines (13 to 47 per ten-season career); the economic verdict is PASS and the notes pre-date this work.
- Scheduling variants (another graph if one cannot be put on matchdays) are tested with an injected scheduler; no real draw has needed them.

**P3:**
- Phase-coded harness tests (`p4_*`, `p47_*`, `p5_*`, `p6_*`, `p61_*`, `m3_*`, `measure_*`) keep their names; archived commands cite them.
- Four archived paths and two code-comment paths cite documents that were never committed (listed in `scripts/check-doc-links.mjs`).
- Six pre-existing Biome `useSemanticElements` infos on `role="group"`.
- The 7 absolute home-directory paths in archived reports.
- The `p50`/`p95` career timings above were taken with five careers running at once; they are for completeness, not benchmarking.

## Decisions made without owner guidance

1. **Which documents to rename.** Only the 133 `APFM_*` reports; the upstream-derived documents (architecture, game systems, match simulation, MCP, saves, modding, roadmap) keep their names (merge friction with the upstream project, and other files link to them).
2. **Where the reports went.** The December 2026 line is current evidence (`docs/validation/`); earlier phases are archived by phase. The assistant-named hand-offs got neutral names.
3. **Which tools and tests to rename.** 41 examples, 18 harness tests and the script folders named after missions; the phase-coded test names were left.
4. **How to drop the optional trailer.** The repository-scoped `attribution` setting, not a commit hook.
5. **The commit I had already made with a trailer** (before reading the owner's preference in the brief) was amended while still local and unpublished; no published commit was touched.
6. **No history rewrite, force push, branch deletion or repository recreation.** The metadata plan is for the owner to approve.
7. **No external solver dependency.** The exact search and the pot layout are in-repository code.
8. **The pot adjustment metric.** Total rank displacement, minimised exactly; "smallest departure from the ranking" is that definition.
9. **Frozen migrations.** The link checker skips checksummed SQL migrations, whose comments cannot change.
