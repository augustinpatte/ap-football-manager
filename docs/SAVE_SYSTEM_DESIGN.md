# Save System Redesign — Architecture Document

## Overview

Replace the current single `saves.db` (JSON blob per save) with a proper relational
database per save session. Each save is its own SQLite file with a well-defined schema
managed through migrations.

## Current State (to be replaced)

- `db` crate: `DbManager` opens a single `saves.db`, stores entire `Game` struct as a
  JSON TEXT column.
- All game state is serialized/deserialized as one monolithic blob.
- No schema validation, no checksums, no migration support.

## Target Architecture

### 1. One Database Per Save

```
~/.local/share/com.openfootmanager/
├── saves/
│   ├── <uuid1>.db          # Save session 1
│   ├── <uuid2>.db          # Save session 2
│   └── ...
├── save_index.json          # Manifest of all saves
├── settings.json            # App settings (unchanged)
├── databases/               # User-imported world databases (unchanged)
└── saves.db.migrated        # Renamed legacy file (if existed)
```

### 2. Database Schema (per save `.db` file)

Managed by `rusqlite_migration`. The initial schema starts at V1, and the current save schema also includes later additive migrations such as V14 for football identity fields. V58 adds the `archived_messages` table (read mail older than 180 days, moved out of the live inbox). It does not bump the save format version, because the migration count already makes an older build refuse the save with the "newer version" message (`IncompatibleVersion`); the archived mail stays on disk. V59 adds `game_meta.legacy_tactics_imported`, the mark that the old browser library of custom tactics was copied into the career (it is copied once, so a deleted tactic is not copied back); a save from before it reads 0 and is copied in once more, then marked.

```sql
-- Game clock / session metadata
CREATE TABLE game_meta (
    id              TEXT PRIMARY KEY DEFAULT 'singleton',
    save_id         TEXT NOT NULL,
    save_name       TEXT NOT NULL,
    manager_id      TEXT NOT NULL,
    start_date      TEXT NOT NULL,
    current_date    TEXT NOT NULL,
    created_at      TEXT NOT NULL DEFAULT (datetime('now')),
    last_played_at  TEXT NOT NULL DEFAULT (datetime('now'))
    -- Later migrations add JSON columns here, among them V26 `world_history_json`
    -- and V43 `emitted_events_json`. The latter is the inbox sent-ledger: the set
    -- of event keys already announced to the player. It has to be persisted and
    -- must never be pruned, because the inbox cannot serve as that record — the
    -- player deletes from it, and a generator that read it would send the event
    -- again (see the sent-ledger section in GAME_SYSTEMS.md).
);

CREATE TABLE managers (
    id              TEXT PRIMARY KEY,
    first_name      TEXT NOT NULL,
    last_name       TEXT NOT NULL,
    date_of_birth   TEXT NOT NULL,
    nationality     TEXT NOT NULL,
    football_nation TEXT NOT NULL DEFAULT '',
    birth_country   TEXT,
    reputation      INTEGER NOT NULL DEFAULT 500,
    satisfaction    INTEGER NOT NULL DEFAULT 100,
    fan_approval    INTEGER NOT NULL DEFAULT 50,
    team_id         TEXT,
    career_stats    TEXT NOT NULL DEFAULT '{}',   -- JSON for ManagerCareerStats
    career_history  TEXT NOT NULL DEFAULT '[]'    -- JSON for Vec<ManagerCareerEntry>
);

CREATE TABLE teams (
    id                  TEXT PRIMARY KEY,
    name                TEXT NOT NULL,
    short_name          TEXT NOT NULL,
    country             TEXT NOT NULL,
    football_nation     TEXT NOT NULL DEFAULT '',
    city                TEXT NOT NULL,
    stadium_name        TEXT NOT NULL,
    stadium_capacity    INTEGER NOT NULL,
    finance             INTEGER NOT NULL DEFAULT 1000000,
    manager_id          TEXT,
    reputation          INTEGER NOT NULL DEFAULT 500,
    wage_budget         INTEGER NOT NULL,
    transfer_budget     INTEGER NOT NULL,
    season_income       INTEGER NOT NULL DEFAULT 0,
    season_expenses     INTEGER NOT NULL DEFAULT 0,
    formation           TEXT NOT NULL DEFAULT '4-4-2',
    play_style          TEXT NOT NULL DEFAULT 'Balanced',
    training_focus      TEXT NOT NULL DEFAULT 'Physical',
    training_intensity  TEXT NOT NULL DEFAULT 'Medium',
    training_schedule   TEXT NOT NULL DEFAULT 'Balanced',
    founded_year        INTEGER NOT NULL DEFAULT 1900,
    colors_primary      TEXT NOT NULL DEFAULT '#10b981',
    colors_secondary    TEXT NOT NULL DEFAULT '#ffffff',
    starting_xi_ids     TEXT NOT NULL DEFAULT '[]',   -- JSON array
    form                TEXT NOT NULL DEFAULT '[]',   -- JSON array
    history             TEXT NOT NULL DEFAULT '[]'    -- JSON for Vec<TeamSeasonRecord>
);

CREATE TABLE players (
    id                  TEXT PRIMARY KEY,
    match_name          TEXT NOT NULL,
    full_name           TEXT NOT NULL,
    date_of_birth       TEXT NOT NULL,
    nationality         TEXT NOT NULL,
    football_nation     TEXT NOT NULL DEFAULT '',
    birth_country       TEXT,
    position            TEXT NOT NULL,
    attributes          TEXT NOT NULL,    -- JSON for PlayerAttributes
    condition           INTEGER NOT NULL DEFAULT 100,
    morale              INTEGER NOT NULL DEFAULT 100,
    injury              TEXT,             -- JSON for Option<Injury> (NULL if none)
    team_id             TEXT,
    traits              TEXT NOT NULL DEFAULT '[]',  -- JSON array
    contract_start      TEXT,             -- a copy of the current contract; see "Contract history" below. NULL = unknown
    contract_end        TEXT,             -- (copy) the current contract's end
    wage                INTEGER NOT NULL DEFAULT 0,  -- (copy) the current contract's weekly wage
    market_value        INTEGER NOT NULL DEFAULT 0,
    stats               TEXT NOT NULL DEFAULT '{}',  -- JSON for PlayerSeasonStats
    career              TEXT NOT NULL DEFAULT '[]',  -- JSON for Vec<CareerEntry>
    transfer_listed     INTEGER NOT NULL DEFAULT 0,
    loan_listed         INTEGER NOT NULL DEFAULT 0,
    transfer_offers     TEXT NOT NULL DEFAULT '[]'   -- JSON array
);

CREATE TABLE staff (
    id                  TEXT PRIMARY KEY,
    first_name          TEXT NOT NULL,
    last_name           TEXT NOT NULL,
    date_of_birth       TEXT NOT NULL,
    nationality         TEXT NOT NULL,
    football_nation     TEXT NOT NULL DEFAULT '',
    birth_country       TEXT,
    role                TEXT NOT NULL,
    attributes          TEXT NOT NULL,   -- JSON for StaffAttributes
    team_id             TEXT,
    specialization      TEXT,            -- NULL if none
    wage                INTEGER NOT NULL DEFAULT 0,
    contract_end        TEXT
);

CREATE TABLE league (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    season          INTEGER NOT NULL
);

CREATE TABLE fixtures (
    id              TEXT PRIMARY KEY,
    league_id       TEXT NOT NULL REFERENCES league(id),
    matchday        INTEGER NOT NULL,
    date            TEXT NOT NULL,
    home_team_id    TEXT NOT NULL REFERENCES teams(id),
    away_team_id    TEXT NOT NULL REFERENCES teams(id),
    status          TEXT NOT NULL DEFAULT 'Scheduled',
    result          TEXT       -- JSON for Option<MatchResult> (NULL if not played)
);

CREATE TABLE standings (
    league_id       TEXT NOT NULL REFERENCES league(id),
    team_id         TEXT NOT NULL REFERENCES teams(id),
    played          INTEGER NOT NULL DEFAULT 0,
    won             INTEGER NOT NULL DEFAULT 0,
    drawn           INTEGER NOT NULL DEFAULT 0,
    lost            INTEGER NOT NULL DEFAULT 0,
    goals_for       INTEGER NOT NULL DEFAULT 0,
    goals_against   INTEGER NOT NULL DEFAULT 0,
    points          INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (league_id, team_id)
);

CREATE TABLE messages (
    id              TEXT PRIMARY KEY,
    subject         TEXT NOT NULL,
    body            TEXT NOT NULL,
    sender          TEXT NOT NULL,
    sender_role     TEXT NOT NULL DEFAULT '',
    date            TEXT NOT NULL,
    read            INTEGER NOT NULL DEFAULT 0,
    category        TEXT NOT NULL DEFAULT 'System',
    priority        TEXT NOT NULL DEFAULT 'Normal',
    actions         TEXT NOT NULL DEFAULT '[]',   -- JSON
    context         TEXT NOT NULL DEFAULT '{}',   -- JSON
    i18n            TEXT NOT NULL DEFAULT '{}'    -- JSON for all i18n fields
);

CREATE TABLE news (
    id              TEXT PRIMARY KEY,
    headline        TEXT NOT NULL,
    body            TEXT NOT NULL,
    source          TEXT NOT NULL,
    date            TEXT NOT NULL,
    category        TEXT NOT NULL,
    team_ids        TEXT NOT NULL DEFAULT '[]',
    player_ids      TEXT NOT NULL DEFAULT '[]',
    match_score     TEXT,            -- JSON, NULL if none
    read            INTEGER NOT NULL DEFAULT 0,
    i18n            TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE board_objectives (
    id              TEXT PRIMARY KEY,
    description     TEXT NOT NULL,
    target          INTEGER NOT NULL,
    objective_type  TEXT NOT NULL,
    met             INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE scouting_assignments (
    id              TEXT PRIMARY KEY,
    scout_id        TEXT NOT NULL REFERENCES staff(id),
    player_id       TEXT NOT NULL REFERENCES players(id),
    days_remaining  INTEGER NOT NULL
);
```

### Contract history

A player's contracts are kept in `players.movement_history` (a JSON array, present since v041),
not in the three columns above. An entry that makes a contract carries a `contract` block
(`start`, `end`, `weekly_wage`, `source`); the current contract is the latest such entry unless a
later `released` or `retired` entry ended it. Loan entries carry no contract: a loaned player is
still on his parent club's agreement.

A player has no wage or contract-date fields. `wage()`, `contract_start()` and `contract_end()`
read the ledger, and `contract_start`, `contract_end` and `wage` are **written from it** when a
player is saved (and when it is serialized for the frontend), so anything that reads the `.db`
directly, and the frontend, see the same shape as before. On load those three columns are a
**read-only legacy input**: they are used only when the entries hold no contract (a save from
before the ledger), and ignored as soon as they do.

No migration was needed: every new field is optional. A save from before the ledger gets **one**
`initial_contract` entry per player under contract when it is loaded, with `source =
legacy_migrated`, the end and wage from the old columns, and the start the old columns knew (NULL
when they did not: it is never invented). A player with no contract gets none.

### Retired players

A player who retires leaves `game.players` and the `players` table and is kept as a frozen
`RetiredPlayer` record (`domain::retired_player`): who he was, his final ability, his career and
movements, when he retired and from which club. Records live in `retired_players` (migration
v052: `player_id` primary key, `record_json`) and are loaded into `Game::retired_players`, which
is skipped on the IPC payload because it only grows.

- **Written once.** `INSERT OR IGNORE` by id: an archived record is never rewritten, so a field
  added to the record later cannot make an old row "differ". Archiving a player and deleting his
  `players` row happen in the same transaction as the save, so a failure leaves him in exactly
  one place.
- **Save format 9.** A save written before the archive carries its retirees as `retired = 1`
  rows. On load, a save below format 9 has them moved into the archive once, each dated by his
  own `retired` movement and filed under the season of his last career entry; the resave deletes
  the old rows. The check is not tied to the format: whatever a save's version, a retiree found on
  a loaded roster is archived on that load and the load writes the move back, so the roster only
  ever holds people who play. An older build refuses a format 9 save rather than open it with its
  retirees missing.
- **Readers.** The Hall of Fame, a retiree's profile, his stats overview and the names on old
  results read the archive (`ofm_core::retirees`, `ofm_core::hall_of_fame`).

### Storage of long careers (Run F5.0 and F5.1)

Three stores are written once or folded so a thirty-season career stays compact. Their figures,
measured on generated careers, are in `docs/archive/runs-f/f5-1-intelligent-world.md` section 15.

- **Deflated archives** (v067, v068). A finished competition edition, a replay, a retired player and a
  retired manager are stored deflated in a `*_z` column with an empty JSON column; a row written
  before the migration keeps its JSON and is still read. Nothing is rewritten.
- **Folded cash journal.** The journal is append-only and was 54 % of a thirty-season file. At each
  rollover `finances::journal::fold_old_posts` replaces every post older than two years (to the start
  of its month) by one post per club, kind and month, with id `fold:<club>:<kind>:<YYYY-MM>`. A club's
  cash is the sum of its posts and a fold changes no sum; opening balances are kept and a fold is
  never folded again. The file is told on the next save: `Game::cash_journal_fold_pending` carries the
  cutoff (runtime only, never saved), `journal_repo::persist_cash_journal` deletes the stored posts
  before it that are not folds and inserts the folds in the same transaction, and
  `application::saving` clears the marker once the save that carried it has succeeded. A save made
  before the fold is compacted the first time it rolls over.
- **Compact match history** (v066) and its retention window are described in the F5.0 report.

### Job-offer clock and rating repair (P4.6)

- **Job-offer clock** (v069). `game_meta.days_since_last_job_offer` (nullable integer) stores
  `Game::days_since_last_job_offer`, which decides the day the next job offer arrives; before it, a
  load restarted the clock and a reloaded career received offers on different days. NULL is "no
  clock running", which is what every older save held in memory after loading, so an old save behaves
  as it always did. A stored value outside `u32` is damage and reads as NULL rather than refusing the
  load. No save-format version bump (the field is `serde(default)` on `GameMeta`), but it is a schema
  migration: a save opened by this build is at `user_version` 69, which a build with 68 migrations
  refuses, as for every migration.
- **Stale-rating repair on load** (`player_rating::repair_stale_ratings`). A save written by a build
  before D6 can hold a granular position beside the rating of the coarse group the player was
  generated as. On every load a player whose `ovr` drifts from his own attributes by more than
  `world_integrity::MAX_OVR_ATTRIBUTE_DRIFT` has his derived fields re-derived (`ovr`, attribute
  traits, and a ceiling the new rating overtakes) and the save is written back. It needs no
  save-format bump of its own. Identity, attributes,
  contract, wage and market value are not touched; a repaired save finds nothing to repair, and a
  player with no rating is left to the backfill.

### Football Identity Notes

- Legacy saves may still store `nationality` / `country` values such as `"GB"`, `"British"`, or demonyms like `"English"`.
- New additive columns persist the normalized football-facing identity separately from the legacy source fields.
- Load-time migration fills missing `football_nation` and `birth_country` values conservatively and auto-resaves upgraded saves.
- Ambiguous legacy `GB` values are not blanket-rewritten. Deterministic cases, such as known bundled English clubs, can be upgraded to `ENG` via migration heuristics.

### 3. Save Index (`save_index.json`)

```json
{
  "version": 1,
  "saves": [
    {
      "id": "uuid-1",
      "name": "John's Career",
      "manager_name": "John Smith",
      "db_filename": "uuid-1.db",
      "checksum": "sha256hex...",
      "created_at": "2026-03-05T18:00:00Z",
      "last_played_at": "2026-03-05T19:30:00Z"
    }
  ]
}
```

- **On save**: compute SHA-256 of the `.db` file, update index.
- **On load (list)**: read `save_index.json` — no DB opens needed.
- **If index missing**: scan `saves/` directory, open each `.db`, validate schema
  via migration version check, rebuild index.
- **If DB invalid**: mark as corrupted in UI, do not crash.

### 3a. Query Safety and Atomicity

- Repository queries use static SQL with positional placeholders and `rusqlite`
  parameter binding for runtime values such as save names, manager names, player
  names, news text, and message content.
- User-controlled or imported strings are persisted as bound values, not spliced
  into SQL text, which is the primary defense against SQL injection in the save
  layer.
- Raw `execute_batch` usage is reserved for fixed internal statements such as
  migrations and savepoint management, not arbitrary user input.
- Save writes are grouped transactionally so game state and stats state commit as
  one unit, while repository-level savepoints protect multi-step updates such as
  league rewrites from partial failure.
- If dynamic identifiers or query fragments are ever introduced later, they must
  be whitelisted explicitly rather than assembled from unchecked input.

### 4. Crate Boundaries

```
db crate (persistence layer):
├── migrations.rs       — Migration definitions (rusqlite_migration)
├── game_database.rs    — GameDatabase struct (open, apply migrations, close)
├── repositories/
│   ├── mod.rs
│   ├── team_repo.rs
│   ├── player_repo.rs
│   ├── staff_repo.rs
│   ├── manager_repo.rs
│   ├── league_repo.rs
│   ├── message_repo.rs
│   ├── news_repo.rs
│   ├── meta_repo.rs
│   └── objective_repo.rs
├── save_index.rs       — SaveIndex read/write/rebuild
├── save_manager.rs     — High-level orchestration (create/load/save/delete)
├── legacy.rs           — Legacy saves.db migration
└── lib.rs
```

### 5. Data Flow

**New Game:**
1. User fills form → `start_new_game` → generates world in memory → `Game` in `StateManager`
2. User selects team → `select_team` → updates `Game` in memory (NO DB write yet)
3. User explicitly saves → `save_game` → `SaveManager` persistence flow:
   - Creates `saves/<uuid>.db` if new
   - Applies migrations
   - Writes all entities from `Game` plus stats state to tables in one
     transactional persistence pass
   - Computes checksum, updates `save_index.json`

**Load Game:**
1. `get_saves` → reads `save_index.json` → returns metadata list
2. `load_game(id)` → `SaveManager::load(id)`:
   - Opens `saves/<id>.db`
   - Validates schema version
   - Reads all tables → constructs `Game`
   - Sets in `StateManager`

**New Game from Existing Save DB:**
1. Copy `.db` file to new UUID
2. Open new DB, DELETE FROM session-specific tables (messages, news, standings
   results, board_objectives, scouting_assignments)
3. Reset player stats, team season_income/expenses, manager assignment
4. Reset game_meta with new save info

**Legacy Migration:**
1. On startup, check for `saves.db`
2. Open it, read all JSON blobs
3. For each: create new individual DB, write entities
4. Build `save_index.json`
5. Rename `saves.db` → `saves.db.migrated`

### 6. Definition File Validation

Current behavior (silent fallback) changes to:
- **Built-in definitions**: hardcoded in `data.rs` (unchanged)
- **Custom definition files**: if provided, MUST be valid. Missing required fields
  cause an explicit error returned to the caller.
- **Regeneration**: if shipped definition files are deleted, regenerate from hardcoded
  data with identical content.
- **Pre-populated DB**: ship a `default_world.db` that can be used as a starting
  database instead of generating from scratch.

### 7. Implementation Phases

See TODO list in active session. Follow strict TDD (Red→Green→Refactor) with atomic
commits using Conventional Commits 1.0.0.

## Closing, recovery, backups and rollback (RC29.1)

This section records how the application decides whether it may close, and what the player can do to
keep or recover a career. The rules are the backend's; the screen only asks and reports.

### Closing is decided by the backend

`StateManager` remembers what the save file last held as a `SavedMarker`: the career token, the state
revision, how far an interactive match has been played and a revision of the stats lines (which carry
none of their own). The marker is read in the same moment as the snapshot a save writes and is stored
only after the file is written. `application::saving::close_session` is the one boundary every close
goes through:

| Request | Effect |
|---|---|
| `ifSaved` | Under the game and match locks, clears the career only if the live state equals the marker. Otherwise `needsDecision`; nothing is lost. |
| `save` | Saves, then clears only if the live state equals what that save wrote; a write that landed after the snapshot makes another pass (four at most), then `be.error.saveSupersededByLaterChange`. A failed save closes nothing. |
| `discard` | Clears without saving. It is only ever the player's explicit choice. |

After `closed`, a late write finds no career and is refused instead of landing in a session nobody will
save. Window close, Cmd+W and Cmd+Q all reach it: Rust intercepts the window's close request
(`close_guard::on_window_event`) and the application menu's **Quit** item is the app's own (macOS's
built-in Quit calls `terminate:`, which skips every window event), so the guard emits
`close-needs-decision` and one dialog (`AppCloseGuard`) asks. **Not covered:** Quit from the Dock menu,
logout and shutdown call `terminate:` directly; a Rust build with `forbid(unsafe_code)` cannot hook
that. Auto-save is the mitigation for those.

### Lock order, and what Auto-Save promises (RC31)

Two locks guard every write: the `SaveManager` (the save files) and the application gate
(`application::live_session::operation`, which keeps a save, an advance, a live-match finish and a career
replacement from interleaving). The order is always **save manager, then gate, then the state locks**.
Manual save, exit, close, load, a new career, the automatic save, the checkpoints of a long fast-forward
and the replay write of a finished match all take them that way; a path that already holds the gate
never waits for the save manager. `commands::save_lock_order_tests` pauses a finalisation just before
its replay write (a barrier, not a sleep) and runs a manual save, a save-and-close and an automatic
save against it; they deadlock on the opposite order.

Auto-Save, when on, writes the career:

* after every command that completes a day (a day, a skip to match day, the end of a fast-forward, a
  finished live, managed, quick or replayed match) **if a day was completed since the file was written**
  (`StateManager::day_completed_since_save`: the date moved or a fixture finished). A refused advance
  or a blocked command writes nothing, and neither does opening another career;
* **during** a long fast-forward, at a day boundary, at most once every 30 seconds
  (`commands::fast_forward::CHECKPOINT_EVERY`), under the gate the run already holds, so a crash or a
  Dock Quit mid-run loses at most about half a minute of play instead of the whole run. A checkpoint that
  fails is logged and retried at the next interval; the final save of the command reports a failure
  that persists (`autosave-failed`). A save that succeeds is announced (`autosave-saved`) and the
  SAVE button says "Saved".

Not promised: changes made between two days (a lineup, a bid, a contract) are in the file only after
the next completed day or a manual save. Quit from the Dock, logout and shutdown still bypass the close
guard (see above); the checkpoints bound what they can lose.

### What a listing may and may not do

Listing, rebuilding the index and reading a career for a new game never open a career for play and
never change one of its bytes. A career left with a hot rollback journal by a crash is read through a
recovered **copy** (the journal and the file are copied together and SQLite rolls back in the copy),
so it stays listed with the names of its last committed state. A career another process holds, or a
disk that does not answer, is reported as unreadable *for now* and is not called damaged; an index
that would hide it is not saved. Older careers are listed with their schema version and with the
manager and club read from the two tables every version has; a career too old to read them says so
(`menu.olderVersionNotice`) instead of showing a name or "unemployed" the file never gave.

### Backups, duplicates and restores

All three are snapshots of the **committed** state made with SQLite's `VACUUM INTO` into a temporary
file, proved readable (same schema version, `integrity_check`), and only then given their final name.
A failure leaves no partial file and the source untouched.

* **Back up** writes `saves/backups/<save-id>.manual.<UTC time>.db`. At most ten manual copies are
  kept per career; only the oldest *usable* ones beyond that are removed, never the newest, never one
  that cannot be read, never the automatic upgrade copy.
* The automatic copy made before a schema upgrade (`<save-id>.db.pre-v063.bak`) is listed too, with
  the schema it is at: it is the way back to an older build.
* **Duplicate** and **Restore as new career** install a snapshot as a *new* career with its own id.
  Nothing is overwritten; deleting the old one is a separate, confirmed step.

### Rolling back to the previous build

Opening a career with this build upgrades its file (v081 is current) after the automatic copy above.
An older build cannot read the upgraded file. To go back: close the game, install the older build, and
restore the career's automatic copy (or any earlier backup) as a new career with *this* build's
Load Game screen **before** uninstalling it, or copy the `.bak` file to a `.db` name inside the saves
folder of the older build. Always keep the whole saves folder copy the first time a build is tried.
