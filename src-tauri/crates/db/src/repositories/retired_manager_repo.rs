use crate::compression::{deflate, inflate};
use domain::manager::Manager;
use rusqlite::{Connection, params};

const GAME_PERSISTENCE_LOAD_ERROR: &str = "be.error.gamePersistence.loadFailed";
const GAME_PERSISTENCE_WRITE_ERROR: &str = "be.error.gamePersistence.writeFailed";

/// Archives retired managers and removes their active rows, in the caller's transaction so the
/// two halves commit together or not at all. Insert-only by id: a record already archived is
/// never rewritten, whatever the payload now says.
pub fn archive_retired_managers(conn: &Connection, retired: &[Manager]) -> Result<(), String> {
    // Stored deflated (v068); a manager archived before that keeps his JSON column and is still read.
    // Compressing the whole archive on every save, only for the insert to be ignored, cost more
    // than writing it: a record already held is left alone before it is encoded.
    let stored = super::changed_rows::stored_keys(conn, "retired_managers", "manager_id")
        .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    for manager in retired {
        if !stored.contains(&manager.id) {
            let json = serde_json::to_string(manager)
                .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
            let record_z = deflate(&json).map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
            conn.execute(
                "INSERT INTO retired_managers (manager_id, record_json, record_z) VALUES (?1, '', ?2)",
                params![manager.id, record_z],
            )
            .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
        }
        conn.execute("DELETE FROM managers WHERE id = ?1", params![manager.id])
            .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    }
    Ok(())
}

/// The archive, with each record's `display_name` recomputed: a manager archived before they
/// could be known by a short name was stored without one, and serde would hand back `""`.
pub fn load_retired_managers(conn: &Connection) -> Result<Vec<Manager>, String> {
    let mut stmt = conn
        .prepare("SELECT record_json, record_z FROM retired_managers ORDER BY manager_id")
        .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;
    stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<Vec<u8>>>(1)?))
    })
    .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?
    .map(|row| {
        let (json, compressed) = row.map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;
        let json = match compressed {
            Some(bytes) => inflate(&bytes).map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?,
            None => json,
        };
        let mut manager: Manager =
            serde_json::from_str(&json).map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;
        manager.refresh_display_name();
        Ok(manager)
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_database::GameDatabase;

    /// Given a manager archived by this build,
    /// When the archive is read,
    /// Then they come back whole from a deflated row with no JSON beside it, and a manager stored
    /// as JSON before v068 loads next to them.
    #[test]
    fn a_new_retired_manager_is_stored_deflated_and_a_json_one_still_loads() {
        let db = GameDatabase::open_in_memory().unwrap();
        let make = |id: &str| {
            Manager::new(
                id.into(),
                "Ada".into(),
                "Lovelace".into(),
                "1950-01-01".into(),
                "England".into(),
            )
        };
        let legacy = make("mgr-a-legacy");
        db.conn()
            .execute(
                "INSERT INTO retired_managers (manager_id, record_json) VALUES (?1, ?2)",
                params!["mgr-a-legacy", serde_json::to_string(&legacy).unwrap()],
            )
            .unwrap();
        let fresh = make("mgr-b-new");
        archive_retired_managers(db.conn(), std::slice::from_ref(&fresh)).unwrap();

        let (json, z): (String, Option<Vec<u8>>) = db
            .conn()
            .query_row(
                "SELECT record_json, record_z FROM retired_managers WHERE manager_id = 'mgr-b-new'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert!(json.is_empty() && z.is_some());
        // Every later save archives the whole list again: the stored records stand.
        let mut renamed = make("mgr-b-new");
        renamed.first_name = "Changed".into();
        archive_retired_managers(db.conn(), &[legacy, renamed]).unwrap();
        let loaded = load_retired_managers(db.conn()).unwrap();
        assert_eq!(
            loaded.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            vec!["mgr-a-legacy", "mgr-b-new"]
        );
        assert_eq!(loaded[1].first_name, "Ada");
    }

    /// Given a deflated manager record that has been damaged,
    /// When the archive is read,
    /// Then the load fails with its translated error.
    #[test]
    fn a_damaged_deflated_manager_fails_the_load() {
        let db = GameDatabase::open_in_memory().unwrap();
        db.conn()
            .execute(
                "INSERT INTO retired_managers (manager_id, record_json, record_z) VALUES ('m', '', ?1)",
                params![vec![9u8, 9, 9]],
            )
            .unwrap();
        assert_eq!(
            load_retired_managers(db.conn()).unwrap_err(),
            "be.error.gamePersistence.loadFailed"
        );
    }

    /// Given a manager archived before v057, whose record has no `display_name`
    /// When the archive is loaded
    /// Then they come back called by their first and last name.
    #[test]
    fn a_manager_archived_before_display_names_is_called_by_their_name() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut stored = serde_json::to_value(Manager::new(
            "mgr-old".into(),
            "Ada".into(),
            "Lovelace".into(),
            "1950-01-01".into(),
            "England".into(),
        ))
        .unwrap();
        stored.as_object_mut().unwrap().remove("display_name");
        db.conn()
            .execute(
                "INSERT INTO retired_managers (manager_id, record_json) VALUES (?1, ?2)",
                params!["mgr-old", stored.to_string()],
            )
            .unwrap();

        let loaded = load_retired_managers(db.conn()).unwrap();

        assert_eq!(loaded[0].display_name, "Ada Lovelace");
    }

    /// Given an archived manager whose record carries a blank known-as name
    /// When the archive is loaded
    /// Then they are called by their full name and keep no known-as.
    #[test]
    fn an_archived_manager_with_a_blank_known_as_is_called_by_their_name() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut stored = serde_json::to_value(Manager::new(
            "mgr-old".into(),
            "Ada".into(),
            "Lovelace".into(),
            "1950-01-01".into(),
            "England".into(),
        ))
        .unwrap();
        stored["known_as"] = serde_json::json!("   ");
        db.conn()
            .execute(
                "INSERT INTO retired_managers (manager_id, record_json) VALUES (?1, ?2)",
                params!["mgr-old", stored.to_string()],
            )
            .unwrap();

        let loaded = load_retired_managers(db.conn()).unwrap();

        assert_eq!(loaded[0].display_name, "Ada Lovelace");
        assert_eq!(loaded[0].known_as, None);
    }
}
