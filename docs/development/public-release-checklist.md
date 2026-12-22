# Before AP Football Manager is given to anyone else

One page. The build the owner plays is a private playtest build. Nothing below has been done
unless it says so, and no script publishes anything by itself: the stable workflow runs on a push
to `release` or by hand.

## Only the owner can do these

| # | Action | Why |
|---|---|---|
| 1 | Decide on the rights questions in the next table | No permission is recorded anywhere in this repository, so none is claimed |
| 2 | Decide whether the match engine's source is published | The app is GPL-3.0 and links the engine; whoever receives the app is owed the complete corresponding source, and `apfm-match-lab` is private today |
| 3 | Join the Apple Developer Program and add `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_TEAM_ID`, `APPLE_ID` and `APPLE_PASSWORD` as repository secrets | The present build is ad-hoc signed and not notarised: macOS warns on first launch |
| 4 | Add `APFM_ENGINE_READ_TOKEN` (read-only, that one repository) | Every CI job that compiles Rust stops without it; none has been green since the engine became private |
| 5 | Look at the 2D pitch and the replay on a real screen | Automated checks read the interface as text and cannot judge the picture |
| 6 | Say yes to a version number, a tag and the upload | None of these happens without that yes |

## Rights

| Material | In the app? | State |
|---|---|---|
| OpenFoot Manager code | Yes, modified | GPL-3.0; notice in `NOTICE-APFM.md`, licence and upstream link in Settings → About |
| Inter and Barlow Condensed fonts | Yes | SIL OFL 1.1; text in the notices file |
| Libraries (npm and Rust) | Yes | Permissive or MPL-2.0; texts in `docs/legal/THIRD-PARTY-NOTICES.txt`, bundled with the app; licence gate in `src-tauri/deny.toml` |
| Generated names, clubs, nations, crests | Yes | Made by the generator from the two data files under `ofm_core/data/`, inherited from upstream |
| Football Manager database, attributes, histories | **No** | Read on the player's own machine from their own file. **Not cleared for distribution**: never attach a `world.db`, an `apfm-fm24-*` world, or a career started from one |
| Real club, competition and city names in the importer's configuration | Yes, as text (`crates/fm24-adapter/config/`) | Unconfirmed. A build with `APFM_WORLD_IMPORT=off` never shows them; the table still sits in the binary and in this public repository |
| Real logos, kits, faces | No | None is bundled. Package authors must hold their own rights |

## The build to hand out

```bash
APFM_WORLD_IMPORT=off npm run tauri build
```

It offers the generated world only: the import card is not shown and the command behind it refuses.
Both release workflows set this. The owner's own build leaves the variable unset.

## Every release

- [ ] `npm run check:notices` (rewrite with `npm run notices` after any dependency change)
- [ ] `cargo audit` and `npm audit --omit=dev`: nothing open without a written reason in `src-tauri/deny.toml`
- [ ] `/preflight`, `scripts/release-gate/real-replay.sh` and the native matrix of the latest report in [`docs/validation/`](../validation/README.md)
- [ ] The commit in the package is clean, pushed and named in the report with the DMG's SHA-256
- [ ] The package contains no database, recording, save, local path or credential (`src-tauri/tests/distribution_guard.rs`, plus `strings` on the binary)
- [ ] [Installing, updating and rolling back](../user-guide/installation.md) names this build and the one to go back to
- [ ] A place where players can report faults is named in the release notes: the app offers none, because the inherited screen writes to the upstream project

## Privacy

The app sends nothing: no analytics, no telemetry, no account, and the inherited bug-report upload is
switched off (`src-tauri/src/report/hub.rs`). Links open in the browser only when pressed. Careers,
recordings and logs stay in `~/Library/Application Support/com.apfootballmanager.app` and
`~/Library/Logs/com.apfootballmanager.app`; deleting those two folders removes everything.
