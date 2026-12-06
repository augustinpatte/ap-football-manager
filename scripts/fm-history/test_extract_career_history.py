"""Tests of the career-history extractor on synthetic bytes. No game data is used.

Run: python3 -m unittest discover -s scripts/fm-history
"""

import sqlite3
import struct
import tempfile
import unittest
from pathlib import Path

import extract_career_history as x

NULL_DATE = struct.pack("<HH", 1, 1900)


def record(season, kind=0, apps=0, goals=0, club=10):
    """One 40-byte career record in the save's layout."""
    return (
        struct.pack("<HH", season, season)
        + bytes([kind, apps, goals])
        + struct.pack("<IIIII", x.ABSENT, club, club, 7, 7)
        + bytes([0])
        + NULL_DATE * 3
    )


def archive(records):
    return x.ARCHIVE_HEADER + b"".join(records)


def index(lists, singles=(), free=()):
    """The history index: singles, then lists stored as deltas, then free units."""

    def words(values):
        return struct.pack("<I", len(values)) + b"".join(struct.pack("<I", v) for v in values)

    body = x.INDEX_HEADER + words(list(singles)) + struct.pack("<I", len(lists))
    for offsets in lists:
        previous, deltas = 0, []
        for offset in offsets:
            deltas.append((offset - previous) & x.ABSENT)
            previous = deltas[-1]
        body += words(deltas)
    return body + words(list(free)) + struct.pack("<I", x.RECORD_BYTES) + x.INDEX_FOOTER


class HistoryLists(unittest.TestCase):
    def test_each_list_reads_its_own_records_in_stored_order(self):
        """Given two lists over one archive, when read, then each holds its records in order."""
        dt = archive([record(2015, club=1), record(2016, club=2), record(2019, club=3)])
        ls = index([[0, 40], [80]])

        lists = x.read_history_lists(ls, dt)

        self.assertEqual([[s.season for s in one] for one in lists], [[2015, 2016], [2019]])
        self.assertEqual([s.club_uid for s in lists[0]], [1, 2])

    def test_an_unrecorded_count_is_unknown_and_a_zero_is_a_zero(self):
        """Given 255 for appearances and 0 for goals, when decoded, then appearances are unknown
        and goals are zero."""
        spell = x.decode_spell(record(2017, apps=x.UNKNOWN_COUNT, goals=0))

        self.assertIsNone(spell.appearances)
        self.assertEqual(spell.goals, 0)

    def test_the_kind_bits_mark_a_loan_and_a_youth_spell(self):
        """Given kinds 0, 1, 2 and 3, when decoded, then bit one is a loan and bit two youth."""
        flags = [(s.loan, s.youth) for s in (x.decode_spell(record(2017, kind=k)) for k in range(4))]

        self.assertEqual(flags, [(False, False), (True, False), (False, True), (True, True)])

    def test_an_undated_record_has_no_season(self):
        """Given the null year 1900, when decoded, then there is no season."""
        self.assertIsNone(x.decode_spell(record(1900)).season)

    def test_an_offset_outside_the_archive_is_refused(self):
        """Given a list pointing past the archive, when read, then it is refused."""
        with self.assertRaises(x.HistoryFormatError):
            x.read_history_lists(index([[40]]), archive([record(2015)]))

    def test_a_record_claimed_by_two_lists_is_refused(self):
        """Given two lists naming the same record, when read, then it is refused."""
        with self.assertRaises(x.HistoryFormatError):
            x.read_history_lists(index([[0], [0]]), archive([record(2015)]))

    def test_trailing_bytes_after_the_footer_are_refused(self):
        """Given an index with bytes after its footer, when read, then it is refused."""
        with self.assertRaises(x.HistoryFormatError):
            x.read_history_lists(index([[0]]) + b"\x00", archive([record(2015)]))


class OwnerTable(unittest.TestCase):
    @staticmethod
    def table(uids):
        return struct.pack("<I", len(uids)) + b"".join(
            struct.pack("<II", uid, i) for i, uid in enumerate(uids)
        )

    def test_the_table_gives_each_unique_id_its_list(self):
        """Given a counted table of ascending ids and consecutive list indices, among other bytes,
        when searched, then each id maps to its list."""
        database = b"\x07" * 37 + struct.pack("<I", 3) + b"noise---" + self.table([5, 9, 40]) + b"z"

        self.assertEqual(x.find_owner_table(database, 3), {5: 0, 9: 1, 40: 2})

    def test_ids_out_of_order_are_not_a_table(self):
        """Given the right count but descending ids, when searched, then nothing is accepted."""
        with self.assertRaises(x.HistoryFormatError):
            x.find_owner_table(self.table([40, 9, 5]), 3)

    def test_two_tables_of_the_same_size_are_ambiguous(self):
        """Given two valid tables, when searched, then the extraction refuses to choose."""
        with self.assertRaises(x.HistoryFormatError):
            x.find_owner_table(self.table([1, 2]) + b"--" + self.table([3, 4]), 2)


class ClubIds(unittest.TestCase):
    def test_a_clubs_unique_id_is_the_stored_id_of_the_physically_next_record(self):
        """Given a club followed by a record the club reader rejects and then another club,
        when its unique id is read, then it comes from the record physically next to it, not
        from the next accepted one."""

        def header(index, uid):
            return struct.pack("<III", index, uid, uid) + b"\x00"

        database = header(578, 881) + b"a" * 20 + header(579, 884) + b"b" * 20 + header(580, 885)

        self.assertEqual(x.next_record_uid(database, 578, 0, len(database)), 884)

    def test_zeros_that_look_like_a_header_inside_a_record_are_not_one(self):
        """Given the next index followed by zeros inside a record, before the real next header,
        when read, then the zeros are skipped."""

        def header(index, uid):
            return struct.pack("<III", index, uid, uid) + b"\x00"

        database = header(813, 1173) + header(814, 0) + b"c" * 8 + header(814, 1174)

        self.assertEqual(x.next_record_uid(database, 813, 13, len(database)), 1174)

    def test_a_club_with_no_following_record_has_no_unique_id(self):
        """Given nothing after the club, when read, then there is no unique id."""
        self.assertIsNone(x.next_record_uid(b"\x00" * 64, 578, 0, 64))


class Sidecar(unittest.TestCase):
    def world(self, path):
        db = sqlite3.connect(path)
        db.executescript(
            """
            CREATE TABLE person (id INTEGER PRIMARY KEY, fm_uid INTEGER, birth_date TEXT,
                                 fm_uid_status TEXT);
            CREATE TABLE player (person_id INTEGER PRIMARY KEY);
            CREATE TABLE club (id INTEGER PRIMARY KEY, save_ref INTEGER);
            CREATE TABLE import_run (id INTEGER PRIMARY KEY, source_sha256 TEXT, game_version TEXT);
            INSERT INTO person VALUES (1, 500, '1998-12-20', 'unique');
            INSERT INTO person VALUES (2, 600, '1990-01-01', 'partagé');
            INSERT INTO person VALUES (3, 600, '1991-01-01', 'partagé');
            INSERT INTO person VALUES (4, 700, '1980-01-01', 'unique');
            INSERT INTO person VALUES (5, 800, '1999-09-09', 'unique');
            INSERT INTO player VALUES (1), (2), (3), (5);
            INSERT INTO club VALUES (11, 826);
            INSERT INTO import_run VALUES (1, 'abc', '24.3.0');
            """
        )
        db.commit()
        db.close()

    def test_only_unambiguous_players_are_written_and_unknown_counts_stay_null(self):
        """Given a unique player, two people sharing an id and a non-player, when the sidecar is
        written, then only the unique player's spells are in it, matched to the world's club,
        with the unrecorded count NULL and a spell at an unnamed club kept without a name."""
        spells = [
            x.decode_spell(record(2016, apps=29, goals=15, club=826)),
            x.decode_spell(record(2017, kind=1, apps=x.UNKNOWN_COUNT, goals=0, club=999)),
        ]
        with tempfile.TemporaryDirectory() as folder:
            world, out = Path(folder) / "world.db", Path(folder) / "history.db"
            self.world(world)

            other = [x.decode_spell(record(2001, apps=1, goals=1, club=826))]
            summary = x.write_sidecar(
                out,
                world,
                lists=[other, spells, other, other],
                owners={500: 1, 600: 2, 700: 3, 800: 0},
                clubs={826: x.Club(save_ref=826, name="AS Monaco")},
                source_sha256="abc",
            )

            digest = x.sha256_of(world)
            db = sqlite3.connect(out)
            rows = db.execute(
                "SELECT person_id, season, club_save_ref, club_name, loan, appearances, goals, "
                "assists FROM spell ORDER BY person_id, ordinal"
            ).fetchall()
            meta = dict(db.execute("SELECT key, value FROM meta"))
            births = db.execute("SELECT person_id, birth_date FROM player ORDER BY person_id").fetchall()
            db.close()
        self.assertEqual(
            rows,
            [
                (1, 2016, 826, "AS Monaco", 0, 29, 15, None),
                (1, 2017, None, "", 1, None, 0, None),
                (5, 2001, 826, "AS Monaco", 0, 1, 1, None),
            ],
        )
        self.assertEqual(births, [(1, "1998-12-20"), (5, "1999-09-09")])
        self.assertEqual(meta["source_sha256"], "abc")
        self.assertEqual(meta["format_version"], "1")
        self.assertEqual(meta["world_db_sha256"], digest)
        self.assertEqual(meta["scope"], "league")
        self.assertEqual(summary.spells_without_a_club, 1)
        self.assertEqual(summary.shared_ids, 2)

    def test_a_save_that_is_not_the_one_world_db_was_built_from_is_refused(self):
        """Given another save's checksum, when writing, then nothing is written."""
        with tempfile.TemporaryDirectory() as folder:
            world, out = Path(folder) / "world.db", Path(folder) / "history.db"
            self.world(world)

            with self.assertRaises(x.HistoryFormatError):
                x.write_sidecar(out, world, lists=[], owners={}, clubs={}, source_sha256="other")

            self.assertFalse(out.exists())

    def test_the_output_may_not_be_one_of_the_inputs(self):
        """Given world.db itself as the output, when writing, then it is refused and unchanged."""
        with tempfile.TemporaryDirectory() as folder:
            world = Path(folder) / "world.db"
            self.world(world)
            before = world.read_bytes()

            with self.assertRaises(x.HistoryFormatError):
                x.write_sidecar(world, world, lists=[], owners={}, clubs={}, source_sha256="abc")

            self.assertEqual(world.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
