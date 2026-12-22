use super::changed_rows::{retain_rows, upsert_changed_sql};
use domain::staff::{CoachingSpecialization, Staff, StaffAttributes, StaffPost, StaffRole};
use rusqlite::{Connection, params};
use std::sync::LazyLock;

const GAME_PERSISTENCE_LOAD_ERROR: &str = "be.error.gamePersistence.loadFailed";
const GAME_PERSISTENCE_WRITE_ERROR: &str = "be.error.gamePersistence.writeFailed";

static UPSERT: LazyLock<String> = LazyLock::new(|| {
    upsert_changed_sql(
        "staff",
        &[
            "id",
            "first_name",
            "last_name",
            "date_of_birth",
            "nationality",
            "football_nation",
            "birth_country",
            "role",
            "attributes",
            "team_id",
            "specialization",
            "wage",
            "contract_end",
            "known_as",
            "post",
            "detail_json",
        ],
    )
});

/// Insert or replace a staff row.
pub fn upsert_staff(conn: &Connection, s: &Staff) -> Result<(), String> {
    let attrs_json = serde_json::to_string(&s.attributes)
        .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    let role_str = format!("{:?}", s.role);
    let spec_str = s.specialization.as_ref().map(|sp| format!("{:?}", sp));
    let post_str = s.post.map(|post| format!("{post:?}"));
    let detail_json = s
        .detail
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;

    conn.prepare_cached(&UPSERT)
        .and_then(|mut statement| {
            statement.execute(params![
                s.id,
                s.first_name,
                s.last_name,
                s.date_of_birth,
                s.nationality,
                s.football_nation,
                s.birth_country,
                role_str,
                attrs_json,
                s.team_id,
                spec_str,
                s.wage,
                s.contract_end,
                s.known_as,
                post_str,
                detail_json,
            ])
        })
        .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    Ok(())
}

/// Insert or replace multiple staff members.
pub fn upsert_staff_list(conn: &Connection, staff: &[Staff]) -> Result<(), String> {
    for s in staff {
        upsert_staff(conn, s)?;
    }
    Ok(())
}

/// Make the stored staff exactly `staff`, dropping anyone no longer in the game.
///
/// Upserting alone cannot express a removal, so anyone dropped from `game.staff`
/// in memory reappeared on the next load. The visible cost is the free-agent
/// staff market: `generator::replace_available_staff_market` clears it and draws
/// a fresh batch every 30 days, but the clear never reached disk, so a loaded
/// save listed every candidate the market had ever offered.
///
/// Only the difference is written (see `changed_rows`).
pub fn replace_staff_list(conn: &Connection, staff: &[Staff]) -> Result<(), String> {
    let ids: Vec<&str> = staff.iter().map(|member| member.id.as_str()).collect();
    retain_rows(conn, "staff", &ids).map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    upsert_staff_list(conn, staff)
}

fn parse_role(s: &str) -> StaffRole {
    match s {
        "AssistantManager" => StaffRole::AssistantManager,
        "Scout" => StaffRole::Scout,
        "Physio" => StaffRole::Physio,
        _ => StaffRole::Coach,
    }
}

fn parse_post(s: &str) -> Option<StaffPost> {
    StaffPost::ALL
        .iter()
        .copied()
        .find(|post| format!("{post:?}") == s)
}

fn parse_specialization(s: &str) -> Option<CoachingSpecialization> {
    match s {
        "Fitness" => Some(CoachingSpecialization::Fitness),
        "Technique" => Some(CoachingSpecialization::Technique),
        "Tactics" => Some(CoachingSpecialization::Tactics),
        "Defending" => Some(CoachingSpecialization::Defending),
        "Attacking" => Some(CoachingSpecialization::Attacking),
        "GoalKeeping" => Some(CoachingSpecialization::GoalKeeping),
        "Youth" => Some(CoachingSpecialization::Youth),
        _ => None,
    }
}

/// Load all staff.
pub fn load_all_staff(conn: &Connection) -> Result<Vec<Staff>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, first_name, last_name, date_of_birth, nationality, football_nation, birth_country, role,
                    attributes, team_id, specialization, wage, contract_end, known_as, post, detail_json
             FROM staff",
        )
        .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;

    let rows = stmt
        .query_map([], row_to_staff)
        .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;

    let mut staff = Vec::new();
    for row in rows {
        staff.push(row.map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?);
    }
    Ok(staff)
}

fn row_to_staff(row: &rusqlite::Row) -> rusqlite::Result<Staff> {
    let role_str: String = row.get(7)?;
    let attrs_json: String = row.get(8)?;
    let spec_str: Option<String> = row.get(10)?;

    let mut staff = Staff {
        id: row.get(0)?,
        first_name: row.get(1)?,
        last_name: row.get(2)?,
        date_of_birth: row.get(3)?,
        nationality: row.get(4)?,
        football_nation: row.get(5)?,
        birth_country: row.get(6)?,
        role: parse_role(&role_str),
        attributes: serde_json::from_str(&attrs_json).unwrap_or(StaffAttributes {
            coaching: 50,
            judging_ability: 50,
            judging_potential: 50,
            physiotherapy: 50,
        }),
        team_id: row.get(9)?,
        specialization: spec_str.and_then(|s| parse_specialization(&s)),
        wage: row.get(11)?,
        contract_end: row.get(12)?,
        known_as: row.get(13)?,
        display_name: String::new(),
        post: row
            .get::<_, Option<String>>(14)?
            .and_then(|p| parse_post(&p)),
        detail: row
            .get::<_, Option<String>>(15)?
            .and_then(|json| serde_json::from_str(&json).ok()),
    };
    staff.refresh_display_name();
    Ok(staff)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_database::GameDatabase;
    use rusqlite::Connection;

    /// Pins the stored name of every staff role.
    /// The case list also generates an exhaustive match for new variants.
    #[test]
    fn staff_roles_are_stored_by_name() {
        use StaffRole as R;
        crate::stored_text::assert_stored_as(
            &crate::stored_text::stored_text_cases!(
                R::AssistantManager; [
                    ("AssistantManager", R::AssistantManager),
                    ("Coach", R::Coach),
                    ("Scout", R::Scout),
                    ("Physio", R::Physio),
                ]
            ),
            |value| format!("{value:?}"),
            parse_role,
        );
    }

    /// Pins the stored name of every coaching specialization.
    /// The case list also generates an exhaustive match for new variants.
    #[test]
    fn coaching_specializations_are_stored_by_name() {
        use CoachingSpecialization as S;
        crate::stored_text::assert_stored_as(
            &crate::stored_text::stored_text_cases!(
                S::Fitness; [
                    ("Fitness", S::Fitness),
                    ("Technique", S::Technique),
                    ("Tactics", S::Tactics),
                    ("Defending", S::Defending),
                    ("Attacking", S::Attacking),
                    ("GoalKeeping", S::GoalKeeping),
                    ("Youth", S::Youth),
                ]
            ),
            |value| format!("{value:?}"),
            |stored: &str| {
                parse_specialization(stored)
                    .unwrap_or_else(|| panic!("{stored:?} does not load back"))
            },
        );
    }

    fn test_db() -> GameDatabase {
        GameDatabase::open_in_memory().unwrap()
    }

    fn sample_staff(id: &str, role: StaffRole) -> Staff {
        let mut s = Staff::new(
            id.to_string(),
            "Alice".to_string(),
            "Coach".to_string(),
            "1980-05-10".to_string(),
            role,
            StaffAttributes {
                coaching: 75,
                judging_ability: 60,
                judging_potential: 55,
                physiotherapy: 40,
            },
        );
        s.nationality = "GB".to_string();
        s.team_id = Some("team-001".to_string());
        s.wage = 3000;
        s
    }

    #[test]
    fn test_upsert_and_load_staff() {
        let db = test_db();
        let mut staff = sample_staff("staff-001", StaffRole::Coach);
        staff.nationality = "Scottish".to_string();
        staff.football_nation = "SCO".to_string();
        staff.birth_country = Some("SCO".to_string());

        upsert_staff(db.conn(), &staff).unwrap();
        let all = load_all_staff(db.conn()).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "staff-001");
        assert_eq!(all[0].role, StaffRole::Coach);
        assert_eq!(all[0].attributes.coaching, 75);
        assert_eq!(all[0].wage, 3000);
        assert_eq!(all[0].football_nation, "SCO");
        assert_eq!(all[0].birth_country, Some("SCO".to_string()));
    }

    /// Given a member in a seat finer than their role, with FM24 detail attributes
    /// When the staff are saved and loaded back
    /// Then the seat and every detail attribute are the same, and a member without either stays so.
    #[test]
    fn a_staff_seat_and_detail_attributes_survive_a_round_trip() {
        let db = test_db();
        let mut head = sample_staff("head", StaffRole::Coach);
        head.post = Some(domain::staff::StaffPost::HeadOfYouth);
        head.detail = Some(domain::staff::StaffDetail {
            attacking: 71,
            determination: 88,
            sports_science: 64,
            ..Default::default()
        });
        let plain = sample_staff("plain", StaffRole::Physio);

        upsert_staff_list(db.conn(), &[head.clone(), plain]).unwrap();

        let loaded = load_all_staff(db.conn()).unwrap();
        let find = |id: &str| loaded.iter().find(|s| s.id == id).unwrap();
        assert_eq!(find("head").post, head.post);
        assert_eq!(find("head").detail, head.detail);
        assert_eq!(find("plain").post, None);
        assert_eq!(find("plain").detail, None);
    }

    /// Given staff known by a short name, and staff who are not
    /// When both are stored and read back
    /// Then each keeps its known-as name and its display name (#557).
    #[test]
    fn what_a_staff_member_is_called_survives_a_round_trip() {
        let db = test_db();
        let mut pep = sample_staff("pep", StaffRole::Coach);
        pep.first_name = "Josep".to_string();
        pep.last_name = "Guardiola i Sala".to_string();
        pep.set_known_as(Some("Pep Guardiola".to_string()));
        let alice = sample_staff("alice", StaffRole::Physio);

        upsert_staff_list(db.conn(), &[pep, alice]).unwrap();

        let loaded = load_all_staff(db.conn()).unwrap();
        let find = |id: &str| loaded.iter().find(|s| s.id == id).unwrap();
        assert_eq!(find("pep").known_as.as_deref(), Some("Pep Guardiola"));
        assert_eq!(find("pep").display_name, "Pep Guardiola");
        assert_eq!(find("alice").known_as, None);
        assert_eq!(find("alice").display_name, "Alice Coach");
    }

    #[test]
    fn test_upsert_staff_list() {
        let db = test_db();
        let list = vec![
            sample_staff("s-001", StaffRole::Coach),
            sample_staff("s-002", StaffRole::Scout),
            sample_staff("s-003", StaffRole::Physio),
            sample_staff("s-004", StaffRole::AssistantManager),
        ];

        upsert_staff_list(db.conn(), &list).unwrap();
        let all = load_all_staff(db.conn()).unwrap();
        assert_eq!(all.len(), 4);
    }

    /// The whole point of the function: an upsert has no way to say "gone".
    #[test]
    fn replace_staff_list_drops_anyone_the_new_list_omits() {
        let db = test_db();
        upsert_staff_list(
            db.conn(),
            &[
                sample_staff("s-001", StaffRole::Coach),
                sample_staff("s-002", StaffRole::Scout),
            ],
        )
        .unwrap();

        replace_staff_list(db.conn(), &[sample_staff("s-002", StaffRole::Scout)]).unwrap();

        let all = load_all_staff(db.conn()).unwrap();
        assert_eq!(
            all.len(),
            1,
            "the omitted staff member survived the replace"
        );
        assert_eq!(all[0].id, "s-002");
    }

    /// What the free-agent market's 30-day clear does before drawing a batch.
    #[test]
    fn replace_staff_list_empties_the_table_when_given_nothing() {
        let db = test_db();
        upsert_staff_list(db.conn(), &[sample_staff("s-001", StaffRole::Coach)]).unwrap();

        replace_staff_list(db.conn(), &[]).unwrap();

        assert!(load_all_staff(db.conn()).unwrap().is_empty());
    }

    #[test]
    fn test_replace_staff_list_returns_backend_key_when_schema_is_missing() {
        let conn = Connection::open_in_memory().unwrap();

        let result = replace_staff_list(&conn, &[sample_staff("s-001", StaffRole::Coach)]);

        assert_eq!(result.unwrap_err(), GAME_PERSISTENCE_WRITE_ERROR);
    }

    #[test]
    fn test_upsert_staff_returns_backend_key_when_schema_is_missing() {
        let conn = Connection::open_in_memory().unwrap();
        let staff = sample_staff("staff-001", StaffRole::Coach);

        let result = upsert_staff(&conn, &staff);

        assert_eq!(result.unwrap_err(), GAME_PERSISTENCE_WRITE_ERROR);
    }

    #[test]
    fn test_load_staff_returns_backend_key_when_schema_is_missing() {
        let conn = Connection::open_in_memory().unwrap();

        let result = load_all_staff(&conn);

        assert_eq!(result.unwrap_err(), GAME_PERSISTENCE_LOAD_ERROR);
    }

    #[test]
    fn test_staff_specialization_roundtrip() {
        let db = test_db();
        let mut staff = sample_staff("s-001", StaffRole::Coach);
        staff.specialization = Some(CoachingSpecialization::Attacking);

        upsert_staff(db.conn(), &staff).unwrap();
        let all = load_all_staff(db.conn()).unwrap();
        assert_eq!(
            all[0].specialization,
            Some(CoachingSpecialization::Attacking)
        );
    }

    #[test]
    fn test_staff_no_specialization() {
        let db = test_db();
        let staff = sample_staff("s-001", StaffRole::Physio);

        upsert_staff(db.conn(), &staff).unwrap();
        let all = load_all_staff(db.conn()).unwrap();
        assert!(all[0].specialization.is_none());
    }
}
