use domain::interactions::InteractionLedger;
use rusqlite::{Connection, OptionalExtension, params};

const GAME_PERSISTENCE_LOAD_ERROR: &str = "be.error.gamePersistence.loadFailed";
const GAME_PERSISTENCE_WRITE_ERROR: &str = "be.error.gamePersistence.writeFailed";

/// Stores the ledger of what the manager has said. Runs in the caller's transaction.
pub fn replace_interactions(conn: &Connection, ledger: &InteractionLedger) -> Result<(), String> {
    let json =
        serde_json::to_string(ledger).map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO manager_interactions (id, state_json) VALUES (1, ?1)",
        params![json],
    )
    .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    Ok(())
}

/// The stored ledger; a save from before it existed has none and starts with nothing said.
pub fn load_interactions(conn: &Connection) -> Result<InteractionLedger, String> {
    let json: Option<String> = conn
        .query_row(
            "SELECT state_json FROM manager_interactions WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;
    match json {
        Some(json) => {
            serde_json::from_str(&json).map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())
        }
        None => Ok(InteractionLedger::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_database::GameDatabase;
    use domain::interactions::{
        Choice, InteractionKind, InteractionRecord, Reaction, ReactionBand,
    };

    /// Given a ledger with a held meeting and a declined talk
    /// When it is saved and loaded from a database
    /// Then every field comes back as written, at values that are not their defaults.
    #[test]
    fn the_ledger_survives_a_save_and_load() {
        let db = GameDatabase::open_in_memory().expect("a database");
        let mut ledger = InteractionLedger::default();
        ledger.record(InteractionRecord {
            key: "meeting:club-9:2026-10-31".into(),
            club_id: "club-9".into(),
            kind: InteractionKind::TeamMeeting,
            date: "2026-10-31".into(),
            trigger: "fx-9".into(),
            choices: vec![Choice {
                topic: "poorRun".into(),
                option: "demand".into(),
            }],
            skipped: false,
            reactions: vec![Reaction {
                player_id: "p1".into(),
                player_name: "A. Player".into(),
                band: ReactionBand::Negative,
            }],
            mood: -2,
            match_effect: Some(domain::interactions::MatchEffect::SecondHalf),
        });
        ledger.record(InteractionRecord {
            key: "preTalk:c1:f1".into(),
            club_id: String::new(),
            kind: InteractionKind::PreMatchTalk,
            date: "2026-11-02".into(),
            trigger: String::new(),
            choices: vec![],
            skipped: true,
            reactions: vec![],
            mood: 0,
            match_effect: None,
        });

        replace_interactions(db.conn(), &ledger).expect("saves");
        let loaded = load_interactions(db.conn()).expect("loads");

        assert_eq!(loaded, ledger);
    }

    /// Given a save with no ledger row
    /// Then it loads as an empty ledger.
    #[test]
    fn a_save_without_a_ledger_loads_as_empty() {
        let db = GameDatabase::open_in_memory().expect("a database");
        let loaded = load_interactions(db.conn()).expect("loads");
        assert!(loaded.records.is_empty());
    }
}
