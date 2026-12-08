//! Real players' recorded careers, from the optional history file beside `world.db`.
//!
//! The file is produced on the player's machine from data they hold (for an FM save,
//! `scripts/fm-history/extract_career_history.py`; any lawful source can write the same format,
//! see `docs/systems/player-history-import.md`). Players are matched by their `world.db` person id,
//! never by name, and only a file built for exactly this `world.db` is read. Nothing here changes
//! what a player is in the game: the result is [`domain::player::Player::background`] alone.

use crate::source::Source;
use crate::{Result, ids};
use domain::career_background::{BackgroundSpell, CareerBackground, StatScope};
use domain::player::EarlierCareer;
use ofm_core::generator::{WorldData, WorldHistoryInfo};
use rusqlite::{Connection, OpenFlags};
use std::collections::BTreeMap;
use std::path::Path;

/// The file looked for beside `world.db`.
pub const HISTORY_FILE_NAME: &str = "player_history.db";
pub const HISTORY_FORMAT_VERSION: u32 = 1;
/// Marks an error as the history file's, so the install screen can say which file to fix.
pub const HISTORY_ERROR_PREFIX: &str = "history file: ";
/// No one plays senior football younger than this: a history that says so belongs to someone else.
const MIN_SENIOR_APPEARANCE_AGE: u32 = 12;

/// What the world being built knows that the history file is checked against.
pub(crate) struct HistoryContext {
    pub world_db_sha256: String,
    /// The save's club reference (`club.save_ref`) to the world.db club id.
    pub club_ids_by_save_ref: BTreeMap<i64, i64>,
    /// The first calendar year of the last season that can have been completed when a career
    /// opens. Anything later has not happened yet in this world.
    pub cutoff_season: u32,
}

/// What the import took and what it refused.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryReport {
    pub players_in_file: usize,
    pub players_applied: usize,
    pub spells_applied: usize,
    /// In the file but not in this world (outside the perimeter): expected, nothing is lost.
    pub players_not_in_world: usize,
    /// Refused: the file's birth date is not the world's.
    pub birth_date_mismatches: usize,
    /// Refused: the record has a senior appearance at an impossible age.
    pub implausible: usize,
    pub spells_after_cutoff: usize,
}

struct FilePlayer {
    birth_date: String,
    spells: Vec<FileSpell>,
}

struct FileSpell {
    season: u32,
    club_save_ref: Option<i64>,
    spell: BackgroundSpell,
}

/// Gives every player of `world` the career the file records for him. Fails, changing nothing, on
/// a file of another format or built for another `world.db`.
pub(crate) fn apply_history(
    world: &mut WorldData,
    path: &Path,
    context: &HistoryContext,
) -> Result<(WorldHistoryInfo, HistoryReport)> {
    let file = read_file(path, context).map_err(|e| format!("{HISTORY_ERROR_PREFIX}{e}"))?;
    let team_names: BTreeMap<String, String> = world
        .teams
        .iter()
        .map(|team| (team.id.clone(), team.name.clone()))
        .collect();
    let world_players: BTreeMap<String, usize> = world
        .players
        .iter()
        .enumerate()
        .map(|(index, player)| (player.id.clone(), index))
        .collect();
    let mut report = HistoryReport {
        players_in_file: file.players.len(),
        ..HistoryReport::default()
    };
    for (person_id, recorded) in file.players {
        let Some(&index) = world_players.get(&ids::player(person_id)) else {
            report.players_not_in_world += 1;
            continue;
        };
        let player = &mut world.players[index];
        if player.date_of_birth != recorded.birth_date {
            report.birth_date_mismatches += 1;
            continue;
        }
        if has_an_impossible_appearance(&recorded) {
            report.implausible += 1;
            continue;
        }
        let total = recorded.spells.len();
        let mut spells: Vec<BackgroundSpell> = recorded
            .spells
            .into_iter()
            .filter(|row| row.season <= context.cutoff_season)
            .map(|row| in_this_world(row, context, &team_names))
            .collect();
        report.spells_after_cutoff += total - spells.len();
        if spells.is_empty() {
            continue;
        }
        // Stable: spells of one season keep the order the source holds them in.
        spells.sort_by_key(|spell| spell.season);
        report.players_applied += 1;
        report.spells_applied += spells.len();
        player.background = Some(CareerBackground {
            scope: file.scope,
            spells,
        });
    }
    let info = WorldHistoryInfo {
        format_version: HISTORY_FORMAT_VERSION,
        sha256: Source::sha256(path)?,
        producer: file.producer,
        players: report.players_applied,
    };
    Ok((info, report))
}

/// The players holding a recorded career they may not: not marked as a real player with no
/// earlier career, or with a season in the simulated career.
fn misplaced_careers(world: &WorldData) -> Vec<String> {
    world
        .players
        .iter()
        .filter(|p| p.background.is_some())
        .filter(|p| {
            p.provenance.earlier_career != EarlierCareer::Unavailable || !p.career.is_empty()
        })
        .map(|p| p.id.clone())
        .collect()
}

/// Recorded careers belong to imported real players alone, and nothing of them reaches the
/// simulated career. The detail says how much of the world they cover.
pub(crate) fn coverage_check(run: &crate::pipeline::Run) -> crate::checks::Check {
    let failures = misplaced_careers(&run.world);
    let ok = failures.is_empty();
    let detail = match &run.history {
        _ if !ok => format!("{} failure(s), e.g. {}", failures.len(), failures[0]),
        Some(report) => format!("{report:?}"),
        None => "no history file beside world.db".to_string(),
    };
    crate::checks::Check {
        name: "history.recorded_careers",
        blocking: true,
        ok,
        detail,
    }
}

fn has_an_impossible_appearance(player: &FilePlayer) -> bool {
    let Some(born) = player
        .birth_date
        .get(..4)
        .and_then(|year| year.parse::<u32>().ok())
    else {
        return true;
    };
    player.spells.iter().any(|row| {
        !row.spell.youth
            && row.spell.appearances.is_some_and(|count| count > 0)
            && row.season < born + MIN_SENIOR_APPEARANCE_AGE
    })
}

fn in_this_world(
    row: FileSpell,
    context: &HistoryContext,
    team_names: &BTreeMap<String, String>,
) -> BackgroundSpell {
    let mut spell = row.spell;
    spell.season = row.season;
    let team = row
        .club_save_ref
        .and_then(|save_ref| context.club_ids_by_save_ref.get(&save_ref))
        .map(|&club| ids::club(club))
        .and_then(|id| team_names.get(&id).map(|name| (id, name.clone())));
    if let Some((id, name)) = team {
        spell.team_id = Some(id);
        spell.club_name = name;
    }
    // An FM save keeps no figures for a youth side: its zeros are placeholders, not facts.
    if spell.youth && spell.appearances == Some(0) && spell.goals.is_none_or(|goals| goals == 0) {
        spell.appearances = None;
        spell.goals = None;
    }
    spell
}

struct HistoryFile {
    producer: String,
    scope: StatScope,
    players: BTreeMap<i64, FilePlayer>,
}

fn read_file(path: &Path, context: &HistoryContext) -> Result<HistoryFile> {
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    let meta: BTreeMap<String, String> = rows(&db, "SELECT key, value FROM meta", |row| {
        Ok((row.get(0)?, row.get(1)?))
    })?
    .into_iter()
    .collect();
    let value = |key: &str| meta.get(key).map(String::as_str).unwrap_or_default();
    if value("format_version") != HISTORY_FORMAT_VERSION.to_string() {
        return Err(format!("unsupported format {:?}", value("format_version")));
    }
    if value("world_db_sha256") != context.world_db_sha256 {
        return Err("built for another world.db; extract it again".to_string());
    }
    let scope = match value("scope") {
        "league" => StatScope::League,
        "all_competitions" => StatScope::AllCompetitions,
        other => return Err(format!("unknown statistics scope {other:?}")),
    };
    let mut players: BTreeMap<i64, FilePlayer> =
        rows(&db, "SELECT person_id, birth_date FROM player", |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .into_iter()
        .map(|(id, birth_date)| {
            (
                id,
                FilePlayer {
                    birth_date,
                    spells: Vec::new(),
                },
            )
        })
        .collect();
    let spells = rows(
        &db,
        "SELECT person_id, season, club_save_ref, club_name, loan, youth, appearances, goals,
                assists
         FROM spell ORDER BY person_id, ordinal",
        |row| {
            Ok((
                row.get::<_, i64>(0)?,
                FileSpell {
                    season: row.get(1)?,
                    club_save_ref: row.get(2)?,
                    spell: BackgroundSpell {
                        club_name: row.get(3)?,
                        loan: row.get(4)?,
                        youth: row.get(5)?,
                        appearances: row.get(6)?,
                        goals: row.get(7)?,
                        assists: row.get(8)?,
                        ..BackgroundSpell::default()
                    },
                },
            ))
        },
    )?;
    for (person_id, spell) in spells {
        players
            .get_mut(&person_id)
            .ok_or_else(|| format!("a spell names person {person_id}, who is not listed"))?
            .spells
            .push(spell);
    }
    Ok(HistoryFile {
        producer: value("producer").to_string(),
        scope,
        players,
    })
}

fn rows<T>(
    db: &Connection,
    sql: &str,
    read: impl FnMut(&rusqlite::Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let mut statement = db.prepare(sql).map_err(|e| e.to_string())?;
    statement
        .query_map([], read)
        .map_err(|e| e.to_string())?
        .collect::<rusqlite::Result<_>>()
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::player::{Player, PlayerAttributes, Position};
    use domain::team::Team;

    fn attributes() -> PlayerAttributes {
        serde_json::from_str(
            r#"{"pace":50,"stamina":50,"strength":50,"agility":50,"passing":50,"shooting":50,
            "tackling":50,"dribbling":50,"defending":50,"positioning":50,"vision":50,
            "decisions":50,"composure":50,"aggression":50,"teamwork":50,"leadership":50,
            "handling":50,"reflexes":50,"aerial":50}"#,
        )
        .expect("attributes")
    }

    fn player(id: &str, born: &str) -> Player {
        Player::new(
            id.into(),
            id.into(),
            id.into(),
            born.into(),
            "FR".into(),
            Position::Forward,
            attributes(),
        )
    }

    /// A world of one club (world.db id 498, save reference 868) and two real players.
    fn world() -> WorldData {
        let mut team = Team::new(
            "fm-c-498".into(),
            "Paris SG".into(),
            "PSG".into(),
            "FR".into(),
            "Paris".into(),
            "Parc".into(),
            48_000,
        );
        team.name = "Paris SG".into();
        WorldData {
            teams: vec![team],
            players: vec![
                player("fm-p-1", "1998-12-20"),
                player("fm-p-2", "2000-01-01"),
            ],
            ..WorldData::default()
        }
    }

    struct Row(
        i64,
        u32,
        Option<i64>,
        &'static str,
        bool,
        bool,
        Option<u32>,
        Option<u32>,
    );

    fn history_file(
        dir: &Path,
        world_db_sha256: &str,
        players: &[(i64, &str)],
        spells: &[Row],
    ) -> std::path::PathBuf {
        let path = dir.join(HISTORY_FILE_NAME);
        let db = Connection::open(&path).expect("create");
        db.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE player (person_id INTEGER PRIMARY KEY, birth_date TEXT NOT NULL);
             CREATE TABLE spell (person_id INTEGER, ordinal INTEGER, season INTEGER,
               club_save_ref INTEGER, club_name TEXT NOT NULL, loan INTEGER, youth INTEGER,
               appearances INTEGER, goals INTEGER, assists INTEGER);",
        )
        .expect("schema");
        for (key, value) in [
            ("format_version", "1"),
            ("producer", "test"),
            ("scope", "league"),
            ("world_db_sha256", world_db_sha256),
        ] {
            db.execute("INSERT INTO meta VALUES (?1, ?2)", [key, value])
                .expect("meta");
        }
        for (id, born) in players {
            db.execute(
                "INSERT INTO player VALUES (?1, ?2)",
                rusqlite::params![id, born],
            )
            .expect("player");
        }
        for (ordinal, row) in spells.iter().enumerate() {
            db.execute(
                "INSERT INTO spell VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,NULL)",
                rusqlite::params![
                    row.0,
                    ordinal as i64,
                    row.1,
                    row.2,
                    row.3,
                    row.4,
                    row.5,
                    row.6,
                    row.7
                ],
            )
            .expect("spell");
        }
        path
    }

    fn context() -> HistoryContext {
        HistoryContext {
            world_db_sha256: "w".into(),
            club_ids_by_save_ref: BTreeMap::from([(868, 498), (999, 77)]),
            cutoff_season: 2025,
        }
    }

    /// Given a player's spells at a club of the world, a club outside it and an unnamed one,
    /// stored out of season order,
    /// When the file is applied,
    /// Then they are in season order, the world's club carries its team id and name, the others
    /// keep what the file says, and an unrecorded count stays unknown.
    #[test]
    fn a_career_is_mapped_to_the_worlds_clubs_without_inventing_counts() {
        let dir = tempfile::tempdir().expect("dir");
        let mut world = world();
        let path = history_file(
            dir.path(),
            "w",
            &[(1, "1998-12-20")],
            &[
                Row(
                    1,
                    2017,
                    Some(868),
                    "Paris Saint-Germain",
                    true,
                    false,
                    Some(27),
                    Some(13),
                ),
                Row(
                    1,
                    2015,
                    Some(999),
                    "AS Monaco",
                    false,
                    false,
                    Some(11),
                    None,
                ),
                Row(1, 2018, None, "", false, false, None, None),
                Row(
                    1,
                    2017,
                    Some(999),
                    "AS Monaco",
                    false,
                    false,
                    Some(1),
                    Some(0),
                ),
            ],
        );

        let (info, report) = apply_history(&mut world, &path, &context()).expect("applies");

        let background = world.players[0].background.as_ref().expect("a background");
        assert_eq!(background.scope, StatScope::League);
        let read: Vec<_> = background
            .spells
            .iter()
            .map(|s| {
                (
                    s.season,
                    s.club_name.as_str(),
                    s.team_id.as_deref(),
                    s.loan,
                    s.appearances,
                    s.goals,
                    s.assists,
                )
            })
            .collect();
        assert_eq!(
            read,
            vec![
                (2015, "AS Monaco", None, false, Some(11), None, None),
                (
                    2017,
                    "Paris SG",
                    Some("fm-c-498"),
                    true,
                    Some(27),
                    Some(13),
                    None
                ),
                (2017, "AS Monaco", None, false, Some(1), Some(0), None),
                (2018, "", None, false, None, None, None),
            ]
        );
        assert_eq!(world.players[1].background, None);
        assert_eq!((info.players, report.spells_applied), (1, 4));
    }

    /// Given a record whose birth date is not the world's, and a person who is not in the world,
    /// When applied,
    /// Then neither gives anyone a career and each is counted.
    #[test]
    fn a_record_that_is_not_provably_the_players_is_refused() {
        let dir = tempfile::tempdir().expect("dir");
        let mut world = world();
        let path = history_file(
            dir.path(),
            "w",
            &[(1, "1998-12-21"), (50, "1990-01-01")],
            &[
                Row(1, 2017, Some(868), "Paris", false, false, Some(1), Some(0)),
                Row(50, 2017, Some(868), "Paris", false, false, Some(1), Some(0)),
            ],
        );

        let (_, report) = apply_history(&mut world, &path, &context()).expect("applies");

        assert!(world.players.iter().all(|p| p.background.is_none()));
        assert_eq!(
            (report.birth_date_mismatches, report.players_not_in_world),
            (1, 1)
        );
    }

    /// Given a senior appearance at eleven, and youth spells from childhood for another player,
    /// When applied,
    /// Then the first record is refused whole and the second accepted, its zero youth counts
    /// read as unrecorded.
    #[test]
    fn an_impossible_age_refuses_the_record_but_a_childhood_youth_spell_does_not() {
        let dir = tempfile::tempdir().expect("dir");
        let mut world = world();
        let path = history_file(
            dir.path(),
            "w",
            &[(1, "1998-12-20"), (2, "2000-01-01")],
            &[
                Row(1, 2009, Some(868), "Paris", false, false, Some(3), Some(0)),
                Row(1, 2019, Some(868), "Paris", false, false, Some(30), Some(9)),
                Row(2, 2008, Some(868), "Paris", false, true, Some(0), Some(0)),
                Row(2, 2018, Some(868), "Paris", false, false, Some(0), Some(0)),
            ],
        );

        let (_, report) = apply_history(&mut world, &path, &context()).expect("applies");

        assert_eq!(world.players[0].background, None);
        assert_eq!(report.implausible, 1);
        let spells = &world.players[1].background.as_ref().expect("kept").spells;
        assert_eq!(
            (spells[0].youth, spells[0].appearances, spells[0].goals),
            (true, None, None)
        );
        assert_eq!(
            (spells[1].appearances, spells[1].goals),
            (Some(0), Some(0)),
            "a senior zero is a fact"
        );
    }

    /// Given a season after the last one that can be over when the career opens,
    /// When applied,
    /// Then it is left out and counted.
    #[test]
    fn nothing_after_the_worlds_cutoff_is_imported() {
        let dir = tempfile::tempdir().expect("dir");
        let mut world = world();
        let path = history_file(
            dir.path(),
            "w",
            &[(1, "1998-12-20")],
            &[
                Row(1, 2025, Some(868), "Paris", false, false, Some(5), Some(1)),
                Row(1, 2026, Some(868), "Paris", false, false, Some(2), Some(1)),
            ],
        );

        let (_, report) = apply_history(&mut world, &path, &context()).expect("applies");

        let spells = &world.players[0].background.as_ref().expect("kept").spells;
        assert_eq!(
            spells.iter().map(|s| s.season).collect::<Vec<_>>(),
            vec![2025]
        );
        assert_eq!(report.spells_after_cutoff, 1);
    }

    /// Given a world in which a recorded career sits on a player not marked as real, on one with a
    /// simulated season and on one correctly placed,
    /// When the misplaced ones are listed,
    /// Then the first two are named and the third is not.
    #[test]
    fn a_career_on_the_wrong_player_is_named() {
        let mut world = world();
        let past = || Some(CareerBackground::default());
        let mut played = player("fm-p-3", "2000-01-01");
        played.provenance.earlier_career = EarlierCareer::Unavailable;
        played.background = past();
        played.career.push(domain::player::CareerEntry {
            season: 2025,
            team_id: "t".into(),
            team_name: "t".into(),
            appearances: 1,
            goals: 0,
            assists: 0,
            synthetic: false,
        });
        world.players[0].background = past();
        world.players[1].provenance.earlier_career = EarlierCareer::Unavailable;
        world.players[1].background = past();
        world.players.push(played);

        assert_eq!(misplaced_careers(&world), vec!["fm-p-1", "fm-p-3"]);
    }

    /// Given a history file built for another world.db,
    /// When applied,
    /// Then it is refused with a history error and no player changes.
    #[test]
    fn a_file_built_for_another_world_db_is_refused() {
        let dir = tempfile::tempdir().expect("dir");
        let mut world = world();
        let path = history_file(
            dir.path(),
            "another",
            &[(1, "1998-12-20")],
            &[Row(
                1,
                2017,
                Some(868),
                "Paris",
                false,
                false,
                Some(1),
                Some(0),
            )],
        );

        let refused = apply_history(&mut world, &path, &context());

        let error = refused.expect_err("refused");
        assert!(error.starts_with(HISTORY_ERROR_PREFIX), "{error}");
        assert!(error.contains("another world.db"), "{error}");
        assert_eq!(world.players[0].background, None);
    }

    /// Given a file that is not a history database,
    /// When applied,
    /// Then it is refused with a history error.
    #[test]
    fn a_damaged_file_is_refused() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join(HISTORY_FILE_NAME);
        std::fs::write(&path, "not a database").expect("write");

        let error = apply_history(&mut world(), &path, &context()).expect_err("refused");

        assert!(error.starts_with(HISTORY_ERROR_PREFIX), "{error}");
    }
}
