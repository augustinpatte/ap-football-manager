# DATA17 — player histories, installed-world integrity and the missing Champions League

> **Historical report.** Moved from `docs/APFM_DATA17_PLAYER_HISTORY_AND_EUROPE.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent auditor of this mission.

Baseline `bf6b9257a4ed4f577e2082703586a4c8dc45a66c` on `apfm/main`; final commit is the one that adds this document
(the SHA is reported with the push). No 3D, no change to the M12 engine, no transfer-market
recalibration, no DMG rebuild. **The native macOS window was not operated.** Every input from your machine was read from a
scratch copy; the originals were hashed before and after and are unchanged (§1).

## 0. Verdicts

| # | Area | Verdict | One line |
|---|---|---|---|
| 1 | Installed-world integrity | **DEFECT CONFIRMED** | Your installed world is revision **4** (current: 11). It predates Europe, the rating conversion and the invented-history fix |
| 2 | False history root cause | **CONFIRMED, FIXED** | Career creation invented a season at the current club for every past year: 44,917 entries on 7,431 real players in your save |
| 3 | Historical player-data coverage | **REAL DATA FOUND; PARTIAL** | Your raw `.fm` save holds real careers never extracted. 97 of the top 100 imported players get one; 45% of all 16,291. 2025/26 is missing from the source |
| 4 | Existing-save history repair | **GO** | Opening your save removes the invented past (and invented past player awards) and adds recorded careers from a newly installed world; repeatable, nothing sporting changes |
| 5 | Source-to-game player mapping | **GO (current importer); STALE in your world** | Current importer: every player within ±1 of the ability curve, no field mismatch. Your world rates stars ~11 points low (Mbappé 84 → 95) |
| 6 | Opening roster integrity | **GO**, one representation limit | Rating order matches source ability (rank correlation 0.99–1.00; yours 0.91–0.98). Castilla players are correctly loans |
| 7 | Real Madrid Champions League | **ROOT CAUSE CONFIRMED** | Your world contains **no continental competition at all**. The current importer does; no engine defect found |
| 8 | Continental calendar execution | **GO** | 28 careers: every league-phase match played once on time, no European match overdue anywhere; all five match modes |
| 9 | World installation and migration | **GO, with one thing to know** | The world screen now asks before starting from an outdated world. **Your existing career cannot gain Europe**; start a new one |
| 10 | Regression protection | **GO** | every demonstrated defect has a test seen failing without its fix; all gates green (§11–§12); one unrelated test flaked once and passed on rerun |

## 1. Inputs

| Input | SHA-256 | Where used |
|---|---|---|
| Your save (game date 22 November 2026) | `3aeb30bb…f591ef` | read-only copy |
| Installed world `apfm-fm24-2026.json` | `7cec6bb4…73d1f7d` | read-only copy |
| `world.db` | `36b6908c…439f7` | read-only copy |
| Raw save `2026-27 SEASON FREE SAVE GAME.fm` | `70915fb5…8d4e` (equals `world.db.import_run.source_sha256`) | read-only copy |

## 2. Installed world (Mission A, E)

| | your installed world | current importer (corrected scratch world) |
|---|---|---|
| Installed on | 28 October, marker revision **4** | revision **11** |
| Clubs / players | 240 / 13,157 | 310 (240 domestic, 70 continental only) / 16,420 |
| Competitions | 12 domestic leagues | 12 leagues, 6 domestic cups, UCL, UEL, UECL |
| Player provenance | none (every player reads as "generated") | `earlier_career = unavailable`, recorded careers |
| Build facts in metadata | none | importer revision, `world.db` and save checksums, competition-data checksum, history checksum and player count |

**Why a career started from it.** Your app (built 2 December) knows the current revision and showed *"This world was built
before the latest economy fixes"* with an update button, but the old world stayed selected and **Continue** worked without
a question. Your save was created from it. The message also understated what was missing.

**Fixed:** an outdated world now says what it may lack, and **Continue asks first** (update, start with the old world,
or cancel). The world metadata and install marker record what the world was built from and how many players have a
recorded career; the card shows it.

## 3. False histories (Mission B1)

Traced for Mbappé:

| Stage | What exists |
|---|---|
| `world.db` | one contract row (Real Madrid); no career table among 35 tables |
| Importer, revision 4 | `PlayerDef.career_history` empty; no provenance field existed |
| Your installed world | `career: []`, no provenance |
| Career creation (12 years of history by default) | `history_generation` writes one season per past year **at the current club** with invented figures, flagged `synthetic` |
| Your save | 9 entries, 2017–2025, all Real Madrid, e.g. 2018: 32 apps, 15 goals — all invented |
| Profile | the career table (with a "Simulated" badge per row) |

Your save: **44,917 invented entries on 7,431 real players** (another 807 on 100 generated players are legitimate), and
**12 past award seasons** (2014–2025) computed from those invented figures, naming real players. The current importer had
already stopped this for new careers (revision 7); your world never received it.

## 4. Where real history exists (Mission B2)

DATA2's "the save has no career table" was about `world.db`. The **raw `.fm` save** it was extracted from has career
sections that were never extracted: `pl_hist_ls` (index) and `pl_hist_dt` (406,311 records of 40 bytes: season, spell
kind with loan and youth bits, league appearances and goals with 255 = unrecorded, fee, club unique id, competition,
dates). The owner of each list is a self-validating table near the end of the game database: a count equal to the number
of lists (29,893), then `[unique id, list index]` with ids strictly ascending. Club unique ids sit in the header of the
physically next club record; `world.db`'s `club.fm_uid` is wrong for some clubs (Rennes reads 885, the save says 884).

`scripts/fm-history/extract_career_history.py` reads the save and `world.db` read-only and writes `player_history.db`
(format: `docs/systems/player-history-import.md`). Joins use the save's unique id and are checked by birth date; the 193
people whose id is shared are left out. Nobody is matched by name. Deterministic (two runs, same SHA-256). Identity
evidence: across 28,767 histories **no senior appearance precedes age 13**; sampled mismatches between the latest recorded
club and today's are real later moves (De Bruyne to Napoli, Isak to Liverpool).

Extraction: 28,767 players with a career, 386,425 spells (24,979 at clubs the save holds no name for, kept without a
name; 37 undated dropped).

### Sources and licensing

| Source | Status | Used |
|---|---|---|
| Your FM save (Sports Interactive database) | your own copy; local personal use. The licence text was not retrieved here; **treat it as not redistributable** | yes, locally only; `player_history*.db` and `*.fm` are git-ignored; nothing from it is committed |
| `fmsave` reader (vendored in your extraction project) | MIT | yes, as a library, from your checkout |
| English Wikipedia | CC BY-SA 4.0 | **verification only**; nothing imported |
| Wikidata | structured data CC0 ([licensing](https://www.wikidata.org/wiki/Wikidata:Licensing)) | not imported: per-spell totals, not seasons; each player needs its own identity check |
| Transfermarkt | redistribution restricted according to secondary sources; terms not read here | not used |

The history file is the general import interface: any lawful source can fill the same format.

## 5. Coverage (Mission B4)

Corrected scratch world, 16,291 imported players (16,420 with generated ones). Assists are **never** recorded by the
source. *Complete* = every senior spell has appearances, goals and a club name, and the record reaches 2024/25.

| Population | players | with named club spells | with season statistics | complete | partial | none |
|---|---|---|---|---|---|---|
| all imported | 16,291 | 7,344 (45.1%) | 7,344 (45.1%) | 4,764 | 2,580 (+3 youth only) | 8,944 (54.9%) |
| top 100 by source ability | 100 | 97 | 97 | 81 | 16 | 3 |
| top 500 | 500 | 460 (92.0%) | 460 | 348 | 112 | 40 |
| top 1,000 | 1,000 | 906 (90.6%) | 906 | 688 | 218 | 94 |
| top 100 by opening value | 100 | 95 | 95 | 77 | 18 | 5 |
| top 500 | 500 | 434 (86.8%) | 434 | 343 | 91 | 66 |
| top 1,000 | 1,000 | 835 (83.5%) | 835 | 648 | 187 | 165 |

88,973 spells: 9,457 loans, 15,830 youth, 42,362 at clubs outside the world, 4,142 at unnamed clubs, 5,821 players with
two or more clubs in one season. Most players without a record are young or were added by the 2026/27 database update.
**Lamine Yamal, Cristiano Ronaldo and Pedri have no record anywhere in your save** (all 406,311 records were searched);
the profile says nothing is recorded rather than inventing it. Ambiguous identities: 193 shared ids (31 imported players).

### Verification against public tables

Ten players, league figures by season and club, against the English Wikipedia career tables: **118 seasons, no club spell
missing; 105 of 108 figures exact up to 2023/24** (Vinícius 2018/19 goals 1 vs 2; Salah 2009/10 apps 3 vs 4; Salah
2016/17 goals 14 vs 15). **2024/25: 5 of 10 exact** — several Real Madrid totals are short (e.g. Bellingham 26 apps vs
31); the profile says the latest recorded season can be incomplete. **2025/26 is absent** from the source for all ten
(and almost everyone: 12 players of the world). The 2024/25 season is the last one for 6,756 players.

### Representative histories (league apps/goals)

| Player | Recorded |
|---|---|
| Mbappé | Monaco youth; Monaco 15/16 11/1, 16/17 29/15, 17/18 1/0; **PSG (loan) 17/18 27/13**; PSG 18/19 29/33 … 23/24 29/27; **Real Madrid 24/25 34/31** |
| Vinícius Júnior | Flamengo 17 25/3, 18 12/4; Real Madrid 18/19 18/1 and Castilla 5/4; Real Madrid 19/20–24/25 |
| Bellingham | Birmingham 19/20 41/4; Dortmund 20/21–22/23; Real Madrid 23/24 28/19, 24/25 26/8 |
| Valverde | Peñarol; Castilla 16/17; Deportivo (loan) 17/18; Real Madrid from 18/19 |
| Courtois | Genk; Atlético (loan from Chelsea) 11/12–13/14 37/0 each; Chelsea; Real Madrid from 18/19 |
| Camavinga | Rennes 18/19–21/22; Real Madrid from 21/22 |
| Alexander-Arnold | Liverpool 15/16–24/25 (his 2025 move to Madrid is not recorded) |
| Endrick | Palmeiras (two rows labelled 2023: 31/11 and 6/0, as stored); Real Madrid 24/25 19/1 |
| Haaland | Bryne (and an unnamed reserve side); Molde; Salzburg; Dortmund; City 22/23 35/36, 24/25 31/22 |
| Salah | Mokawloon; Basel; Chelsea; Fiorentina (loan); Roma (loan, then own); Liverpool 17/18 36/32 … 24/25 38/29 |
| Kane | Tottenham; loans at Leyton Orient, Millwall, Norwich, Leicester; Bayern 23/24 32/36 |
| Dembélé | Rennes; Dortmund; Barcelona; PSG 24/25 29/21 |
| Messi | in the history file, but Inter Miami is outside the world |
| Yamal, Ronaldo | none in the source |

### Model

`Player.background` (`CareerBackground`: scope, spells with season, club name, team id when in the world, loan, youth,
appearances, goals, assists — `None` = unrecorded, never zero). Kept apart from `career`; **nothing the game simulates,
awards or prices reads it**. Migration **v075** (`players.background`); retired players keep it in their archive record.
World revision **11**. A history file that is present but invalid or built for another `world.db` stops the install and
keeps the previous world.

## 6. Existing careers (Mission B5)

Opening a save now:

* removes, for imported real players only, seasons before the career began that are marked invented — and, for saves
  older than that mark (recognised by players still read as generated), every pre-career season, since the import never
  gave a real player one;
* removes pre-career **player** awards won with those figures (managers' past awards are left: current careers still
  generate them, and reopening a new career must change nothing);
* never touches seasons the game played, seasons a world file recorded, or generated players' histories;
* then, if no real player has a recorded career yet and a revision-11 world with histories is installed, gives them one,
  matched by id, full name and birth date. Nothing else about any player changes.

On a copy of your save: 12 invented award seasons → 0 player awards; **5,967** of 13,045 real players receive a recorded
career; Mbappé shows Monaco, the PSG loan, PSG and Real Madrid; every other field of every player is unchanged; saved
and reread by a fresh reader, identical, and adoption does not repeat. Continued 300 days (through the rollover into
2027/28) it plays on without error.

**Not repaired:** invented team and manager histories and rivalries for real clubs (pre-existing; not player data);
careers of players already retired receive no adopted history.

## 7. Source-to-game mapping (Mission C)

**Current importer, all 16,291 imported players:** rating within ±1 of the ability curve (rounding after fitting
attributes: 15,272 exact, 414 −1, 605 +1); potential, birth date, contract end, registered club and loan owner: **no
mismatch**. The 492 academy players registered with another club's side are players of affiliated B sides, kept with
their owner (intended).

**Your revision-4 world** predates the conversion of revision 6 (level from Current Ability instead of the mean of the
converted attributes). The source's own ability figures were removed from this table by REALISM18 (they are the source
database's values, not needed to read the result):

| Player | your world | corrected |
|---|---|---|
| Mbappé | 84 | **95** |
| Vinícius | 82 | 94 |
| Bellingham | 82 | 93 |
| Courtois | 85 | 95 |
| Valverde | 70 | 89 |
| Alexander-Arnold | 70 | 88 |
| Dumfries | 68 | 86 |
| Endrick (prospect) | 69 | 81 (pot. 93) |
| Huijsen (prospect) | 67 | 79 |
| Carvajal (Castilla) | 54 | 62 |
| Haaland | 82 | 95 |
| Salah (age 34) | absent | 93 |

**Consequence for the next mission:** PLAYTEST16's opening best XI of 78.7 equals your world exactly; its delegation and
squad-strength studies ran on revision 4. **REALISM18 should measure on a revision-10+ world.** Nothing was inflated: the
curve is the existing one.

### Opening squads (careers built from each world; best legal 1-4-3-3 of registered seniors)

| Club | best XI yours → corrected | best 18 | keepers (corrected) | source-ability rank = rating rank (corrected) |
|---|---|---|---|---|
| Real Madrid | 78.7 → **90.1** | 76.1 → 88.2 | 95, 84 | 1 = 1 |
| Barcelona | 77.0 → 87.5 | 75.1 → 86.1 | 84, 81 | 2 = 2 |
| Atlético | 74.8 → 85.9 | 72.7 → 84.4 | 89, 80 | 3 = 3 |
| Alavés | 66.9 → 78.6 | 65.4 → 77.3 | 81, 72 | 16 vs 15 |
| Arsenal | 77.9 → 89.0 | 76.7 → 87.6 | 91, 82 | 1 = 1 |
| Man City | 76.6 → 88.4 | 73.9 → 86.2 | 88, 82 | 2 = 2 |
| Liverpool | 75.8 → 87.4 | 74.1 → 85.8 | 91, 84 | 3 = 3 |
| PSG | 76.7 → 88.5 | 74.8 → 86.6 | 85, 83 | 1 = 1 |
| Marseille | 67.5 → 79.1 | 66.2 → 77.9 | 74, 65 | 7 vs 6 (yours 9) |
| Bayern | 76.1 → 87.5 | 73.7 → 85.7 | 84, 80 | 1 = 1 |
| Dortmund | 71.2 → 83.7 | 69.7 → 81.6 | 87, 78 | 2 = 2 |
| Inter | 73.7 → 85.5 | 72.3 → 84.2 | 81, 80 | 1 = 1 (yours 2) |
| Juventus | 72.6 → 83.0 | 71.3 → 82.4 | 81, 80 | 4 = 4 |
| bottom clubs (Málaga, Le Mans, Paderborn, Frosinone) | 61–66 → 71–76 | | | bottom = bottom |

Rank correlation of each league's best XI with the source's own ability: **0.992–1.000** corrected, 0.911–0.977 yours.
Leading clubs are clearly stronger (spread 10–18 points). Real Madrid's corrected squad: 26 registered, 2 keepers,
11 defenders, 7 midfielders, 6 forwards, mean best-18 age 26.9. No generated senior in any club above.

### Reserve and affiliated sides

Castilla is a **competing LaLiga 2 club** with its own fixtures, and 16 of its players are Real Madrid's. The game's only
reserve concept is the non-playing academy, so those players can only play for Castilla as loans. Of affiliated players,
493 of academy age stay in their owner's academy and 192 older ones are loans; **no contract owner changes**. The
representation is kept; PLAYTEST16's registration rule (places by merit) remains the right fix.

## 8. The missing Champions League (Mission D)

### Your save at 22 November

| | |
|---|---|
| Real Madrid | `fm-c-1113` |
| Registered in | LaLiga (`fm-k-52`) only. No cup, no continental competition |
| Continental competitions in the save | **none** (12 domestic leagues and the 2026 World Cup) |
| Draw state / errors | none exist |
| Active ids | the 12 leagues and the World Cup; region `europe` |
| Real Madrid fixtures | 38 league + 4 friendlies; by 22 November 4 friendlies and 15 league matches played, none postponed |
| European results | none, and no competition has qualification berths, so **no later season would add any** |

**Cause (1 of the listed candidates): the installed world never contained the authored Champions League.** The current
`europe_2026_27.csv` does list Real Madrid (club 1113), but your world was built four revisions before Europe existed.
Draw, scope, calendar, progression and UI are not at fault: they never had the competition.

### The current engine, corrected world

Real Madrid, seed 1, calendar before and after:

| | your world | corrected world |
|---|---|---|
| First domestic match | 18 July (friendly); LaLiga 15 August | same |
| First Champions League match | **never** | 8 September, Feyenoord (H) 3-0 |
| League phase | — | 8 Sep (H Feyenoord 3-0), 15 Oct (A PSV 1-4), 21 Oct (H Porto 1-2), 4 Nov (A Man Utd 0-1), 25 Nov (A AEK 1-8), 9 Dec (H Man City 2-0), 19 Jan (A Roma 1-1), 27 Jan (H Bodø/Glimt 2-0) |
| LaLiga matches played before each | — | 4, 9, 9, 11, 14, 15, 20, 21 (+4 friendlies) |
| Postponements | — | none European; domestic in February for a cup tie and a league clash |
| League phase finished | — | 27 January; play-off round |

Checkpoints (club's league-phase matches played / due; "overdue" = any European match anywhere still unplayed in the past):

| career (each in narrow scope and the screen's default "everything" scope) | 30 Sep | 31 Oct | 22 Nov | 31 Dec | league phase ends | overdue |
|---|---|---|---|---|---|---|
| Real Madrid, seeds 1–6 (12 careers) | 1/1 | 3/3 | 4/4 | 6/6 | 27 Jan (8/8) | 0 |
| Barcelona, Atlético, Man City, PSG (UCL) | 1/1 | 3/3 | 4/4 | 6/6 | 27 Jan (8/8) | 0 |
| Juventus, Real Sociedad (UEL) | 1/1 | 3/3 | 4/4 | 6/6 | 28 Jan (8/8) | 0 |
| Getafe, Brighton (UECL, 6 matches) | 0/0 | 2/2 | 3/3 | 6/6 | 17 Dec (6/6) | 0 |

In all 28 careers: the draw is made at career start with no error, every opponent is distinct and in the world, fixture
ids are unique, the table counts exactly the completed matches, no club is in two European competitions, the managed
club's competition is active even in the narrow scope, and a save/reload on 22 November is identical. Prize money posts:
participation 2,000,000 on 1 June, 400,000 per win, 130,000 per draw. Getafe's two extra fixtures in February are its
play-off tie.

**Every match mode** (new Real Madrid career, its first Champions League night, test
`a_champions_league_night_is_played_in_every_match_mode`): live, spectator, delegate, instant and fast-forward each
complete exactly that match once, count it once in the table, pay once, leave no session open and survive a reload.

**Dates.** The league-phase dates are the authored UEFA ones except two: the game's own international dates (9 September,
14 October) move the matches authored on them by one day (P3).

### Can your career be repaired?

**No, and it was not attempted.** The 2026/27 league phase is half over: the missed matches cannot be reconstructed
without inventing results. A repair for 2027/28 would mean inserting the continental-only clubs, their squads,
competition definitions, qualification rules, finances and registry entries into a live career: a new migration with real
risk of duplicating players already in your external registry. Your career also keeps revision-4 ratings, which a repair
must not rewrite. **Start a new career on the updated world.** Your original save is untouched.

## 9. Installing (Mission E)

**Corrected scratch world** (not installed on your machine):

| world | path | SHA-256 | bytes |
|---|---|---|---|
| revision 11 with histories | `~/apfm-scratch/data17/appdata/databases/apfm-fm24-2026.json` | `fb3204e7c27db03312a5ce059d2b4be5830bb71b04b54a3ff29e10d29f73e354` | 38,957,505 |
| history file used | `~/apfm-scratch/data17/inputs/src/player_history.db` | `4e5aa0cf…829f97` | 22 MB |

It was built through `install::install_world` (the app's own button) over a copy of your revision-4 world and marker:
status before `revision 4, outdated`, after `revision 11, current, 7,347 players with a recorded career`. Two runs give
the same bytes, and the final code rebuilds it byte for byte (`--verify-determinism`). Without the history file the
world is `039120860243d011…f56b5` (31,244,148 bytes).

### What you can do today, with the installed app (2 December)

Press **Update the world** on the world screen (back up first, below). That builds **revision 10**: Europe, current
ratings and no invented histories — for **new careers only**. It cannot read recorded histories.

### With the next app build (after REALISM18)

1. **Back up** (the app ships no automatic save snapshots):
   ```bash
   cp -R "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-backup-$(date +%Y%m%d)"
   ```
2. **Extract your histories** (adds one file beside `world.db`; changes nothing else):
   ```bash
   cd /path/to/ap-football-manager
   ~/apfootballmanager/importer/.venv/bin/python -I -B scripts/fm-history/extract_career_history.py \
     --save "$HOME/apfootballmanager/data/raw/2026-27 SEASON FREE SAVE GAME.fm" \
     --world-db "$HOME/apfootballmanager/data/world.db" \
     --out "$HOME/apfootballmanager/data/player_history.db" \
     --fmsave "$HOME/apfootballmanager/importer/vendor/fmsave/src"
   ```
3. In the new app, press **Update the world**; the card must show *Players with a recorded career: 7347*.
4. **New career** for Europe, current ratings and histories.
5. **Existing save:** opening it removes the invented histories and adds recorded careers (§6). It will **not** gain
   Europe or new ratings. Once opened by the new build it cannot be opened by the old one (schema v075).
6. **Revert:** quit the app, move `~/Library/Application Support/com.apfootballmanager.app` aside and copy your backup
   back; delete `player_history.db` if you do not want histories in the next rebuild.

| Improvement | existing career | new career |
|---|---|---|
| invented histories removed | yes, on open (new build) | never created |
| recorded careers | yes, on open (new build + rev-11 world) | yes |
| Europe, cups, current ratings, current squads | **no** | yes |

## 10. Outcomes unchanged by the histories (Mission F)

Worlds: baseline importer (`bf6b9257`) vs current without history file: **identical** apart from the new build facts;
with vs without history: **identical** apart from build facts and `background`.

Careers (Real Madrid, full scope, 12 years of generated history, 420 days including the rollover and 1,595 retirements,
a hash of fixtures, tables, players, contracts, money, staff and inbox every 30 days): baseline build + baseline world ==
current build + current world == current build + world with histories, **at every checkpoint, seeds 1 and 2**. No further
matched-career study was therefore needed.

## 11. Reviews

| Reviewer | Findings → outcome |
|---|---|
| `ofm-architecture-reviewer` | new careers lost generated manager awards on reload (**fixed**: repair is players only); saves older than the invented-season mark kept unmarked invented seasons (**fixed**); duplicated load path (**fixed**, one `load_saved_career`); world parse under the save lock (left, P3); stranded doc comment (fixed) |
| `ofm-dedup-reviewer` | MCP load path had drifted (no mid-match restore: **fixed** by sharing); two imported-id predicates, a second hash helper, a copied fixture, two season formats (**fixed**) |
| `i18n-auditor` | no blocker; Turkish register, Chinese verb for "build", missing objects (**fixed**) |
| `ui-accessibility-reviewer` | dialog without Cancel, focus lost after Update, unannounced build, unknown status shown as "no careers", contrast and table semantics (**fixed**) |
| `ofm-test-reviewer` (mutations in a disposable copy at `9f7e8a6c`) | core removal rules and dialog guarded; **survived**: profile wiring, the repair's write-back (its test proved nothing), both load adapters, the install marker and refusal, extractor↔importer format, plus fixtures that could not discriminate (identities, retirees, two clubs a season, zero vs unknown, assists, cutoff). **All fixed** in `bd9347b0`; the write-back, profile-wiring and marker mutations were re-run and now fail. The command/MCP adapters cannot be driven without an app, so a source-reading test checks their wiring. Left (P3): `scope="col"` is not asserted, the ignored real-career check has no precondition |

The first four reviewers read the tree at `a2bba4c4`, the test reviewer at `9f7e8a6c`; their fixes were not re-reviewed.

## 12. Gates

All on macOS, tree `bd9347b0` (the report itself is the only later change). `APFM_WORLD_JSON` was the corrected scratch
world, `APFM_WORLD_DB` a copy of `world.db` with its history file beside it; no test printed `SKIPPED`, so the FM24
suites (`integration5_europe`, `continental_lifecycle`, `fm24_*`, `i1_fm24_reload`, `data8_opening_registration`) ran
against real data.

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | exit 0, both |
| `cargo test --locked --workspace --no-fail-fast` | **6,111 passed, 0 failed**, 170 ignored |
| the same with `--features mcp` | **6,199 passed, 0 failed**, 170 ignored |
| `cargo test -p fm24-adapter -- --ignored` (source-backed), history file beside `world.db` | **16 passed, 0 failed** |
| the same without a history file | **16 passed, 0 failed** |
| ignored: a Champions League night in every mode; the repair on a copy of your career (release, final code) | 2 passed |
| `python3 -m unittest discover -s scripts/fm-history` | 16 passed |
| `npm test` | 3,693 passed, 10 skipped (the real-replay cases; no replay file was available). **The first full run had one failure** in `GlobalMarketTab.test.tsx` (a focus assertion in a folder this mission did not touch); it passed alone three times and in a second full run |
| `npm run build`, `lint` (5 pre-existing infos), `format:check`, `knip`, `vitest run src/i18n` | exit 0 each; 37 i18n tests |
| `world.db` before and after the gates | `36b6908c…439f7`, unchanged |

Not run: the Linux MCP end-to-end suite (needs an X server), the native application, `APFM_REAL_REPLAY` cases, a build of the
macOS bundle.

Originals on your machine, re-hashed at the end: the save (`3aeb30bb…`), the installed world (`7cec6bb4…`, marker still
revision 4), `world.db` (`36b6908c…`) and the raw save (`70915fb5…`) are unchanged, as are their modification times.

## 13. Remaining issues

**P0:** none known.

**P1**
* Your existing career cannot gain Europe or current ratings (§8). Action: update the world and start a new career.
* The installed app cannot import recorded careers; a build including this work is needed (planned after REALISM18).

**P2**
* 2025/26 is not in your source; 2024/25 totals are short for some players; 55% of imported players (mostly young or
  update-added) have no record; Yamal, Ronaldo and Pedri have none; assists never.
* Players promoted later from the external registry get no recorded career.
* Invented team and manager histories, rivalries and manager awards for real clubs and managers are still generated.
* PLAYTEST16's studies used revision-4 ratings (§7).
* The native application was not operated.

**P3**
* Two European dates move by one day for the game's international dates.
* A reload lists national teams by name instead of build order (no effect on results: each international match has its
  own random stream).
* Loading a career reads the installed world while holding the save manager.
* Your extraction project's `club.fm_uid` is wrong for some clubs.
* Pre-existing informational roster audit (103 findings: duplicate source identities, large squads), identical on the
  baseline.
* Retired players keep no adopted career.

## 14. Reproduction

```bash
S=<scratch>
# extraction (read-only inputs)
python -I -B scripts/fm-history/extract_career_history.py --save <copy.fm> --world-db <copy world.db> --out $S/src/player_history.db --fmsave <fmsave/src>
python3 -B -m unittest discover -s scripts/fm-history
# install as the app does
cargo run --release -p fm24-adapter --example data17_install -- $S/src/world.db $S/appdata
# calendar study (one career), opening squads, matched careers
APFM_WORLD_JSON=$S/appdata/databases/apfm-fm24-2026.json cargo run --release -p season-harness --example data17_europe -- fm-c-1113 1 full $S/out
APFM_WORLD_JSON=… cargo run --release -p season-harness --example data17_squads -- fm-c-1113
APFM_WORLD_JSON=… cargo run --release -p season-harness --example data17_fp -- fm-c-1113 1 420
# every match mode; your career (copies only)
APFM_WORLD_JSON=… cargo test --release --lib -- --ignored champions_league_night --nocapture
APFM_CAREER_COPY=<copy of saves/> APFM_INSTALLED_COPY=$S/appdata/databases cargo test --release --lib -- --ignored a_real_career_copy --nocapture
```

Study evidence is under `~/apfm-scratch/data17/` (logs; owner inputs read-only; no file from it is in the repository).

## 15. Commits

| commit | what |
|---|---|
| `bf6b9257` | baseline (PLAYTEST16) |
| `4fa2e605` | `Player.background`, migration v075, retired archive, history query |
| `f2055a95` | the extractor (`scripts/fm-history`), ignore rules |
| `f1629e3b` | the history importer, world build facts, revision 11, install marker |
| `9307702d` | removal of invented histories on load; adoption from the installed world |
| `4aeefd8b`, `038faa36` | profile section; confirmation before an outdated world; wording |
| `b84f6ed4` | calendar study, Champions League night in every mode, real-career check |
| `a2bba4c4` | history-file documentation; squad and matched-career tools |
| `82f92324` | review fixes: manager awards kept, unmarked old saves, one load path |
| `9f7e8a6c` | review fixes: world step accessibility, career tables |
| `bd9347b0` | test-review fixes |
| (this document) | `docs: DATA17 — player history, installed-world integrity and continental competitions` |

Artefacts (outside the repository, `~/apfm-scratch/data17/`): `inputs/` (read-only copies), `history/`, `appdata/` (the
installed corrected world), `world-base/`, `world-nohist/`, `world-hist/`, `world-final/`, `europe/` (28 calendar logs),
`fp/` (matched careers), `squads/`, `gates/` (every gate log), `owner-roll/` (the 300-day continuation), `verify/`
(Wikipedia comparison), `py/` (probe scripts).
