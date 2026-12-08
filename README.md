# AP Football Manager

A desktop football management simulation: take a club through a career of transfers, squad and academy decisions, delegation to an assistant, domestic leagues and cups, European competitions, and matches you can play in 2D.

> **Status: local playtest candidate.** It is built and tested on the author's machine. It is **not** a publicly validated release, **not** notarised, and no installer is published. The native macOS window has not been operated by an automated acceptance run; an owner playtest is the next step. See [the current status](docs/status.md).

AP Football Manager is a **modified copy of [OpenFoot Manager](https://github.com/openfootmanager/openfootmanager)** (GPL-3.0, © the OpenFoot Manager contributors). It would not exist without that project, and this repository keeps its full history and licence. See [Acknowledgement and licence](#acknowledgement-and-licence).

## What it does today

- **Career:** a manager's career in a world of clubs, with squads, contracts, finances, scouting, a youth academy, staff and training, an inbox and news.
- **Delegation:** hand duties to your assistant (squad, market, tactics, academy), from none to *Total*, and watch what it does.
- **Competitions:** domestic leagues and cups, and the three European club competitions in the modern 36-club league-phase format with a rule-checked draw and calendar.
- **Matches in 2D:** an interactive 2D match engine (the *M12* engine), with tactical changes during play, a post-match report, and a classic text engine for quick simulation. **There is no 3D mode and none is planned here.**
- **Saves:** local SQLite saves; older saves keep loading.
- **Twelve languages** in the interface.

What is *not* here: official Football Manager data, club licences, online play, or a public installer. The game does not ship, commit or distribute anyone's database.

## Supported platforms

| Platform | State |
|---|---|
| macOS on Apple Silicon (arm64) | **Packaged and smoke-launched** locally as an ad-hoc-signed `.app` and `.dmg`. First launch needs right-click → Open. Not notarised. Native window acceptance is **not verified**; it needs an owner playtest |
| macOS on Intel, Linux, Windows | **Unverified.** The code is cross-platform (Tauri), the upstream project builds for them, and CI exists, but none of it has been run for AP Football Manager |

## Optional: a world of your own

The game starts in a generated world. To play in a world built from a Football Manager save **you own**, the importer reads it from your machine and installs the result locally; nothing is uploaded and nothing from the save is ever committed or bundled. The same save can optionally supply recorded player careers (`scripts/fm-history/extract_career_history.py`). The steps, with exact commands, are in the [installation guide](docs/user-guide/installation.md). Without them everything else works; with them the opening world is the imported one (world **revision 11**).

## Build and run

Needs [Rust](https://rustup.rs) (the toolchain is pinned by `rust-toolchain.toml`), Node 20+, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS. The match engine is a pinned private dependency; building from a fresh machine needs read access to it (see [repository maintenance](docs/development/repository-maintenance.md#the-private-match-engine-m12)).

```bash
npm ci                      # first, in a new checkout
npm run tauri dev           # the real app
npm run tauri build -- --bundles app   # a local .app (macOS)
```

## Tests and checks

```bash
npm test                                                   # frontend suite
npm run build                                              # tsc + vite build
npm run lint && npm run format:check && npm run knip       # lint, format, dead code
npm run check:docs                                         # documentation links and paths

cargo test   --manifest-path src-tauri/Cargo.toml --workspace
cargo test   --manifest-path src-tauri/Cargo.toml --workspace --features mcp
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets --locked -- -D warnings
cargo fmt    --manifest-path src-tauri/Cargo.toml --all -- --check
```

Use `npm run <script>`, not `npx <tool>`: an unrelated package called `biome` exists on npm. Details, and the traps worth knowing, are in [`AGENTS.md`](AGENTS.md).

## Documentation

| | |
|---|---|
| [Documentation index](docs/README.md) | Everything below, and the system references |
| [User guide](docs/user-guide/installation.md) | Installing, updating the world, a first career, rolling back |
| [Developer guide](AGENTS.md) and [architecture](docs/ARCHITECTURE.md) | Rules, crates, how the pieces fit |
| [Validation summary](docs/validation/release-acceptance.md) | What was tested, what passed, what did not |
| [Known issues and limits](docs/status.md#known-issues-and-limits) | The honest list |
| [Notice of modification](NOTICE-APFM.md) and [licence](LICENSE.md) | GPL-3.0 and what changed from upstream |
| [Vision](VISION.md) | What the project is for (inherited from upstream) |

## Acknowledgement and licence

AP Football Manager is derived from **OpenFoot Manager** by Pedrenrique G. Guimarães and the OpenFoot Manager contributors. The upstream history, copyright notices and licence are preserved unchanged; `NOTICE-APFM.md` records what was modified. The Football Manager™ name and data belong to Sports Interactive / SEGA and are not part of this project.

    AP Football Manager is a modified copy of Openfoot Manager.
    Openfoot Manager - A free and open source soccer management game
    Copyright (C) 2020-2026  Pedrenrique G. Guimarães and the Openfoot Manager contributors

    This program is free software: you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation, either version 3 of the License, or
    (at your option) any later version.
    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License
    along with this program.  If not, see <http://www.gnu.org/licenses/>.

See [LICENSE](LICENSE.md). **Public distribution of a build is a separate decision:** the match engine it contains is a private, unlicensed dependency that the GPL would require to be published first ([why](docs/development/repository-maintenance.md#the-private-match-engine-m12)).
