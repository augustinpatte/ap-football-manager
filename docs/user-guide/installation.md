# Installing, updating and rolling back (local playtest build)

Written for the owner of this repository, who builds AP Football Manager on their own Mac and plays it from a local `.dmg`. There is **no public installer**: the app is ad-hoc signed, not notarised, and is not distributed.

Nothing below deletes a career. **Quit the app before every file step.** Replace `<release>` with the directory the build was written to. For the current build it is `~/apfm-scratch/analytics26/release` (checksums in [football-analytics-and-sharing.md](../validation/football-analytics-and-sharing.md#package)); the previous build, your rollback, is in `~/apfm-scratch/playtest24/release` (checksums in [delegated-recruitment-and-manager-interactions.md](../validation/delegated-recruitment-and-manager-interactions.md#8-package)).

> **The RC30 candidate (19 December 2026, `~/apfm-scratch/rc30/release-D`, checksum and commit in [rc30-final-release-closure.md](../validation/rc30-final-release-closure.md)) keeps save schema 081: no migration, your careers open as they are and a career saved by it opens in RC29.1.** It changes how a second leg is decided, so a managed return leg you saved *mid-match* with an older build restarts from kick-off; back up first (below). It is **not** validated natively on the final package (the report says exactly what ran), so treat it as a candidate, not a release.
>
> **The ANALYTICS26 build adds the competition of each recorded match to a career's save file** (migration 78). Your existing careers open and are upgraded on their first load; a career **saved by this build does not open in an older one**. Back up first (below): the backup is your way back.
>
> **The build of 10 December 2026 (PLAYTEST24) adds one table to a career's save file** (`manager_interactions`, migration 76). Your existing careers open and gain it on their first load; a career **saved by this build does not open in an older one**. Back up first (below): the backup is your way back. Squad meetings, talks and press conferences apply to a career already under way; nothing needs a new career.

## 1. Back up (a new directory every time)

```bash
cp -R "$HOME/Library/Application Support/com.apfootballmanager.app" \
      "$HOME/apfm-backup-$(date +%Y%m%d-%H%M%S)"
```

The name carries the time, so an earlier backup is never overwritten. Your saves, the installed world and the settings are all in that folder.

## 2. Install the app

```bash
open "<release>/AP-Football-Manager_0.3.0_arm64.dmg"
```

Drag **AP Football Manager** to Applications, replacing the old copy. The first launch needs **right-click → Open** (the signature is ad hoc, so Gatekeeper asks once). Keep the previous `.dmg` somewhere: it is your rollback.

To check the file before you open it:

```bash
shasum -a 256 "<release>/AP-Football-Manager_0.3.0_arm64.dmg"      # compare with the report named above
hdiutil verify "<release>/AP-Football-Manager_0.3.0_arm64.dmg"      # "checksum ... is VALID"
```

## 3. Optional: recorded player careers

Skipping this changes nothing else. From a checkout of this repository, with your own Football Manager save (the paths below are the owner's layout; use your own):

```bash
~/apfootballmanager/importer/.venv/bin/python -I -B scripts/fm-history/extract_career_history.py \
  --save "$HOME/apfootballmanager/data/raw/2026-27 SEASON FREE SAVE GAME.fm" \
  --world-db "$HOME/apfootballmanager/data/world.db" \
  --out "$HOME/apfootballmanager/data/player_history.db" \
  --fmsave "$HOME/apfootballmanager/importer/vendor/fmsave/src"
```

The save and the databases stay on your machine. Nothing from them is ever committed, bundled or uploaded.

## 4. Update the world

New game → the world step → **Update the world** (choose `world.db` if asked).

## 5. Check the revision

The world card must say the world is current, **revision 11**. With step 3 it also says *Players with a recorded career: 7347*. If it says *older version*, repeat step 4.

> An **old career cannot be repaired.** A career started in a revision-4 world has the old opening ratings and no continental competitions, and neither can be added to a season already played. Start a new career for any test of those.

## 6. A first career, to test the current build

1. **New career:** Real Madrid.
2. **Delegation:** Staff → assistant → **Total**.
3. **Policies:** selling *Balanced*, buying *Balanced*, preferred squad size **25**, **replacements first** on (the default).
4. **Summer transfers:** continue day by day through the summer window and read the assistant's log (Transfers → delegation). A free agent is signed only if a scout reported on him in time, so expect paid transfers and loans.
5. **Academy promotion:** Squad → registration: at most 30 registered; promote an academy player only when a place is free.
6. **The first European fixture:** the Champions League opens in September; the opponent depends on the draw.
7. **An interactive 2D match:** play it with *Watch simulation*. The home side should have an edge; a final at a neutral venue has none.
8. **The report:** the Player ratings tab shows marks (no dashes) and a man of the match; the match report shows possession (*Not recorded* where nothing measured it). If the match went to extra time it says so, and a long stoppage time is not mistaken for it.
9. **Save, quit, reopen, load:** the same match's ratings and possession are still there.
10. **Continue** to the next matchday.

## 7. Roll back

Quit the app, then:

```bash
mv "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-appdata-after-update"
cp -R "$HOME/apfm-backup-<the timestamp of step 1>" \
      "$HOME/Library/Application Support/com.apfootballmanager.app"
```

and reinstall the previous `.dmg`. Restore the backup, not the upgraded folder: a career this build has saved does not open in an older one, and whatever you played after the backup stays with the upgraded copy.

## Troubleshooting

| Symptom | Do this |
|---|---|
| "can't be opened because Apple cannot check it" | Right-click the app → Open (once) |
| The world card says *older version* | Repeat step 4; check `world.db` is the file you extracted from |
| A Champions League season is missing in a career you started on an older build | Expected: a season already played cannot be given its missing competition. Start a new career |
| A blank window on Linux | See [LINUX_GRAPHICS.md](../LINUX_GRAPHICS.md) (unverified for this project) |

**Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.** This guide is what that playtest follows.
