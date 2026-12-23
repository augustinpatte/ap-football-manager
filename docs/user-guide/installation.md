# Installing, updating and rolling back (local playtest build)

Written for the owner of this repository, who builds AP Football Manager on their own Mac and plays it from a local `.dmg`. There is **no public installer**: the app is ad-hoc signed, not notarised, and is not distributed.

Nothing below deletes a career. **Quit the app before every file step.** Replace `<release>` with the directory the build was written to. The current build is `~/apfm-scratch/rc320/release-M`; its checksums, and what was tried on it, are in [rc32-final-product-closure.md](../validation/rc32-final-product-closure.md). The build to go back to is `~/apfm-scratch/rc312/release-L`.

> **This build keeps save schema 081.** Careers from RC29 onwards open as they are, and a career saved by this build opens in release-L. Older careers are upgraded on their first load and do not open in an older build afterwards. Back up first (below): the backup is your way back.
>
> A managed 2D match saved in the middle by an older build restarts from kick-off if its rules have changed since; the game says so when that happens.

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

## 6. A short acceptance check

About twenty minutes, on a copy of your career or a new one.

1. **A signing with no senior place.** With a full senior list, bid for a player: before you submit, the form says how many are registered, held and usable, and when the deal could register. Press *Manage senior places*, give one up: what you had typed is still there.
2. **A match you watch.** Home → *Go to the field* → *Watch simulation*. One question, not two.
3. **Its replay.** Schedule → *Replay in 2D* on that match. The clock and the players move at normal speed; *Next goal* jumps; pause, speed and the timeline work, and the end offers *Play again*.
4. **A match you manage**, saved at half time (*Save and return to menu*), then loaded: it is still half time, with the same score.
5. **Three months.** *Simulate 3 months*: a repeated loan request is one line with its dates, not twenty.
6. **Quit from the Dock** with Auto-Save on, then reopen: the career is where you left it.
7. **The look of it**: nothing in this build has been judged by a person on a real screen yet. Anything ugly, cut off or unreadable is worth a line.

## 7. Roll back

Quit the app, then:

```bash
mv "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-appdata-after-update"
cp -R "$HOME/apfm-backup-<the timestamp of step 1>" \
      "$HOME/Library/Application Support/com.apfootballmanager.app"
```

and reinstall the previous `.dmg`. To go back to release-L you can also keep the folder as it is: it opens careers saved by this build. For anything older than RC29, restore the backup. Whatever you played after the backup stays with the other copy.

## Privacy, support, removal

The app sends nothing anywhere: no account, no analytics, no upload. The upstream project's bug-report screen is switched off, so a fault is reported by hand: say what you did, the date in the game and, if you wish, attach the newest file of `~/Library/Logs/com.apfootballmanager.app` after reading it. To remove everything, delete the app, `~/Library/Application Support/com.apfootballmanager.app` and `~/Library/Logs/com.apfootballmanager.app`.

## Troubleshooting

| Symptom | Do this |
|---|---|
| "can't be opened because Apple cannot check it" | Right-click the app → Open (once) |
| The world card says *older version* | Repeat step 4; check `world.db` is the file you extracted from |
| A Champions League season is missing in a career you started on an older build | Expected: a season already played cannot be given its missing competition. Start a new career |
| A blank window on Linux | See [LINUX_GRAPHICS.md](../LINUX_GRAPHICS.md) (unverified for this project) |

The app is operated on macOS through its accessibility interface before each delivery; the look of it is yours to judge.
