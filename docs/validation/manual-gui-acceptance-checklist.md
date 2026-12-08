# APFM owner acceptance guide (PLAYTEST12)

> **Historical report.** Moved from `docs/APFM_MANUAL_GUI_ACCEPTANCE_CHECKLIST.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

> **Superseded for the final acceptance by §7 of `docs/validation/2d-release-candidate.md`** (an essential checklist and an extended one, written so that themes and languages are not repeated by hand). This file stays as the row-by-row journey tables.

Written for: the owner, who has not yet driven the game from its window. Replaces the 2026-10 row-by-row
checklist with journeys. The audit behind it is `docs/validation/2d-experience-audit.md`.

**Native GUI status: NOT VERIFIED.** No native macOS window was operated by any agent in this or an earlier
mission: the sessions that built this had no display or assistive access. Every "Native" cell below is empty
on purpose. What *was* checked is marked in the other three columns, and means exactly this:

| Mark | Means |
|---|---|
| **A** automated | A named test in the repository (vitest or cargo) passes and would fail if the behaviour were absent. |
| **H** headless | The real React components were rendered in a real Chrome (headless) against a mocked backend (`scripts/balance11/tab-audit.mjs`, `scripts/page-layout-check.mjs`), or the real Rust commands were driven through `src-tauri/src/application/playable_journey.rs`. It is not the Tauri window and not the real IPC. |
| **N** native | A person (or an agent with display access) operated the built application and saw it. **Nothing is marked N.** |
| **O** owner | Still to be validated by you. Everything is, until you tick it. |

## 0. Build and isolated launch

```bash
npm ci                                        # never `npx biome`: see CLAUDE.md
scripts/gui-validation/run-isolated.sh --world-db ~/apfootballmanager/data/world.db
```

The script points every persistent write at a throw-away folder, builds the real M12 engine, launches the
app, and afterwards proves nothing outside the folder changed (fingerprints of the real saves and of
`world.db`). It cannot touch your personal saves. A launch without a click takes `--smoke 25`.

Do the journeys below **four times**: light and dark theme, English and French. At the 1280×800 default window
and once at the 960×640 minimum. Record each defect with a screenshot and the step number.

## 1. Recommended scratch careers

| Club | Why | World |
|---|---|---|
| Manchester City (rep 900) | Elite: European football, a full squad, big money; best for the match-day and tactics journeys | FM24 |
| West Bromwich Albion (Championship, rep 647) | Mid-table: promotion and relegation matter, both transfer windows are live | FM24 |
| Thionville Lusitanos (Ligue 3, rep 100, 0.2 M) | Constrained: the registration limit, the wage budget and refusals are what you will meet | FM24 |
| Any club of the shipped generated world | Control: no external registry, nothing imported | Generated |

## 2. First session (15 minutes)

| # | Do | Expect | A | H | N | O |
|---|---|---|---|---|---|---|
| 2.1 | Launch; choose a career; pick the club | Dashboard opens on that club; the sidebar stays on every tab; the sidebar's "manager's competition" is the **domestic league**, not a cup | `gameStoreSession.test.ts` | squad/home pages rendered | | |
| 2.2 | Open every sidebar tab once | Each renders a screen, never blank, never a raw `be.error.*` key | page tests per tab | Home, Squad, Finances, Manager, Global Market rendered at 3 sizes × 2 themes × 2 languages (`tab-audit.mjs`) | | |
| 2.3 | Resize to 960×640 on Squad | No sideways scroll of the page (the table scrolls inside its box) | `page-layout-check.mjs` | yes: squad passes at 960×640 en | | |
| 2.4 | Switch English ↔ French on Finances at 1024 wide | No clipped text | | **fails** (a French label past the edge at 1024: P2, see audit §6) | | |
| 2.5 | Save, exit to menu, load | Same date, club, squad, eleven, table, inbox, finances | `game_persistence` real-SQLite tests; nine ten-season careers saved and reloaded every season | | | |

## 3. Match day (one complete journey)

| # | Do | Expect | A | N | O |
|---|---|---|---|---|---|
| 3.1 | Inbox: open the match-day message; Squad: inspect the opponent | Message action lands on the right tab | inbox tests | | |
| 3.2 | Choose a legal eleven; change formation; set a role | The player takes the **vacated slot**; the pitch redraws | `SquadTab.helpers`, `FormationSubstitutionsPanel` tests | | |
| 3.3 | Start the match (interactive) | Starts once; Continue is blocked while it is open | `a_live_match_cannot_be_advanced_past_or_finalised_twice` | | |
| 3.4 | Pause. Try the substitution panel while the match **runs** | Controls are disabled and a note says why ("pause to act"); after pausing they work | `says_why_its_controls_are_disabled_while_orders_cannot_be_given` | | |
| 3.5 | Make a substitution; change the tactical approach; confirm | The change appears in the lineup and the match log; the bench player is in the slot you left | `FormationSubstitutionsPanel.test.tsx` (20 tests) | | |
| 3.6 | Play to a dismissal and an injury | The sent-off player is listed as gone; an injured player can be replaced | formation panel tests (ten men, injury) | | |
| 3.7 | Full time: post-match report; Continue | Score, scorers, ratings; back on the dashboard | `PostMatchScreen.test.tsx` | | |
| 3.8 | Table, Schedule, player stats | The result appears **exactly once** | journey test `the_whole_alpha_journey…` | | |
| 3.9 | Repeat in spectator and delegated modes | Both finish and report one result | `a_delegated_match_day_finalises_the_match_once` | | |

Known by design: interactive and spectator matches use the live engine; "quick simulation" uses the batch engine. Their
scores need not agree; each is authoritative for its own result and is finalised once.

## 4. Scouting and recruitment

| # | Do | Expect | A | N | O |
|---|---|---|---|---|---|
| 4.1 | Scouting tab: see what your scouts are doing now | Each assignment, its progress and when it finishes | `scoutingService`, scouting tests | | |
| 4.2 | Find a player, request a report, assign a scout | The request appears in the scout's list | scouting tests | | |
| 4.3 | Read the finished report | Facts are shown as facts; estimated attributes as **ranges**; nothing hidden is revealed to make it easier | `rating_view` projection tests (MISSION 2) | | |
| 4.4 | Shortlist, compare, start a negotiation | The recommendation is explained; the shortlist survives a tab change | | | |

## 5. Transfers: summer and winter

| # | Do | Expect | A | N | O |
|---|---|---|---|---|---|
| 5.1 | Summer window: bid above your transfer budget | Refused with a readable reason in the current language | `a_bid_above_the_transfer_budget_is_refused_and_changes_nothing` | | |
| 5.2 | Bid within budget; answer a counter-offer | The status names who must answer next | transfer tests | | |
| 5.3 | Agree a signing with the window closed | Says **when** he registers; the squad and finances change once, on the registration date | `a_transfer_is_scheduled_on_acceptance…` | | |
| 5.4 | Cross the summer deadline, then the January window (Continue / fast-forward) | The dashboard names the open window and the next one; a duplicate click moves no money twice | `a_manager_crosses_the_summer_deadline_and_the_winter_window_without_a_duplicated_payment` | | |
| 5.5 | Sell a player to an AI bid; leave a player off the senior list and register him again | A refusal at the floor of the list is explained | `the_manager_can_leave_a_player_off_the_list…` | | |
| 5.6 | Thionville: try to sign a 31st senior | Refused: "list full", with the number of places free | registration tests | | |

## 6. Save/load mid-career

| # | Do | Expect | A | N | O |
|---|---|---|---|---|---|
| 6.1 | Save during a window with a deal waiting to register; exit; load | The deal is still waiting, once | `a_careers_transfer_calendar_survives_a_save_and_load` | | |
| 6.2 | Save in the middle of an interactive match; load | The match resumes, or a notice says why not | | | |
| 6.3 | Click Save twice quickly; click Load while a day is simulating | One save; the load waits or is refused with a reason | `careerSession.test.ts` (one operation at a time) | | |
| 6.4 | Leave the career for the menu while a slow action is pending | The late answer does **not** bring the old career back, and old mail never appears in a new career | `gameStoreCareerBoundary.test.ts`, `InboxTab.ordering.test.tsx` | | |

## 7. One season

Play a whole season with whatever mix you like (live, spectator, delegated, fast-forward), crossing both
windows. Expect: the end-of-season screen, awards, a new calendar, aged squads, no stuck Continue, the manager
still employed. Note how long a day takes; report anything over a minute. (Automated: nine ten-season careers
and `a_reloaded_career_completes_two_seasons`; native: none.)

## 8. How to report a defect so it can be reproduced

1. The commit: `git rev-parse HEAD` and whether the build is dev or release.
2. The world (FM24 or generated), the club, the **seed** if you know it, the date in the game.
3. The exact clicks from a fresh launch of `run-isolated.sh` (a scratch career is cheap).
4. A screenshot, and the console (`Cmd+Option+I` in a dev build) if a toast or a blank screen appeared.
5. Save the career *before* the step if you can; do not send your personal save. The scratch folder's save is enough.

## Sign-off

A person fills in: name, date, commit, platform, theme/language combinations covered, list of defects filed.
Only then may the journey be described as natively verified.
