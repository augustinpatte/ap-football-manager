//! The career memory's parts, one JSON row each (see `v077_career_memory.sql`).

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};

const GAME_PERSISTENCE_LOAD_ERROR: &str = "be.error.gamePersistence.loadFailed";
const GAME_PERSISTENCE_WRITE_ERROR: &str = "be.error.gamePersistence.writeFailed";

pub const MILESTONES: &str = "milestones";
pub const DEVELOPMENT: &str = "development";
pub const SEASON_REVIEWS: &str = "seasonReviews";
pub const DYNAMICS: &str = "dynamics";

/// Stores one part. Runs in the caller's transaction.
pub fn replace_part<T: Serialize>(conn: &Connection, part: &str, state: &T) -> Result<(), String> {
    let json =
        serde_json::to_string(state).map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO career_memory_parts (part, state_json) VALUES (?1, ?2)",
        params![part, json],
    )
    .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    Ok(())
}

/// The stored part; a save from before it existed, or before it was first written, has none and
/// starts with the part's default.
pub fn load_part<T: DeserializeOwned + Default>(
    conn: &Connection,
    part: &str,
) -> Result<T, String> {
    let json: Option<String> = conn
        .query_row(
            "SELECT state_json FROM career_memory_parts WHERE part = ?1",
            params![part],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;
    match json {
        Some(json) => {
            serde_json::from_str(&json).map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())
        }
        None => Ok(T::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_database::GameDatabase;
    use domain::career_memory::{
        CareerMemory, ClubTally, DatePrecision, Milestone, MilestoneKind, SubjectKind,
    };

    /// Given a memory with a milestone and tallies at non-default values
    /// When it is saved and loaded
    /// Then every field comes back as written.
    #[test]
    fn the_memory_survives_a_save_and_load() {
        let db = GameDatabase::open_in_memory().expect("a database");
        let mut memory = CareerMemory {
            tracking_since: "2026-08-01".into(),
            pruned: 3,
            manager_club: "club-9".into(),
            ..CareerMemory::default()
        };
        memory.tracked_players.insert("p1".into());
        memory.tallies.insert(
            "p1|club-9".into(),
            ClubTally {
                appearances: 49,
                goals: 12,
            },
        );
        memory
            .open_injuries
            .insert("p1".into(), "player:p1:injury:2026-09-02".into());
        memory.record(Milestone {
            key: "player:p1:firstGoal:club-9".into(),
            subject: SubjectKind::Player,
            subject_id: "p1".into(),
            kind: MilestoneKind::FirstGoal,
            season: 2026,
            date: "2026-09-12".into(),
            precision: DatePrecision::Observed,
            club_id: "club-9".into(),
            competition_id: "league1".into(),
            fixture_id: "fx-9".into(),
            value: 1,
            detail: "x".into(),
            announced: true,
        });

        replace_part(db.conn(), MILESTONES, &memory).expect("saves");
        let loaded: CareerMemory = load_part(db.conn(), MILESTONES).expect("loads");

        assert_eq!(loaded, memory);
    }

    /// Given a save with no row for a part
    /// Then it loads as that part's default.
    #[test]
    fn a_save_without_the_part_loads_empty() {
        let db = GameDatabase::open_in_memory().expect("a database");
        let loaded: CareerMemory = load_part(db.conn(), MILESTONES).expect("loads");
        assert_eq!(loaded, CareerMemory::default());
    }
}
