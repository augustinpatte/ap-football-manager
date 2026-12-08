#!/usr/bin/env python3
"""Extracts real players' career histories from your own Football Manager save.

Reads a .fm save and the world.db built from it, both read-only, and writes a small SQLite
sidecar (`player_history.db`) that the FM24 world import reads when it sits beside world.db.
Nothing is downloaded or sent anywhere; the sidecar holds data from your save and stays on your
machine (it is never part of the game or the repository).

Usage (with the Python that has the `fmsave` reader and its dependencies):

    python3 -I -B extract_career_history.py \\
        --save "career.fm" --world-db world.db --out player_history.db --fmsave path/to/fmsave/src

What the save records, per player and season: the club, whether the spell was a loan or a youth
spell, league appearances and league goals (either may be unrecorded). Assists are not recorded.
See docs/systems/player-history-import.md for the sidecar format, which any lawful source can fill.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import sqlite3
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

EXTRACTOR_VERSION = "1"
FORMAT_VERSION = 1

ABSENT = 0xFFFFFFFF
UNKNOWN_COUNT = 255
RECORD_BYTES = 40
ARCHIVE_HEADER = b"\x03\x01tmc.\x03\x00"
INDEX_HEADER = b"\x03\x01tad.\x04\x00"
INDEX_FOOTER = b"\x03\x00"
LOAN_BIT = 1
YOUTH_BIT = 2
# The save writes 1900 where there is no year.
FIRST_REAL_SEASON = 1950

_U32 = struct.Struct("<I")


class HistoryFormatError(Exception):
    """The bytes are not laid out as this extractor expects. Nothing is written."""


@dataclass(frozen=True)
class Spell:
    season: int | None
    loan: bool
    youth: bool
    appearances: int | None
    goals: int | None
    club_uid: int | None


@dataclass(frozen=True)
class Club:
    save_ref: int | None
    name: str


@dataclass
class Summary:
    players_with_history: int = 0
    players_without_history: int = 0
    shared_ids: int = 0
    spells: int = 0
    spells_without_a_club: int = 0
    spells_without_a_season: int = 0


def decode_spell(record: bytes) -> Spell:
    season = struct.unpack_from("<H", record, 0)[0]
    kind, appearances, goals = record[4], record[5], record[6]
    club = _U32.unpack_from(record, 11)[0]
    return Spell(
        season=season if season >= FIRST_REAL_SEASON else None,
        loan=bool(kind & LOAN_BIT),
        youth=bool(kind & YOUTH_BIT),
        appearances=None if appearances == UNKNOWN_COUNT else appearances,
        goals=None if goals == UNKNOWN_COUNT else goals,
        club_uid=None if club == ABSENT else club,
    )


def read_history_lists(index: bytes, archive: bytes) -> list[list[Spell]]:
    """Every history list of the save, in the save's list order. Refuses any structure that does
    not walk to the last byte, or that claims one record twice."""
    if not index.startswith(INDEX_HEADER):
        raise HistoryFormatError("the history index does not start with its header")
    if not archive.startswith(ARCHIVE_HEADER) or (len(archive) - 8) % RECORD_BYTES:
        raise HistoryFormatError("the history archive header or record alignment is wrong")
    position = len(INDEX_HEADER)

    def word() -> int:
        nonlocal position
        if position + 4 > len(index):
            raise HistoryFormatError("the history index ends inside a word")
        value = _U32.unpack_from(index, position)[0]
        position += 4
        return value

    def words(deltas: bool) -> list[int]:
        count = word()
        if count > (len(index) - position) // 4:
            raise HistoryFormatError("a history list count runs past the index")
        values, previous = [], 0
        for _ in range(count):
            value = word()
            values.append((value + previous) & ABSENT if deltas else value)
            previous = value
        return values

    words(deltas=False)  # single records, owned by no list
    list_count = word()
    if list_count > (len(index) - position) // 4:
        raise HistoryFormatError("the history list count runs past the index")
    offsets = [words(deltas=True) for _ in range(list_count)]
    words(deltas=False)  # free records
    if word() != RECORD_BYTES or index[position:] != INDEX_FOOTER:
        raise HistoryFormatError("the history index does not end as expected")

    claimed = set()
    payload = len(archive) - 8
    lists = []
    for one in offsets:
        spells = []
        for offset in one:
            if offset % RECORD_BYTES or not 0 <= offset <= payload - RECORD_BYTES:
                raise HistoryFormatError("a history reference is outside the archive")
            if offset in claimed:
                raise HistoryFormatError("two history lists claim one record")
            claimed.add(offset)
            spells.append(decode_spell(archive[8 + offset : 8 + offset + RECORD_BYTES]))
        lists.append(spells)
    return lists


def find_owner_table(game_db: bytes, list_count: int) -> dict[int, int]:
    """The save's table of `[unique id, list index]`: a count equal to the number of lists,
    then that many pairs with ascending ids and consecutive indices. Exactly one must exist."""
    if list_count <= 0:
        raise HistoryFormatError("there are no history lists to own")
    needle = _U32.pack(list_count)
    found = []
    start = game_db.find(needle)
    while start >= 0:
        table = _read_owner_table(game_db, start + 4, list_count)
        if table is not None:
            found.append(table)
        start = game_db.find(needle, start + 1)
    if len(found) != 1:
        raise HistoryFormatError(f"expected one history owner table, found {len(found)}")
    return found[0]


def _read_owner_table(game_db: bytes, base: int, count: int) -> dict[int, int] | None:
    if base + 8 * count > len(game_db):
        return None
    table, previous = {}, -1
    for index in range(count):
        uid, stored = struct.unpack_from("<II", game_db, base + 8 * index)
        if stored != index or uid <= previous:
            return None
        table[uid] = index
        previous = uid
    return table


def next_record_uid(game_db: bytes, stored_index: int, start: int, end: int) -> int | None:
    """A club's unique id: the stored id in the header of the record physically after it,
    `[index + 1][id][id][0]`, whether or not the club reader accepts that record."""
    needle = _U32.pack(stored_index + 1)
    position = game_db.find(needle, start, end)
    while position >= 0:
        if position + 13 <= len(game_db):
            first, second = struct.unpack_from("<II", game_db, position + 4)
            # Runs of zeros inside a record also read as two equal words: no club has id zero.
            if first == second and first not in (0, ABSENT) and game_db[position + 12] == 0:
                return first
        position = game_db.find(needle, position + 1, end)
    return None


def read_clubs(game_db: bytes) -> dict[int, Club]:
    """Clubs by unique id, using the `fmsave` club record scan."""
    from fmsave._layouts import fm26_26_3_2 as layouts
    from fmsave.readers import clubs as reader

    records, _end = reader._scan_club_records(game_db, layouts.CLUB_RECORDS)
    records.sort(key=lambda r: r.record_start)
    clubs = {}
    for position, record in enumerate(records):
        following = records[position + 1] if position + 1 < len(records) else None
        end = following.record_start + 16 if following else record.record_start + 65_536
        uid = next_record_uid(game_db, record.club_index - 1, record.record_start + 13, end)
        if uid is not None:
            clubs[uid] = Club(save_ref=record.uid, name=record.name)
    return clubs


def sha256_of(path: Path) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


SCHEMA = """
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE player (person_id INTEGER PRIMARY KEY, birth_date TEXT NOT NULL);
CREATE TABLE spell (
    person_id INTEGER NOT NULL REFERENCES player(person_id),
    ordinal INTEGER NOT NULL,
    season INTEGER NOT NULL,
    club_save_ref INTEGER,
    club_name TEXT NOT NULL,
    loan INTEGER NOT NULL,
    youth INTEGER NOT NULL,
    appearances INTEGER,
    goals INTEGER,
    assists INTEGER,
    PRIMARY KEY (person_id, ordinal)
);
"""


def write_sidecar(out, world_db, *, lists, owners, clubs, source_sha256) -> Summary:
    """Writes the sidecar for the players of `world_db`, matched by their unique id only. A
    person whose id another person shares is left out: nothing is matched by name."""
    out, world_db = Path(out), Path(world_db)
    if out.exists() and os.path.samefile(out, world_db):
        raise HistoryFormatError("the output must not be an input")
    world = sqlite3.connect(f"file:{world_db}?mode=ro&immutable=1", uri=True)
    try:
        run = world.execute("SELECT source_sha256 FROM import_run ORDER BY id DESC").fetchone()
        if run is None or run[0] != source_sha256:
            raise HistoryFormatError("world.db was not built from this save")
        people = world.execute(
            "SELECT p.id, p.fm_uid, p.birth_date, p.fm_uid_status FROM person p "
            "JOIN player pl ON pl.person_id = p.id ORDER BY p.id"
        ).fetchall()
    finally:
        world.close()

    summary = Summary()
    players, spells = [], []
    for person_id, uid, birth_date, status in people:
        if status != "unique":
            summary.shared_ids += 1
            continue
        owned = lists[owners[uid]] if uid in owners and birth_date else []
        rows = []
        for spell in owned:
            if spell.season is None:
                summary.spells_without_a_season += 1
                continue
            club = clubs.get(spell.club_uid)
            if club is None or not club.name.strip():
                # The season and its figures are recorded; the save holds no name for the club.
                summary.spells_without_a_club += 1
                club = Club(save_ref=None, name="")
            rows.append(
                (person_id, len(rows), spell.season, club.save_ref, club.name,
                 int(spell.loan), int(spell.youth), spell.appearances, spell.goals, None)
            )
        if rows:
            summary.players_with_history += 1
            players.append((person_id, birth_date))
            spells.extend(rows)
        else:
            summary.players_without_history += 1
    summary.spells = len(spells)

    meta = {
        "format_version": str(FORMAT_VERSION),
        "producer": f"apfm-fm-history {EXTRACTOR_VERSION}",
        "source_sha256": source_sha256,
        "world_db_sha256": sha256_of(world_db),
        "scope": "league",
    }
    staging = out.with_name(out.name + ".part")
    staging.unlink(missing_ok=True)
    sidecar = sqlite3.connect(staging)
    try:
        sidecar.executescript(SCHEMA)
        sidecar.executemany("INSERT INTO meta VALUES (?, ?)", sorted(meta.items()))
        sidecar.executemany("INSERT INTO player VALUES (?, ?)", players)
        sidecar.executemany("INSERT INTO spell VALUES (?,?,?,?,?,?,?,?,?,?)", spells)
        sidecar.commit()
    finally:
        sidecar.close()
    os.replace(staging, out)
    return summary


def extract(save: Path, world_db: Path, out: Path) -> Summary:
    from fmsave import _container

    if out.exists() and any(os.path.samefile(out, source) for source in (save, world_db)):
        raise HistoryFormatError("the output must not be an input")
    before = sha256_of(save), sha256_of(world_db)
    container = _container.read_index(save)
    game_db = _container.read_section(container, "game_db")
    lists = read_history_lists(
        _container.read_section(container, "pl_hist_ls"),
        _container.read_section(container, "pl_hist_dt"),
    )
    summary = write_sidecar(
        out,
        world_db,
        lists=lists,
        owners=find_owner_table(game_db, len(lists)),
        clubs=read_clubs(game_db),
        source_sha256=before[0],
    )
    if (sha256_of(save), sha256_of(world_db)) != before:
        raise HistoryFormatError("an input changed while it was being read")
    return summary


def main(arguments=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--save", required=True, type=Path, help="your .fm save (read only)")
    parser.add_argument("--world-db", required=True, type=Path, help="world.db built from it")
    parser.add_argument("--out", required=True, type=Path, help="the sidecar to write")
    parser.add_argument("--fmsave", type=Path, help="the `src` directory of the fmsave reader")
    options = parser.parse_args(arguments)
    if options.fmsave:
        sys.path.insert(0, str(options.fmsave.resolve()))
    try:
        summary = extract(options.save, options.world_db, options.out)
    except (HistoryFormatError, OSError, sqlite3.Error) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print(
        f"wrote {options.out}\n"
        f"players with a recorded career: {summary.players_with_history}\n"
        f"players without one:            {summary.players_without_history}\n"
        f"skipped (unique id shared):     {summary.shared_ids}\n"
        f"spells written:                 {summary.spells}\n"
        f"spells at an unnamed club:      {summary.spells_without_a_club}\n"
        f"spells dropped, no season:      {summary.spells_without_a_season}\n"
        f"sha256: {sha256_of(options.out)}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
