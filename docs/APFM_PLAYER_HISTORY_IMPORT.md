# Recorded player careers: the history file

The FM24 world import can give real players the career their data source records. It reads an
optional SQLite file named `player_history.db` placed **beside `world.db`**. Without it, imported
players have no earlier career and none is invented.

The file holds data from your own copy of a game or another source you are allowed to use. It is
personal: it is ignored by git and must never be committed, shipped or published.

## Producing it from your FM save

`world.db` does not carry career records, but the Football Manager save it was extracted from does.
`scripts/fm-history/extract_career_history.py` reads both, read-only, and writes the file. It needs
the `fmsave` reader (MIT-licensed) that your extraction project already uses, and refuses a save
that is not the one `world.db` was built from.

```bash
~/apfootballmanager/importer/.venv/bin/python -I -B scripts/fm-history/extract_career_history.py \
    --save "$HOME/apfootballmanager/data/raw/2026-27 SEASON FREE SAVE GAME.fm" \
    --world-db "$HOME/apfootballmanager/data/world.db" \
    --out "$HOME/apfootballmanager/data/player_history.db" \
    --fmsave "$HOME/apfootballmanager/importer/vendor/fmsave/src"
```

Then rebuild the FM24 world from the world screen (or with `apfm-import`).

What an FM save records, per player, season and club: whether the spell was a loan or a youth spell,
**league** appearances and **league** goals (either may be unrecorded). It records no assists. The
season label is the season's first calendar year. Seasons after the one before the world's start are
not imported.

Players are matched by their save's unique id and checked by birth date; a person whose unique id
is shared with another is left out. Nobody is matched by name.

## Format (version 1)

Any lawful source can write the same file.

```sql
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
-- required keys:
--   format_version   '1'
--   world_db_sha256  SHA-256 of the world.db it was built for (another world.db is refused)
--   scope            'league' | 'all_competitions': which matches the counts cover
--   producer         free text, recorded in the world's build facts
CREATE TABLE player (person_id INTEGER PRIMARY KEY, birth_date TEXT NOT NULL);
-- person_id is world.db person.id; birth_date must equal the world's (YYYY-MM-DD)
CREATE TABLE spell (
    person_id INTEGER NOT NULL REFERENCES player(person_id),
    ordinal INTEGER NOT NULL,      -- keeps the source's order within a season
    season INTEGER NOT NULL,       -- 2017 for 2017/18
    club_save_ref INTEGER,         -- world.db club.save_ref, when the club is in world.db
    club_name TEXT NOT NULL,       -- '' when the source has no name
    loan INTEGER NOT NULL,
    youth INTEGER NOT NULL,
    appearances INTEGER,           -- NULL = unrecorded, never 0 for unknown
    goals INTEGER,
    assists INTEGER,
    PRIMARY KEY (person_id, ordinal)
);
```

## What the import refuses

| Case | Effect |
|---|---|
| File of another format, damaged, or built for another `world.db` | The whole import stops; the installed world is kept |
| A person not in the world | Ignored |
| Birth date differs from the world's | That person's record is refused |
| A senior appearance before age 12 | That person's record is refused |
| A season after the world's last completed one | That spell is left out |
| A youth spell with zero appearances and goals | Counts read as unrecorded (an FM save keeps no youth figures) |

The world's metadata records the file's checksum, producer and the number of players given a
career (`metadata.build.history`), and the install marker records the count.

## In the game

* Recorded careers are shown on the player's profile, apart from the seasons the career plays.
  Nothing the game simulates, awards or prices reads them.
* A career already saved receives them from an installed world of revision 11 or later when it is
  opened, if none of its real players has one yet. They are matched by player id, full name and
  birth date.
* Careers begun from an imported world before it marked its players as real had an invented past
  (a season at the current club for every year, with invented figures and awards). Opening such a
  save removes that invented past only; seasons the game played are never touched.
