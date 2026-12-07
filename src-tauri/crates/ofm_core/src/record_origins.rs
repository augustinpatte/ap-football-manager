//! Which records of the past happened, and which were made up when the career began.
//!
//! A career that starts from the real-world import is given a past by `history_generation`: league
//! tables, manager tenures and season awards for seasons nobody played. The simulation reads that
//! past as its initial condition (a manager's win rate sets how a club rotates, a finishing position
//! sets a job offer), so it cannot be deleted. What a screen may not do is present it as a result.
//!
//! This module gives every such record a [`RecordOrigin`], from facts it can prove, and nothing in
//! the simulation reads the origin. A record is:
//!
//! * `Recorded` when its season began with the career or later (it was played), or was authored;
//! * `Generated` when it was made up for a fictional world: the world's own past, shown as before;
//! * `Invented` when it was made up for a real club or person (`fm-c-` / `fm-p-` / `fm-s-` ids, the
//!   same reserved namespaces `imported_careers` relies on): never shown as a fact;
//! * `Unverified` when a save from before origins were kept leaves it genuinely unknowable.

use crate::game::Game;
use crate::imported_careers::is_imported_person;
use chrono::Datelike;
use domain::manager::Manager;
use domain::record_origin::RecordOrigin;
use domain::world_history::{HistoricalSeasonAwardsRecord, WorldRivalry};

/// Whether the record is being classified as the world is created, or as a save is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment {
    /// Every unclassified record was made by the history generator a moment ago.
    Creation,
    /// A save of unknown vintage: a record is classified only when a fact decides it.
    Load,
}

/// Whether an id belongs to a club the FM24 import brought in.
fn is_real_club(id: &str) -> bool {
    id.strip_prefix("fm-c-")
        .is_some_and(|key| !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()))
}

/// How many records were given an origin.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Classified(pub usize);

fn before_career(season: u32, first_season: u32) -> bool {
    season < first_season
}

/// What a record about `real` subjects made up before the career began is.
fn made_up_origin(real: bool) -> RecordOrigin {
    if real {
        RecordOrigin::Invented
    } else {
        RecordOrigin::Generated
    }
}

/// The season a `YYYY-…` date falls in, if it reads as one.
fn year_of(date: &str) -> Option<u32> {
    date.get(..4)?.parse().ok()
}

fn classify_entries(manager: &mut Manager, first_season: u32, count: &mut usize) {
    let manager_is_real = is_imported_person(&manager.id);
    for entry in manager
        .career_history
        .iter_mut()
        .filter(|entry| entry.origin == RecordOrigin::Unverified)
    {
        let Some(year) = year_of(&entry.start_date) else {
            continue;
        };
        entry.origin = if before_career(year, first_season) {
            made_up_origin(manager_is_real || is_real_club(&entry.team_id))
        } else {
            RecordOrigin::Recorded
        };
        *count += 1;
    }
}

fn classify_stats(manager: &mut Manager, is_user: bool, moment: Moment, count: &mut usize) {
    let stats = &mut manager.career_stats;
    if stats.origin != RecordOrigin::Unverified {
        return;
    }
    let real = is_imported_person(&manager.id);
    let empty = stats.matches_managed == 0 && stats.trophies == 0 && stats.best_finish.is_none();
    stats.origin = match (is_user || empty, real, moment) {
        // Nothing to doubt, or the user's own tenure, which only the user's matches wrote.
        (true, _, _) => RecordOrigin::Recorded,
        (false, true, Moment::Creation) => RecordOrigin::Invented,
        // A real manager's totals in a save of unknown vintage mix a made-up past with seasons
        // since: no fact separates them.
        (false, true, Moment::Load) => return,
        (false, false, _) => RecordOrigin::Generated,
    };
    *count += 1;
}

fn classify_award(record: &mut HistoricalSeasonAwardsRecord, first_season: u32, count: &mut usize) {
    if record.origin != RecordOrigin::Unverified {
        return;
    }
    let player_is_real = |winner: &Option<domain::world_history::HistoricalPlayerAwardWinner>| {
        winner
            .as_ref()
            .is_some_and(|w| is_imported_person(&w.player_id) || is_real_club(&w.team_id))
    };
    let real = [
        &record.golden_boot,
        &record.assist_king,
        &record.player_of_year,
        &record.clean_sheet_king,
        &record.most_appearances,
        &record.young_player,
    ]
    .into_iter()
    .any(player_is_real)
        || record
            .manager_of_season
            .as_ref()
            .is_some_and(|w| is_imported_person(&w.manager_id) || is_real_club(&w.team_id));
    record.origin = if before_career(record.season, first_season) {
        made_up_origin(real)
    } else {
        RecordOrigin::Recorded
    };
    *count += 1;
}

fn classify_rivalry(
    rivalry: &mut WorldRivalry,
    first_season: u32,
    moment: Moment,
    count: &mut usize,
) {
    if rivalry.origin != RecordOrigin::Unverified {
        return;
    }
    let real = is_real_club(&rivalry.team_a_id) || is_real_club(&rivalry.team_b_id);
    rivalry.origin = match rivalry.started_season {
        Some(season) if !before_career(season, first_season) => RecordOrigin::Recorded,
        Some(_) => made_up_origin(real),
        None if !real => RecordOrigin::Generated,
        None if moment == Moment::Creation => RecordOrigin::Invented,
        None => return,
    };
    *count += 1;
}

/// Gives every record of the past that has no origin the one its facts decide. Idempotent, and it
/// writes `origin` fields only: no figure, date or id of any record changes.
pub(crate) fn classify_unverified(
    game: &mut Game,
    first_season: u32,
    moment: Moment,
) -> Classified {
    let mut count = 0;
    for team in &mut game.teams {
        let real = is_real_club(&team.id);
        for record in team
            .history
            .iter_mut()
            .filter(|record| record.origin == RecordOrigin::Unverified)
        {
            record.origin = if before_career(record.season, first_season) {
                made_up_origin(real)
            } else {
                RecordOrigin::Recorded
            };
            count += 1;
        }
    }
    let user_id = game.manager_id.clone();
    for manager in game
        .managers
        .iter_mut()
        // The user's own record sits beside the roster's mirror of it; the mirror is re-synced.
        .filter(|manager| manager.id != user_id)
    {
        classify_entries(manager, first_season, &mut count);
        classify_stats(manager, false, moment, &mut count);
    }
    // The retired managers' archive is never rewritten on disk (it only inserts), so what is
    // classified here is not counted: a save would be asked to resave at every load.
    let mut archived = 0;
    for manager in &mut game.retired_managers {
        classify_entries(manager, first_season, &mut archived);
        classify_stats(manager, false, moment, &mut archived);
    }
    classify_entries(&mut game.manager, first_season, &mut count);
    classify_stats(&mut game.manager, true, moment, &mut count);
    game.sync_user_manager_record();
    for record in &mut game.world_history.season_awards {
        classify_award(record, first_season, &mut count);
    }
    for rivalry in &mut game.world_history.rivalries {
        classify_rivalry(rivalry, first_season, moment, &mut count);
    }
    Classified(count)
}

/// [`classify_unverified`] for a career being loaded: its first season is the year it started in.
pub fn classify_loaded_career(game: &mut Game) -> Classified {
    let first_season = u32::try_from(game.clock.start_date.year()).unwrap_or(0);
    classify_unverified(game, first_season, Moment::Load)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use domain::manager::ManagerCareerEntry;
    use domain::team::{Team, TeamSeasonRecord};
    use domain::world_history::{HistoricalManagerAwardWinner, HistoricalPlayerAwardWinner};

    fn season(season: u32, origin: RecordOrigin) -> TeamSeasonRecord {
        TeamSeasonRecord {
            origin,
            season,
            league_position: 3,
            tier: None,
            played: 38,
            won: 20,
            drawn: 8,
            lost: 10,
            goals_for: 60,
            goals_against: 40,
        }
    }

    fn team(id: &str, records: Vec<TeamSeasonRecord>) -> Team {
        let mut team = Team::new(
            id.to_string(),
            format!("{id} FC"),
            id.to_string(),
            "England".to_string(),
            "City".to_string(),
            "Ground".to_string(),
            20_000,
        );
        team.history = records;
        team
    }

    fn game(teams: Vec<Team>) -> Game {
        let clock =
            crate::clock::GameClock::new(Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap());
        let manager = Manager::new(
            "mgr-user".into(),
            "Alex".into(),
            "Manager".into(),
            "1980-01-01".into(),
            "England".into(),
        );
        Game::new(clock, manager, teams, vec![], vec![], vec![])
    }

    fn find<'a>(game: &'a Game, id: &str) -> &'a Manager {
        game.managers.iter().find(|m| m.id == id).expect("manager")
    }

    fn entry(start: &str, team_id: &str) -> ManagerCareerEntry {
        let mut entry = ManagerCareerEntry::open(team_id.into(), "Club".into(), start.into());
        entry.origin = RecordOrigin::Unverified;
        entry
    }

    /// Given a real club and a fictional one, each with a season before the career and one played
    ///       in it, none classified,
    /// When the origins are classified on load,
    /// Then the real club's pre-career season is Invented, the fictional club's Generated, and the
    ///      played seasons Recorded.
    #[test]
    fn a_made_up_season_is_invented_for_a_real_club_and_generated_for_a_fictional_one() {
        let past = |s| season(s, RecordOrigin::Unverified);
        let mut game = game(vec![
            team("fm-c-498", vec![past(2024), past(2026)]),
            team("team-1", vec![past(2024), past(2026)]),
        ]);
        classify_loaded_career(&mut game);
        let origins = |i: usize| -> Vec<RecordOrigin> {
            game.teams[i].history.iter().map(|r| r.origin).collect()
        };
        assert_eq!(origins(0), [RecordOrigin::Invented, RecordOrigin::Recorded]);
        assert_eq!(
            origins(1),
            [RecordOrigin::Generated, RecordOrigin::Recorded]
        );
    }

    /// Given records that already carry an origin,
    /// When the classification runs again,
    /// Then it changes nothing and counts nothing (idempotent, and never overrules a marker).
    #[test]
    fn classification_never_overrules_an_existing_origin() {
        let mut game = game(vec![team(
            "fm-c-1",
            vec![season(2020, RecordOrigin::Recorded)],
        )]);
        assert_eq!(classify_loaded_career(&mut game), Classified(0));
        assert_eq!(game.teams[0].history[0].origin, RecordOrigin::Recorded);
        let mut again = game;
        classify_loaded_career(&mut again);
        assert_eq!(classify_loaded_career(&mut again), Classified(0));
    }

    /// Given a real manager's tenure dated before the career and his win totals,
    /// When classified at creation and on load,
    /// Then the tenure is Invented, and the totals are Invented at creation but left Unverified on
    ///      load (nothing separates the made-up past from the matches played since).
    #[test]
    fn a_real_managers_totals_are_invented_at_creation_and_unverified_on_load() {
        let build = || {
            let mut g = game(vec![team("fm-c-1", vec![])]);
            let mut manager = Manager::new(
                "fm-s-77".into(),
                "Real".into(),
                "Coach".into(),
                "1960-01-01".into(),
                "ES".into(),
            );
            manager.career_stats.matches_managed = 380;
            manager.career_stats.wins = 200;
            manager.career_stats.origin = RecordOrigin::Unverified;
            manager.career_history.push(entry("2022-07-01", "fm-c-1"));
            g.managers.push(manager);
            g
        };
        let mut created = build();
        classify_unverified(&mut created, 2026, Moment::Creation);
        assert_eq!(
            find(&created, "fm-s-77").career_history[0].origin,
            RecordOrigin::Invented
        );
        assert_eq!(
            find(&created, "fm-s-77").career_stats.origin,
            RecordOrigin::Invented
        );

        let mut loaded = build();
        classify_loaded_career(&mut loaded);
        assert_eq!(
            find(&loaded, "fm-s-77").career_history[0].origin,
            RecordOrigin::Invented
        );
        assert_eq!(
            find(&loaded, "fm-s-77").career_stats.origin,
            RecordOrigin::Unverified
        );
    }

    /// Given a fictional manager with a generated past and a user manager with matches played,
    /// When classified,
    /// Then the fictional manager's past is Generated (valid, shown) and the user's totals Recorded.
    #[test]
    fn a_fictional_managers_past_is_generated_and_the_users_matches_are_recorded() {
        let mut g = game(vec![team("team-1", vec![])]);
        let mut fictional = Manager::new(
            "mgr-9".into(),
            "Fic".into(),
            "Tional".into(),
            "1970-01-01".into(),
            "England".into(),
        );
        fictional.career_stats.matches_managed = 100;
        fictional.career_stats.origin = RecordOrigin::Unverified;
        fictional.career_history.push(entry("2020-07-01", "team-1"));
        g.managers.push(fictional);
        g.manager.career_stats.matches_managed = 40;
        g.manager.career_stats.origin = RecordOrigin::Unverified;
        classify_loaded_career(&mut g);
        assert_eq!(
            find(&g, "mgr-9").career_history[0].origin,
            RecordOrigin::Generated
        );
        assert_eq!(
            find(&g, "mgr-9").career_stats.origin,
            RecordOrigin::Generated
        );
        assert_eq!(g.manager.career_stats.origin, RecordOrigin::Recorded);
    }

    /// Given pre-career awards, one won by a real player and one by a fictional one, and a rivalry
    ///       between real clubs with no start season,
    /// When classified,
    /// Then the real awards are Invented, the fictional ones Generated, and the unknowable real
    ///      rivalry stays Unverified on load but is Invented at creation.
    #[test]
    fn awards_and_rivalries_follow_their_subjects() {
        let winner = |player: &str, team: &str| {
            Some(HistoricalPlayerAwardWinner {
                player_id: player.into(),
                player_name: "N".into(),
                team_id: team.into(),
                team_name: "T".into(),
                value: 1.0,
            })
        };
        let award = |season: u32, player: &str, team: &str| HistoricalSeasonAwardsRecord {
            season,
            golden_boot: winner(player, team),
            assist_king: None,
            player_of_year: None,
            clean_sheet_king: None,
            most_appearances: None,
            young_player: None,
            manager_of_season: Some(HistoricalManagerAwardWinner {
                manager_id: "mgr-1".into(),
                manager_name: "M".into(),
                team_id: team.into(),
                team_name: "T".into(),
                value: 1.0,
                win_rate: 0.5,
            }),
            origin: RecordOrigin::Unverified,
        };
        let build = || {
            let mut g = game(vec![]);
            g.world_history.season_awards = vec![
                award(2024, "fm-p-5", "fm-c-1"),
                award(2023, "p-5", "team-1"),
                award(2026, "fm-p-5", "fm-c-1"),
            ];
            g.world_history.rivalries = vec![WorldRivalry {
                team_a_id: "fm-c-1".into(),
                team_b_id: "fm-c-2".into(),
                intensity: 70,
                started_season: None,
                origin: RecordOrigin::Unverified,
            }];
            g
        };
        let mut loaded = build();
        classify_loaded_career(&mut loaded);
        let origins: Vec<_> = loaded
            .world_history
            .season_awards
            .iter()
            .map(|a| (a.season, a.origin))
            .collect();
        assert!(origins.contains(&(2024, RecordOrigin::Invented)));
        assert!(origins.contains(&(2023, RecordOrigin::Generated)));
        assert!(origins.contains(&(2026, RecordOrigin::Recorded)));
        assert_eq!(
            loaded.world_history.rivalries[0].origin,
            RecordOrigin::Unverified
        );

        let mut created = build();
        classify_unverified(&mut created, 2026, Moment::Creation);
        assert_eq!(
            created.world_history.rivalries[0].origin,
            RecordOrigin::Invented
        );
    }

    /// Given a career with classified and unclassified records,
    /// When the origins are written,
    /// Then the game is the same game: serialising it with every `origin` removed gives identical
    ///      JSON before and after, so no figure the simulation reads has moved.
    #[test]
    fn classifying_changes_origin_fields_and_nothing_else() {
        fn strip(value: &mut serde_json::Value) {
            match value {
                serde_json::Value::Object(map) => {
                    map.remove("origin");
                    map.values_mut().for_each(strip);
                }
                serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
                _ => {}
            }
        }
        let mut g = game(vec![
            team("fm-c-1", vec![season(2020, RecordOrigin::Unverified)]),
            team("team-2", vec![season(2025, RecordOrigin::Unverified)]),
        ]);
        let mut real = Manager::new(
            "fm-s-1".into(),
            "R".into(),
            "C".into(),
            "1960-01-01".into(),
            "ES".into(),
        );
        real.career_stats.matches_managed = 50;
        real.career_stats.origin = RecordOrigin::Unverified;
        real.career_history.push(entry("2021-07-01", "fm-c-1"));
        g.managers.push(real);
        let mut before = serde_json::to_value(&g.teams).unwrap();
        let mut before_managers = serde_json::to_value(&g.managers).unwrap();
        strip(&mut before);
        strip(&mut before_managers);
        classify_loaded_career(&mut g);
        let mut after = serde_json::to_value(&g.teams).unwrap();
        let mut after_managers = serde_json::to_value(&g.managers).unwrap();
        strip(&mut after);
        strip(&mut after_managers);
        assert_eq!(before, after);
        assert_eq!(before_managers, after_managers);
    }
}
