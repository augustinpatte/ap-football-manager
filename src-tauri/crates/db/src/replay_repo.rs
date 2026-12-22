//! Versioned storage for M12 replay documents.

use crate::compression::{deflate, inflate};
use rusqlite::{Connection, OptionalExtension, params};

const GAME_PERSISTENCE_LOAD_ERROR: &str = "be.error.gamePersistence.loadFailed";
const GAME_PERSISTENCE_WRITE_ERROR: &str = "be.error.gamePersistence.writeFailed";

pub const REPLAY_SCHEMA_VERSION: i64 = 1;

/// Replays a career keeps: the most recently stored ones. A replay is every player's and the ball's
/// position at every tick of a match, 96 MB as JSON and some 6 MB deflated; stored without a bound,
/// twenty matches watched cost over a hundred megabytes and a season's a good fraction of a gigabyte.
/// The match itself is kept in full by the result, the statistics and the match history; only the
/// 2D film of it is bounded, and nothing but watching it again needs it.
pub const REPLAYS_KEPT: i64 = 5;

/// The `schema_version` of a match whose replay was stored and has since been dropped. No document
/// has it, so every reader, earlier releases included, finds no replay there; it only lets the
/// calendar say "no longer kept" instead of "never recorded". A few dozen bytes a match.
const DROPPED: i64 = 0;

/// Stores the replay deflated, then drops all but the [`REPLAYS_KEPT`] most recently stored,
/// leaving a mark where each was. Storing a fixture's replay again makes it the most recent (the
/// row is replaced, and a replaced row is a new one).
pub fn save(
    connection: &Connection,
    competition_id: &str,
    fixture_id: &str,
    replay_json: &str,
) -> Result<(), String> {
    let replay_z = deflate(replay_json).map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    connection
        .execute(
            "INSERT OR REPLACE INTO match_replays
                (competition_id, fixture_id, schema_version, replay_json, replay_z)
             VALUES (?1, ?2, ?3, '', ?4)",
            params![competition_id, fixture_id, REPLAY_SCHEMA_VERSION, replay_z],
        )
        .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    connection
        .execute(
            "UPDATE match_replays SET schema_version = ?2, replay_json = '', replay_z = NULL
             WHERE schema_version <> ?2 AND rowid NOT IN (
                SELECT rowid FROM match_replays WHERE schema_version <> ?2
                ORDER BY rowid DESC LIMIT ?1)",
            [REPLAYS_KEPT, DROPPED],
        )
        .map(|_| ())
        .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())
}

/// A match whose 2D replay is, or was, in the career's database.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct StoredReplay {
    pub competition_id: String,
    pub fixture_id: String,
    /// Whether it can still be watched, or was dropped for more recent ones.
    pub kept: bool,
}

/// Every match a replay was stored for, without reading a single document. A match that is not
/// listed never had one, or lost it under a release that kept no mark.
pub fn list(connection: &Connection) -> Result<Vec<StoredReplay>, String> {
    let read = || -> rusqlite::Result<Vec<StoredReplay>> {
        connection
            .prepare("SELECT competition_id, fixture_id, schema_version FROM match_replays")?
            .query_map([], |row| {
                Ok(StoredReplay {
                    competition_id: row.get(0)?,
                    fixture_id: row.get(1)?,
                    kept: row.get::<_, i64>(2)? == REPLAY_SCHEMA_VERSION,
                })
            })?
            .collect()
    };
    read().map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())
}

pub fn load(
    connection: &Connection,
    competition_id: &str,
    fixture_id: &str,
) -> Result<Option<String>, String> {
    let stored: Option<(String, Option<Vec<u8>>)> = connection
        .query_row(
            "SELECT replay_json, replay_z FROM match_replays
             WHERE competition_id = ?1 AND fixture_id = ?2 AND schema_version = ?3",
            params![competition_id, fixture_id, REPLAY_SCHEMA_VERSION],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;
    match stored {
        Some((_, Some(bytes))) => inflate(&bytes)
            .map(Some)
            .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string()),
        Some((json, None)) => Ok(Some(json)),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::{REPLAY_SCHEMA_VERSION, REPLAYS_KEPT, StoredReplay, list, load, save};
    use crate::game_database::GameDatabase;

    /// Given two fixtures in different competitions, when their replays are saved, then each stable key returns its own document.
    #[test]
    fn replays_are_scoped_by_competition_and_fixture() {
        let database = GameDatabase::open_in_memory().expect("database");
        save(
            database.conn(),
            "league-a",
            "fixture-1",
            "{\"home_team\":\"A\"}",
        )
        .expect("save");
        save(
            database.conn(),
            "cup-b",
            "fixture-1",
            "{\"home_team\":\"B\"}",
        )
        .expect("save");
        assert_eq!(
            load(database.conn(), "league-a", "fixture-1").expect("load"),
            Some("{\"home_team\":\"A\"}".into())
        );
        assert_eq!(
            load(database.conn(), "cup-b", "fixture-1").expect("load"),
            Some("{\"home_team\":\"B\"}".into())
        );
    }

    /// Given more replays stored than a career keeps,
    /// When one more is saved,
    /// Then the most recent ones are there and the oldest is gone.
    #[test]
    fn only_the_most_recent_replays_are_kept() {
        let database = GameDatabase::open_in_memory().expect("database");
        for n in 0..(REPLAYS_KEPT + 3) {
            save(
                database.conn(),
                "league",
                &format!("fixture-{n}"),
                &format!("{{\"n\":{n}}}"),
            )
            .expect("save");
        }
        let stored: i64 = database
            .conn()
            .query_row(
                "SELECT COUNT(*) FROM match_replays WHERE replay_z IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .expect("count");
        assert_eq!(stored, 5, "a career keeps its five most recent replays");
        let kept = |n: i64| load(database.conn(), "league", &format!("fixture-{n}")).expect("load");
        assert_eq!(kept(0), None);
        assert_eq!(kept(2), None);
        assert_eq!(kept(3), Some("{\"n\":3}".to_string()));
        assert_eq!(
            kept(REPLAYS_KEPT + 2),
            Some(format!("{{\"n\":{}}}", REPLAYS_KEPT + 2))
        );
    }

    /// Given a career that has dropped its oldest replays,
    /// When the stored ones are listed,
    /// Then those kept can be watched, those dropped are known to have been there, a match that had
    ///      none is not named, and a dropped one stored again is kept again.
    #[test]
    fn the_list_tells_a_kept_replay_from_a_dropped_one() {
        let database = GameDatabase::open_in_memory().expect("database");
        for n in 0..(REPLAYS_KEPT + 2) {
            save(database.conn(), "league", &format!("fixture-{n}"), "{}").expect("save");
        }
        let kept = |fixture: &str| {
            list(database.conn())
                .expect("list")
                .into_iter()
                .find(|replay: &StoredReplay| replay.fixture_id == fixture)
                .map(|replay| replay.kept)
        };
        assert_eq!(kept("fixture-0"), Some(false));
        assert_eq!(kept("fixture-1"), Some(false));
        assert_eq!(kept("fixture-2"), Some(true));
        assert_eq!(kept("never-recorded"), None);

        save(database.conn(), "league", "fixture-0", "{}").expect("save");
        assert_eq!(kept("fixture-0"), Some(true));
        assert_eq!(
            kept("fixture-2"),
            Some(false),
            "the marks do not use up places"
        );
        let watchable = list(database.conn()).expect("list");
        assert_eq!(watchable.iter().filter(|r| r.kept).count(), 5);
    }

    /// Given a full set of replays,
    /// When the oldest is stored again,
    /// Then it is the most recent, and the next one saved removes the one that is now oldest.
    #[test]
    fn storing_a_replay_again_makes_it_the_most_recent() {
        let database = GameDatabase::open_in_memory().expect("database");
        for n in 0..REPLAYS_KEPT {
            save(database.conn(), "league", &format!("fixture-{n}"), "{}").expect("save");
        }
        save(database.conn(), "league", "fixture-0", "{\"again\":true}").expect("save");
        save(database.conn(), "league", "fixture-new", "{}").expect("save");
        let load = |f: &str| load(database.conn(), "league", f).expect("load");
        assert_eq!(load("fixture-1"), None);
        assert_eq!(load("fixture-0"), Some("{\"again\":true}".to_string()));
    }

    /// Given a replay as large as a real one,
    /// When it is stored,
    /// Then the row holds it deflated (a small fraction of the JSON), and it loads back exactly.
    #[test]
    fn a_replay_is_stored_deflated_and_loads_back_exactly() {
        let database = GameDatabase::open_in_memory().expect("database");
        let json = format!(
            "[{}]",
            (0..20_000)
                .map(|tick| format!(
                    "{{\"tick\":{tick},\"x\":{},\"y\":{}}}",
                    tick % 105,
                    tick % 68
                ))
                .collect::<Vec<_>>()
                .join(",")
        );
        save(database.conn(), "league", "fixture", &json).expect("save");
        let (stored_json, stored_z): (String, Vec<u8>) = database
            .conn()
            .query_row(
                "SELECT replay_json, replay_z FROM match_replays",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("row");
        assert!(stored_json.is_empty());
        assert!(stored_z.len() * 5 < json.len());
        assert_eq!(
            load(database.conn(), "league", "fixture").expect("load"),
            Some(json)
        );
    }

    /// Given a replay stored before replays were deflated,
    /// When it is loaded,
    /// Then it reads as it always did.
    #[test]
    fn a_legacy_json_replay_still_loads() {
        let database = GameDatabase::open_in_memory().expect("database");
        database
            .conn()
            .execute(
                "INSERT INTO match_replays (competition_id, fixture_id, schema_version, replay_json)
                 VALUES ('league', 'old', ?1, '{\"old\":1}')",
                [REPLAY_SCHEMA_VERSION],
            )
            .expect("insert");
        assert_eq!(
            load(database.conn(), "league", "old").expect("load"),
            Some("{\"old\":1}".to_string())
        );
    }

    /// Given a replay stored as plain JSON by an earlier version
    /// When five more are stored after it
    /// Then it is dropped with its text: the row left behind only says that it was there.
    #[test]
    fn a_legacy_json_replay_is_dropped_with_its_text() {
        let database = GameDatabase::open_in_memory().unwrap();
        let conn = database.conn();
        conn.execute(
            "INSERT INTO match_replays (competition_id, fixture_id, schema_version, replay_json)
             VALUES ('league', 'old', 1, '{\"frames\":[]}')",
            [],
        )
        .unwrap();
        for index in 0..REPLAYS_KEPT {
            save(conn, "league", &format!("new-{index}"), "{}").unwrap();
        }
        let left: String = conn
            .query_row(
                "SELECT replay_json FROM match_replays WHERE fixture_id = 'old'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(left, "");
        assert!(
            list(conn)
                .unwrap()
                .iter()
                .any(|replay| replay.fixture_id == "old" && !replay.kept)
        );
    }

    /// Given a stored replay whose deflated bytes are damaged,
    /// When it is loaded,
    /// Then the player is told through the translated error, not through a library's message.
    #[test]
    fn a_damaged_replay_fails_with_a_translated_error() {
        let database = GameDatabase::open_in_memory().expect("database");
        database
            .conn()
            .execute(
                "INSERT INTO match_replays (competition_id, fixture_id, schema_version, replay_json, replay_z)
                 VALUES ('league', 'bad', ?1, '', X'789cdeadbeef')",
                [REPLAY_SCHEMA_VERSION],
            )
            .expect("insert");
        assert_eq!(
            load(database.conn(), "league", "bad").unwrap_err(),
            "be.error.gamePersistence.loadFailed"
        );
    }
}
