# Owner guide — AP Football Manager release 20 (local, private)

> **Historical report.** Moved from `docs/APFM_RELEASE20_OWNER_GUIDE.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner, for the next real playtest. Details and evidence: [`docs/validation/final-2d-acceptance.md`](../../validation/final-2d-acceptance.md).


Nothing below deletes an old career. Quit the app before each file step.

1. **Back up** (a new directory every time, so an earlier backup is never overwritten):
   `cp -R "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-backup-$(date +%Y%m%d-%H%M%S)"`
2. **Install the new app:** open `~/apfm-scratch/release20/release/AP Football Manager_0.3.0_aarch64_release20.dmg`, drag *AP Football Manager* to Applications, replacing the old copy (keep the REALISM18 DMG for rollback). First launch: right-click → Open (ad-hoc signature, not notarised).
3. **Optional — recorded player careers** (only if you want them; skipping changes nothing else): from a checkout of this repository,
   `~/apfootballmanager/importer/.venv/bin/python -I -B scripts/fm-history/extract_career_history.py --save "$HOME/apfootballmanager/data/raw/2026-27 SEASON FREE SAVE GAME.fm" --world-db "$HOME/apfootballmanager/data/world.db" --out "$HOME/apfootballmanager/data/player_history.db" --fmsave "$HOME/apfootballmanager/importer/vendor/fmsave/src"`
4. **Update the world:** New game → world step → **Update the world** (choose `world.db` if asked).
5. **Check the revision:** the card says the world is current (**revision 11**) and, with step 3, *Players with a recorded career: 7347*. If it says *older version*, do step 4 again.
6. **New career:** Real Madrid. (Your old career has no continental competitions and old ratings; do not continue it for this test.)
7. **Delegation:** Staff → assistant → **Total**.
8. **Policies:** selling *Balanced*, buying *Balanced*, preferred squad size **25**, **replacements first** enabled (the default).
9. **First summer window:** continue day by day to 1 September; read the assistant's log (Transfers / delegation). A free agent is now only signed if a scout has reported on him in time; expect paid transfers and loans instead.
10. **Registration and academy:** Squad → registration: at most 30 registered; promote an academy player only when a place is free.
11. **First Champions League match:** 8 September (the opponent depends on the draw).
12. **Play it in 2D** (Watch simulation): you should now see a home edge for the home side; a final at a neutral venue has none.
13. **Post-match:** Player ratings tab shows marks (no dashes) and a man of the match; the match report shows possession (*Not recorded* for a match nothing measured).
14. **Save, quit, reopen, load:** the same match's ratings and possession are still there.
15. **Continue** the career to the next matchday.

**Rollback:** quit; `mv "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-release20-appdata"`; copy the backup of step 1 back to that path; reinstall the REALISM18 DMG. Saves written by this build carry only optional fields older builds ignore (one mail-id format changed: a free-agent signing message is now `free_agent_signed_<player>_<date>`).

**Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.**
