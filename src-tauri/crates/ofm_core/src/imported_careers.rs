//! The records of real players imported from a source, in a career already under way.
//!
//! A career begun from an imported world before it marked its players as real gave each of them an
//! invented past: a season at his current club for every past year, with invented figures, and
//! past awards won with them. [`remove_invented_histories`] takes exactly that away. Seasons this
//! game played, seasons a world file recorded, generated players' histories and managers' past
//! awards (which a career from the current import still generates) are never touched.
//! [`adopt_recorded_careers`] then gives such a career what a newer import of the same source
//! actually records.

use crate::game::Game;
use chrono::Datelike;
use domain::career_background::RecordedCareer;
use domain::player::{CareerEntry, EarlierCareer};
use std::collections::{HashMap, HashSet};

/// Whether an id belongs to a person the FM24 import brought in (its reserved `fm-p-` and `fm-s-`
/// namespaces followed by the source's own number): a real person, not a generated one.
pub fn is_imported_person(id: &str) -> bool {
    ["fm-p-", "fm-s-"].iter().any(|prefix| {
        id.strip_prefix(prefix)
            .is_some_and(|key| !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// What the removal took out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct InventedHistoryRemoval {
    /// Imported players of the roster who lost entries or were marked as having no earlier career.
    pub roster_players: usize,
    pub roster_entries: usize,
    /// Entries removed from retired players. The archive on disk is never rewritten, so these are
    /// removed again at every load.
    pub archived_entries: usize,
    /// Pre-career award winners removed.
    pub awards: usize,
}

impl InventedHistoryRemoval {
    /// Whether the save on disk now differs from the career in memory.
    pub fn changes_save(&self) -> bool {
        self.roster_players > 0 || self.awards > 0
    }
}

/// Removes the invented pre-career history of imported real players. Idempotent.
pub fn remove_invented_histories(game: &mut Game) -> InventedHistoryRemoval {
    let first_season = career_first_season(game);
    let mut removal = InventedHistoryRemoval::default();
    for player in game
        .players
        .iter_mut()
        .filter(|player| is_imported_person(&player.id))
    {
        // A real player still read as `Generated` was saved before the import marked anyone, some
        // of those before seasons were marked invented at all. The import never gave a real player
        // a past season, so every one before the career began was generated.
        let unmarked_import = player.provenance.earlier_career == EarlierCareer::Generated;
        let removed = remove_invented_seasons(&mut player.career, first_season, unmarked_import);
        let reclassified = unmarked_import;
        player.provenance.earlier_career = EarlierCareer::Unavailable;
        removal.roster_entries += removed;
        removal.roster_players += usize::from(removed > 0 || reclassified);
    }
    for retiree in game
        .retired_players
        .iter_mut()
        .filter(|retiree| is_imported_person(&retiree.id))
    {
        // The archive keeps no provenance, so only a marked season is provably invented.
        removal.archived_entries +=
            remove_invented_seasons(&mut retiree.career, first_season, false);
    }
    removal.awards = remove_invented_awards(game, first_season);
    removal
}

/// The first season this career played: every season before it was made up or recorded elsewhere.
fn career_first_season(game: &Game) -> u32 {
    u32::try_from(game.clock.start_date.year()).unwrap_or(0)
}

fn remove_invented_seasons(
    career: &mut Vec<CareerEntry>,
    first_season: u32,
    unmarked_too: bool,
) -> usize {
    let before = career.len();
    career.retain(|entry| !(entry.season < first_season && (entry.synthetic || unmarked_too)));
    before - career.len()
}

/// Past awards were computed from the invented figures, so a real person's win of one is as
/// invented as the figures. A season left with no winner is dropped.
fn remove_invented_awards(game: &mut Game, first_season: u32) -> usize {
    let mut removed = 0;
    for record in game
        .world_history
        .season_awards
        .iter_mut()
        .filter(|record| record.season < first_season)
    {
        for winner in [
            &mut record.golden_boot,
            &mut record.assist_king,
            &mut record.player_of_year,
            &mut record.clean_sheet_king,
            &mut record.most_appearances,
            &mut record.young_player,
        ] {
            if winner
                .as_ref()
                .is_some_and(|w| is_imported_person(&w.player_id))
            {
                *winner = None;
                removed += 1;
            }
        }
    }
    game.world_history.season_awards.retain(|record| {
        record.season >= first_season
            || record.golden_boot.is_some()
            || record.assist_king.is_some()
            || record.player_of_year.is_some()
            || record.clean_sheet_king.is_some()
            || record.most_appearances.is_some()
            || record.young_player.is_some()
            || record.manager_of_season.is_some()
    });
    removed
}

/// Whether the career holds real players and none of them has a recorded past yet, so that a newer
/// import could still give them one.
pub fn lacks_recorded_careers(game: &Game) -> bool {
    let mut imported = game
        .players
        .iter()
        .filter(|player| is_imported_person(&player.id))
        .peekable();
    imported.peek().is_some() && imported.all(|player| player.background.is_none())
}

/// Gives each imported player of the roster the recorded past of the record that names him by id,
/// full name and birth date, when he has none. Returns how many received one. Nothing else about
/// him changes.
pub fn adopt_recorded_careers(game: &mut Game, records: Vec<RecordedCareer>) -> usize {
    let teams: HashSet<String> = game.teams.iter().map(|team| team.id.clone()).collect();
    let mut records: HashMap<String, RecordedCareer> = records
        .into_iter()
        .filter(|record| is_imported_person(&record.id))
        .map(|record| (record.id.clone(), record))
        .collect();
    let mut adopted = 0;
    for player in game.players.iter_mut().filter(|p| p.background.is_none()) {
        let Some(record) = records.remove(&player.id) else {
            continue;
        };
        if record.full_name != player.full_name || record.date_of_birth != player.date_of_birth {
            continue;
        }
        let Some(mut background) = record.background else {
            continue;
        };
        for spell in &mut background.spells {
            if spell.team_id.as_ref().is_some_and(|id| !teams.contains(id)) {
                spell.team_id = None;
            }
        }
        player.background = Some(background);
        player.provenance.earlier_career = EarlierCareer::Unavailable;
        adopted += 1;
    }
    adopted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use crate::test_support::uniform_attributes;
    use chrono::{TimeZone, Utc};
    use domain::career_background::{BackgroundSpell, CareerBackground, StatScope};
    use domain::manager::Manager;
    use domain::player::{Player, Position};
    use domain::retired_player::RetiredPlayer;
    use domain::team::Team;
    use domain::world_history::{HistoricalPlayerAwardWinner, HistoricalSeasonAwardsRecord};

    fn entry(season: u32, synthetic: bool) -> CareerEntry {
        CareerEntry {
            season,
            team_id: "fm-c-1".into(),
            team_name: "Real Madrid C.F.".into(),
            appearances: 33,
            goals: 18,
            assists: 6,
            synthetic,
        }
    }

    fn player(id: &str, career: Vec<CareerEntry>) -> Player {
        let mut player = Player::new(
            id.into(),
            id.into(),
            format!("Name {id}"),
            "1998-12-20".into(),
            "FR".into(),
            Position::Forward,
            uniform_attributes(50),
        );
        player.team_id = Some("fm-c-1".into());
        player.career = career;
        player
    }

    fn as_json(players: &[Player]) -> serde_json::Value {
        serde_json::to_value(players).expect("players")
    }

    /// A career begun in 2026, like the owner's.
    fn game(players: Vec<Player>) -> Game {
        let start = Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap();
        let clock = GameClock {
            current_date: Utc.with_ymd_and_hms(2027, 9, 1, 0, 0, 0).unwrap(),
            start_date: start,
        };
        let manager = Manager::new(
            "m1".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "GB".into(),
        );
        let team = Team::new(
            "fm-c-1".into(),
            "Real Madrid C.F.".into(),
            "RMA".into(),
            "ES".into(),
            "Madrid".into(),
            "Bernabéu".into(),
            80_000,
        );
        Game::new(clock, manager, vec![team], players, vec![], vec![])
    }

    fn winner(id: &str) -> Option<HistoricalPlayerAwardWinner> {
        Some(HistoricalPlayerAwardWinner {
            player_id: id.into(),
            player_name: id.into(),
            team_id: "fm-c-1".into(),
            team_name: "Real Madrid C.F.".into(),
            value: 21.0,
        })
    }

    fn awards(season: u32, golden: &str, assists: &str) -> HistoricalSeasonAwardsRecord {
        HistoricalSeasonAwardsRecord {
            origin: domain::record_origin::RecordOrigin::Recorded,
            season,
            golden_boot: winner(golden),
            assist_king: winner(assists),
            player_of_year: None,
            clean_sheet_king: None,
            most_appearances: None,
            young_player: None,
            manager_of_season: None,
        }
    }

    /// Given the reserved import ids, a generated id and a look-alike,
    /// When asked whether each is an imported person,
    /// Then only the reserved namespaces followed by a number are.
    #[test]
    fn only_the_reserved_import_ids_are_real_people() {
        let answers: Vec<bool> = [
            "fm-p-40368",
            "fm-s-7",
            "fm-p-x",
            "fm-p-",
            "gen-12",
            "afm-p-1",
        ]
        .into_iter()
        .map(is_imported_person)
        .collect();

        assert_eq!(answers, vec![true, true, false, false, false, false]);
    }

    /// Given a real player with invented past seasons and two seasons the game played, one of them
    /// with two clubs,
    /// When the invented history is removed,
    /// Then only the invented seasons go, he is marked as having no earlier career, and the game's
    /// own seasons are exactly as before.
    #[test]
    fn a_real_player_loses_only_his_invented_seasons() {
        // Two clubs in 2026/27: he moved during the season.
        let loaned_out = CareerEntry {
            team_id: "fm-c-2".into(),
            team_name: "Elsewhere".into(),
            appearances: 7,
            ..entry(2026, false)
        };
        let played = vec![entry(2026, false), loaned_out, entry(2027, false)];
        let mut career = vec![entry(2024, true), entry(2025, true)];
        career.extend(played.clone());
        let mut game = game(vec![player("fm-p-40368", career)]);

        let removal = remove_invented_histories(&mut game);

        assert_eq!(game.players[0].career, played);
        assert_eq!(
            game.players[0].provenance.earlier_career,
            EarlierCareer::Unavailable
        );
        assert_eq!((removal.roster_players, removal.roster_entries), (1, 2));
        assert!(removal.changes_save());
    }

    /// Given a generated player with a generated history and a real player whose pre-career season
    /// a world file recorded,
    /// When the invented history is removed,
    /// Then neither loses anything.
    #[test]
    fn generated_players_and_recorded_seasons_are_left_alone() {
        let generated = player("gen-1", vec![entry(2024, true), entry(2025, true)]);
        let mut real = player("fm-p-1", vec![entry(2025, false)]);
        real.provenance.earlier_career = EarlierCareer::Unavailable;
        let mut game = game(vec![generated.clone(), real.clone()]);

        let removal = remove_invented_histories(&mut game);

        assert_eq!(as_json(&game.players), as_json(&[generated, real]));
        assert_eq!(removal, InventedHistoryRemoval::default());
    }

    /// Given a career already repaired,
    /// When the removal runs again,
    /// Then nothing changes and the save is not rewritten.
    #[test]
    fn the_removal_is_idempotent() {
        let mut game = game(vec![player("fm-p-1", vec![entry(2025, true)])]);
        remove_invented_histories(&mut game);
        let repaired = as_json(&game.players);

        let again = remove_invented_histories(&mut game);

        assert_eq!(as_json(&game.players), repaired);
        assert!(!again.changes_save());
    }

    /// Given a retired real player with invented seasons,
    /// When the invented history is removed,
    /// Then his archived record loses them, and that alone does not ask for the save to be
    /// rewritten, since the archive on disk never is.
    #[test]
    fn a_retired_real_player_loses_his_invented_seasons_in_memory() {
        // The unmarked season before the career is kept: the archive cannot say it was invented.
        let retiree = player(
            "fm-p-9",
            vec![entry(2024, false), entry(2025, true), entry(2026, false)],
        );
        let generated = player("gen-9", vec![entry(2025, true)]);
        let mut game = game(vec![]);
        for one in [&retiree, &generated] {
            game.retired_players
                .push(RetiredPlayer::from_player(one, "2027-06-30", 2026));
        }

        let removal = remove_invented_histories(&mut game);

        assert_eq!(
            game.retired_players[0].career,
            vec![entry(2024, false), entry(2026, false)]
        );
        assert_eq!(game.retired_players[1].career, vec![entry(2025, true)]);
        assert_eq!(removal.archived_entries, 1);
        assert!(!removal.changes_save());
    }

    /// Given past awards naming a real player and a generated one, a past season where only real
    /// players won, and an award the game itself gave a real player,
    /// When the invented history is removed,
    /// Then the pre-career wins of real players go, the empty season goes with them, and the
    /// generated winner and the game's own award stay.
    #[test]
    fn pre_career_awards_won_with_invented_figures_are_removed() {
        let mut game = game(vec![]);
        game.world_history.season_awards = vec![
            awards(2026, "fm-p-1", "fm-p-2"),
            awards(2025, "fm-p-1", "gen-5"),
            awards(2024, "fm-p-1", "fm-p-2"),
        ];

        let removal = remove_invented_histories(&mut game);

        let kept: Vec<_> = game
            .world_history
            .season_awards
            .iter()
            .map(|record| {
                (
                    record.season,
                    record.golden_boot.as_ref().map(|w| w.player_id.as_str()),
                    record.assist_king.as_ref().map(|w| w.player_id.as_str()),
                )
            })
            .collect();
        assert_eq!(
            kept,
            vec![
                (2026, Some("fm-p-1"), Some("fm-p-2")),
                (2025, None, Some("gen-5")),
            ]
        );
        assert_eq!(removal.awards, 3);
        assert!(removal.changes_save());
    }

    /// Given a new career from the current imported world, whose real players are marked as having
    /// no earlier career and whose real managers are given generated past seasons and awards,
    /// When the history generator runs and the removal then runs, as it does when the save is
    /// first reopened,
    /// Then nothing is removed and the save is not rewritten: a new career reopens as it was.
    #[test]
    fn a_new_career_from_the_current_world_is_left_exactly_as_generated() {
        let teams: Vec<Team> = (1..=4)
            .map(|n| {
                Team::new(
                    format!("fm-c-{n}"),
                    format!("Club {n}"),
                    format!("C{n}"),
                    "ES".into(),
                    "City".into(),
                    "Ground".into(),
                    10_000,
                )
            })
            .collect();
        let mut players = Vec::new();
        let mut managers = Vec::new();
        for (n, team) in teams.iter().enumerate() {
            for k in 0..3 {
                let mut one = player(&format!("fm-p-{n}{k}"), vec![]);
                one.team_id = Some(team.id.clone());
                one.provenance.earlier_career = EarlierCareer::Unavailable;
                players.push(one);
            }
            let mut manager = Manager::new(
                format!("fm-s-{n}"),
                "Real".into(),
                format!("Coach {n}"),
                "1970-01-01".into(),
                "ES".into(),
            );
            manager.hire(team.id.clone());
            managers.push(manager);
        }
        let mut career = game(players);
        career.teams = teams;
        for (team, manager) in career.teams.iter_mut().zip(&managers) {
            team.manager_id = Some(manager.id.clone());
        }
        career.managers.extend(managers);
        crate::history_generation::generate_past_world_history(&mut career, 2026, 4);
        assert!(
            career
                .world_history
                .season_awards
                .iter()
                .any(|r| r.manager_of_season.is_some()),
            "the generator gives past manager awards, or this test checks nothing"
        );
        let generated = career.world_history.season_awards.clone();

        let removal = remove_invented_histories(&mut career);

        assert_eq!(career.world_history.season_awards, generated);
        assert!(!removal.changes_save(), "{removal:?}");
    }

    /// Given a career saved before invented seasons were marked, so a real player's past seasons
    /// carry no mark and nothing says where his earlier career comes from,
    /// When the invented history is removed,
    /// Then his pre-career seasons go, since the import never gave a real player any, and the
    /// season the game played stays.
    #[test]
    fn a_career_saved_before_seasons_were_marked_loses_the_unmarked_past_too() {
        let mut game = game(vec![player(
            "fm-p-7",
            vec![entry(2024, false), entry(2025, false), entry(2026, false)],
        )]);

        remove_invented_histories(&mut game);

        assert_eq!(game.players[0].career, vec![entry(2026, false)]);
    }

    /// Given a real player saved before he was marked as real, with no past season at all,
    /// When the invented history is removed,
    /// Then marking him is itself a change the save must keep.
    #[test]
    fn marking_a_real_player_is_written_back() {
        let mut game = game(vec![player("fm-p-5", vec![])]);

        let removal = remove_invented_histories(&mut game);

        assert_eq!((removal.roster_players, removal.roster_entries), (1, 0));
        assert!(removal.changes_save());
    }

    /// Given a record naming a club the career has,
    /// When adopted,
    /// Then the spell keeps that club's id.
    #[test]
    fn an_adopted_spell_keeps_the_id_of_a_club_the_career_has() {
        let mut game = game(vec![player("fm-p-1", vec![])]);

        adopt_recorded_careers(
            &mut game,
            vec![record("fm-p-1", "Name fm-p-1", "1998-12-20", "fm-c-1")],
        );

        let spells = &game.players[0].background.as_ref().expect("adopted").spells;
        assert_eq!(spells[0].team_id.as_deref(), Some("fm-c-1"));
    }

    fn record(id: &str, full_name: &str, born: &str, team: &str) -> RecordedCareer {
        RecordedCareer {
            id: id.into(),
            full_name: full_name.into(),
            date_of_birth: born.into(),
            background: Some(CareerBackground {
                scope: StatScope::League,
                spells: vec![BackgroundSpell {
                    season: 2024,
                    club_name: "Somewhere".into(),
                    team_id: Some(team.into()),
                    appearances: Some(3),
                    ..BackgroundSpell::default()
                }],
            }),
        }
    }

    /// Given a career with a real player and no recorded pasts, and records naming him, a namesake
    /// born another day, and a generated player,
    /// When the records are adopted,
    /// Then only the record matching id, name and birth date is taken, a club the career does not
    /// have loses its id and keeps its name, and nothing else about the player changes.
    #[test]
    fn only_a_record_proven_to_be_the_players_is_adopted() {
        let mut real = player("fm-p-1", vec![entry(2026, false)]);
        real.provenance.earlier_career = EarlierCareer::Unavailable;
        let namesake = player("fm-p-2", vec![]);
        let generated = player("gen-3", vec![]);
        let renamed = player("fm-p-4", vec![]);
        let mut game = game(vec![real.clone(), namesake, generated, renamed]);
        assert!(lacks_recorded_careers(&game));

        let adopted = adopt_recorded_careers(
            &mut game,
            vec![
                record("fm-p-1", "Name fm-p-1", "1998-12-20", "fm-c-999"),
                record("fm-p-2", "Name fm-p-2", "1998-12-21", "fm-c-1"),
                record("gen-3", "Name gen-3", "1998-12-20", "fm-c-1"),
                record("fm-p-4", "Someone Else", "1998-12-20", "fm-c-1"),
            ],
        );

        assert_eq!(adopted, 1);
        let spells = &game.players[0].background.as_ref().expect("adopted").spells;
        assert_eq!(
            (spells[0].team_id.clone(), spells[0].club_name.as_str()),
            (None, "Somewhere")
        );
        real.background = game.players[0].background.clone();
        assert_eq!(as_json(&game.players[..1]), as_json(&[real]));
        assert_eq!(game.players[1].background, None);
        assert_eq!(game.players[2].background, None);
        assert_eq!(game.players[3].background, None);
        assert!(!lacks_recorded_careers(&game));
    }

    /// Given a player who already has a recorded past,
    /// When other records are adopted,
    /// Then his is kept: a career keeps what it was given.
    #[test]
    fn a_recorded_past_is_never_replaced() {
        let mut real = player("fm-p-1", vec![]);
        real.background = Some(CareerBackground::default());
        let mut game = game(vec![real]);

        let adopted = adopt_recorded_careers(
            &mut game,
            vec![record("fm-p-1", "Name fm-p-1", "1998-12-20", "fm-c-1")],
        );

        assert_eq!(adopted, 0);
        assert_eq!(
            game.players[0].background,
            Some(CareerBackground::default())
        );
    }

    /// Given a generated world's career,
    /// When asked whether it lacks recorded careers,
    /// Then it does not: there is no real player to give one to.
    #[test]
    fn a_generated_career_has_nothing_to_adopt() {
        let game = game(vec![player("gen-1", vec![])]);

        assert!(!lacks_recorded_careers(&game));
    }
}
