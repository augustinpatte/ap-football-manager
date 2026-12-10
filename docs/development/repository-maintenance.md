# Repository maintenance

How this repository is kept: where documents live, how things are named, how attribution is configured, and what the licence and upstream obligations are. Written for whoever maintains AP Football Manager next.

## Where things live

| Directory | Holds |
|---|---|
| `docs/user-guide/` | Installing, updating the world, playing a first career, rolling back |
| `docs/development/` | Build and test, repository conventions (this page), the path migration map, the historical metadata assessment |
| `docs/systems/` | How the game's systems work: data provenance, the match viewer, recorded player history. The core references inherited from OpenFoot Manager (`ARCHITECTURE.md`, `GAME_SYSTEMS.md`, `MATCH_SIMULATION.md`, `SAVE_SYSTEM_DESIGN.md`, `MCP_SERVER.md`, `FAST_FORWARD.md`) stay at the top of `docs/` |
| `docs/validation/` | Current acceptance evidence: calibration, long-career studies, release checks, known limitations. [`release-acceptance.md`](../validation/release-acceptance.md) is the one page to read first |
| `docs/archive/` | Earlier phase reports, grouped, kept unchanged as evidence ([index](../archive/README.md)) |
| `docs/modding/`, `docs/roadmap/`, `docs/api/`, `docs/legacy/`, `docs/appendix/` | Inherited from the upstream project or kept as they were |

The documentation index is [`docs/README.md`](../README.md); the project status is [`docs/status.md`](../status.md).

## Naming

- **Documentation:** lowercase kebab-case, named for the subject (`competitive-calibration.md`), never for the mission or the tool that wrote it. A report that supersedes an older one on the same subject says so at the top and links it; it does not reuse the name.
- **Archive:** a folder per phase; a file keeps the version label of its series when that is what identifies it (`p4-5-validation-and-fixes.md`).
- **Harness examples and tests:** the thing they study (`long_career_study`, `finance_flows`), not the mission. A study that is only a measurement is `#[ignore]`d and says so in its first doc line.
- **Never rename a compatibility contract for branding:** the save directory, `com.apfootballmanager.app`, world installation paths, the `apfm-import` binary, the `apfm-match-lab` pin, save fields, translation keys, command names.
- **Case-insensitive filesystems:** two names that differ only by case are a collision on macOS; the migration was done with `git mv` and checked for that.

## Documentation checks

`npm run check:docs` (`scripts/check-doc-links.mjs`) fails when a Markdown link or a `docs/…` path in any tracked text file names a file that does not exist. It reads `git ls-files`, so untracked scratch is never scanned. Six paths that older reports cite and that were never committed here are listed in the script with the reason. When you move a file, run `git mv`, fix the references, and run the check before committing; add the old and new names to [`path-migration.md`](path-migration.md).

## Moving and renaming

The 133 mission reports, 59 harness examples and tests and the script folders were reorganised in commit `fcbd5d1d`, as moves only. [`path-migration.md`](path-migration.md) is the complete old-to-new table. Old names remain in archived reports as the commands and paths that produced their results; they are labelled by a banner at the top of each report, and the table translates them.

Left for a later pass, deliberately: the phase-coded harness tests (`p4_*`, `p47_*`, `p5_*`, `p6_*`, `p61_*`, `m3_*`, `measure_*`). They are cited by many archived commands, they are measurement studies rather than product code, and renaming them materially improves nothing a maintainer reads.

## Agent guidance files

[`AGENTS.md`](../../AGENTS.md) is the canonical, tool-agnostic guide. `CLAUDE.md` (root, `src/` and `src-tauri/`) is what Claude Code loads by name, so it stays; the root one points to `AGENTS.md` for the rules and keeps the Claude-specific command index and skill/agent tables. Nothing functional was removed to take an assistant's name out of the tree: `.claude/skills/`, `.claude/agents/` and `.claude/settings.json` are active tooling. `.claude/THIRD_PARTY_NOTICES.md` is a notice and stays.

## Future commits

The coding tool Claude Code can append a `Co-Authored-By` line to commit messages and a line to pull-request descriptions. The repository-scoped setting in [`.claude/settings.json`](../../.claude/settings.json) turns both off:

```json
"attribution": { "commit": "", "pr": "" }
```

- It is the supported project setting of the installed version (2.1.337, checked in the binary: `attribution.commit` and `attribution.pr` are read, and the older `includeCoAuthoredBy: false` is still honoured).
- It affects only **future** commits made through the tool, and only the optional line. The commit's author and committer remain the Git identity configured for the repository (`git config user.name`); nothing impersonates anyone.
- It does not remove anything already published. See [the assessment](historical-metadata-cleanup-plan.md).
- Verified: the commits made after it was set (`git log -3 --format=%B`) carry no `Co-Authored-By` line.
- A contributor can still add a trailer by hand or use a tool that does not read this file; this is a default, not a guard. A `commit-msg` hook that rejects trailers would be a guard, and was deliberately **not** added: hooks and permissions were not to be changed to bypass the tool.
- To restore the default, delete the `attribution` key.

## Licence and upstream attribution

- AP Football Manager is a **modified copy of OpenFoot Manager** under **GPL-3.0** (`LICENSE.md` unchanged; `NOTICE-APFM.md` records the modification, the upstream commit it started from, `develop@f908c2e5`, and the rule that every distributed copy stays GPL-3.0 with its corresponding source). The upstream history is preserved in full: 3,919 inherited commits, the upstream copyright line in `LICENSE.md`, and the upstream project's acknowledgement in the README and the About screen (`src/components/settings/AboutLicences.tsx`). APFM is **not** presented as original source code.
- AI co-author metadata is not upstream copyright attribution and is unrelated to it. Removing a tool's trailer removes no notice that a licence requires.
- Third-party dependency licences are audited by `cargo-deny` (`src-tauri/deny.toml`) and shown in the About screen. **No new third-party solver dependency was added** for the continental draw: the exact search and the pot layout (a min-cost flow) are written in the repository's own Rust, so no new licence needed review.
- **Football Manager data:** the game never ships, commits or distributes Sports Interactive / SEGA data. It is read from the owner's own save and stays on their machine (`src-tauri/tests/distribution_guard.rs`).

### The private match engine (M12)

`ofm_core` depends on `apfm-match-lab`, pinned to revision `06d59fb17a69223f52f71f04fa9e4324321fc4a3`. That repository is **private**, and its `Cargo.toml` declares `license = "UNLICENSED"`. It is compiled into the application binary.

What that means, stated without legal advice:

- **Private local use** (the owner running their own build): no distribution happens, so the GPL's corresponding-source duty is not triggered.
- **Any public distribution** of a binary containing it: GPL-3.0 requires the corresponding source of the whole combined work, including the engine, to be offered under GPL-compatible terms. An `UNLICENSED` private crate does not satisfy that. Before any public release claim the owner would have to either license the engine under GPL-3.0 (the owner, as author, can) and publish it, or replace it with the public engine. This is the owner's decision; nothing was published and no licence was changed here.
- CI reaches it through a read-only token held as a repository secret (`.github/actions/private-engine-access`); a fork's pull request cannot build without it.

## Tracked-tree audit (8 December 2026)

Checked with `git ls-files` and `git grep`; no values were printed.

| Check | Result |
|---|---|
| Databases, raw saves, archives, disk images, keys, `.env` | none tracked |
| Files over 2 MB | none |
| Credentials or token-shaped strings | none |
| The owner's email address in tracked files | none (it appears only in commit metadata, as Git requires) |
| Absolute home-directory paths | none in code, scripts or current docs; **7 occurrences in archived reports** (commands that were run), left as evidence |
| Proprietary world data in the repository | none; the world is installed from the owner's own save at run time |

Nothing was found, so no remediation or secret rotation is recommended. If a secret is ever found in history, the correct response is to rotate it first; purging published history is a separate, explicitly approved operation.

## Development storage policy (10 December 2026)

A mission's scratch directory had grown to 31 GB across twenty missions because every study kept its own Cargo target, install sandbox, simulated saves and copy of the world. These rules keep that from recurring. They apply to the developer's machine and change nothing in the game.

- **One compatible Cargo target directory per toolchain and feature set**, reused across missions (`CARGO_TARGET_DIR=~/apfm-scratch/cargo-target`, debug builds with `CARGO_PROFILE_DEV_DEBUG=0` for studies). A second directory is justified only for a baseline built from another commit; it is deleted when the comparison is reported.
- **After a mission is delivered**, delete its Cargo caches, install sandboxes, `.app` stages, copies of the world database, simulated career saves, replay files and study binaries. Everything in that list can be regenerated from the commit and the commands in the report.
- **Keep** the reproducible seeds, the commands, compact summaries (text, CSV, small JSON), essential failure fixtures (small, and in the repository when they are tests), the validation report, the original source datasets and the owner's own saves, and the current installer plus one previous installer for rollback.
- **Never commit** build caches, disk images, databases, saves or generated study output (`.gitignore` lists them); a tracked file over 1 MB needs a reason in the commit message.
- **Check free space before** a full workspace build, a release build or a simulation campaign (`df -h`), and again during it; keep at least 15 GB free for the final gates and packaging.
- The cleanup of 10 December 2026 removed about 28 GB of regenerable study output and old installers from the scratch directory and `~/apfm-migration/output/`; nothing in the repository, no validation report and neither retained installer was touched.
