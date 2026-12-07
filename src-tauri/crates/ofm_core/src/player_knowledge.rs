//! What the manager's club knows about a player: the one rule every screen that shows a player's
//! rating, potential, condition or wage reads, so none of them decides it for itself.

use chrono::Datelike;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use domain::player::Player;
use serde::Serialize;

use crate::game::Game;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerKnowledge {
    /// The club's own player, including one it has loaned out or loaned in.
    Own,
    /// A player at a club in the manager's own division: the staff see him every season.
    Known,
    /// A player the club has a scout's report on, and whether that report still describes him.
    Scouted { scouted_on: String, current: bool },
    /// Nothing beyond what is public.
    Unknown,
}

/// The strongest thing the club knows, in this order: its own player, then a player in its division
/// (or a free agent who left a club in it within the last two seasons), then one a scout reported
/// on, then nothing. A scouted player at a club in the manager's division is
/// `Known` (live), not `Scouted` (a snapshot). An unemployed manager has no club and no division, so
/// he knows only the players his scouts reported on.
pub fn player_knowledge(game: &Game, player: &Player) -> PlayerKnowledge {
    knowledge_from(game, &Viewer::of(game), player)
}

/// The manager's club and the league table it plays in, worked out once per request rather than
/// once per player.
pub(crate) struct Viewer<'a> {
    club: Option<&'a str>,
    division: Option<&'a str>,
    /// Whether a club plays in the viewer's division, asked once per club: a list of thousands of
    /// players names a few hundred clubs, and finding a club's table walks every competition.
    club_in_division: RefCell<HashMap<String, bool>>,
}

impl<'a> Viewer<'a> {
    pub(crate) fn of(game: &'a Game) -> Self {
        let club = game.manager.team_id.as_deref();
        Self {
            club,
            division: club.and_then(|club| division_of(game, club)),
            club_in_division: RefCell::new(HashMap::new()),
        }
    }

    /// Whether a free agent left a club of the viewer's division recently enough that the staff
    /// still know him: they saw him play every season, a release does not make him a stranger. No
    /// attribute beyond what `Known` already shows, and nobody is held back for the viewer: this is
    /// what the club knows, not who it may sign.
    fn saw_free_agent_play_in_division(&self, game: &Game, player: &Player) -> bool {
        let Some((club, season)) = last_club_of(player) else {
            return false;
        };
        season + FAMILIAR_SEASONS >= season_of(game.clock.current_date.date_naive())
            && self.sees_club_play_in_division(game, club)
    }

    fn sees_club_play_in_division(&self, game: &Game, club: &str) -> bool {
        let Some(division) = self.division else {
            return false;
        };
        if let Some(known) = self.club_in_division.borrow().get(club) {
            return *known;
        }
        let plays_there = division_of(game, club) == Some(division);
        self.club_in_division
            .borrow_mut()
            .insert(club.to_string(), plays_there);
        plays_there
    }
}

pub(crate) fn knowledge_from(game: &Game, viewer: &Viewer, player: &Player) -> PlayerKnowledge {
    if viewer
        .club
        .is_some_and(|club| is_at_or_owned_by(player, club))
    {
        return PlayerKnowledge::Own;
    }
    if player
        .team_id
        .as_deref()
        .is_some_and(|club| viewer.sees_club_play_in_division(game, club))
    {
        return PlayerKnowledge::Known;
    }
    if player.team_id.is_none() && viewer.saw_free_agent_play_in_division(game, player) {
        return PlayerKnowledge::Known;
    }
    scouted_or_unknown(game, player)
}

/// The season a date belongs to, as its first calendar year: July onward is the new season.
fn season_of(date: chrono::NaiveDate) -> u32 {
    let year = date.year();
    u32::try_from(if date.month() >= 7 { year } else { year - 1 }).unwrap_or(0)
}

/// The last club a free agent played for and the season he last did: the club that released him or
/// the latest senior spell of his recorded past, whichever is more recent.
fn last_club_of(player: &Player) -> Option<(&str, u32)> {
    let released = player
        .movement_history
        .iter()
        .rev()
        .find(|entry| entry.kind == domain::player::PlayerMovementKind::Released)
        .and_then(|entry| {
            let club = entry.from_team_id.as_deref()?;
            let date = chrono::NaiveDate::parse_from_str(entry.date.get(..10)?, "%Y-%m-%d").ok()?;
            Some((club, season_of(date)))
        });
    let recorded = player
        .background
        .as_ref()
        .and_then(|background| {
            background
                .spells
                .iter()
                .rev()
                .find(|spell| !spell.loan && !spell.youth && spell.team_id.is_some())
        })
        .and_then(|spell| Some((spell.team_id.as_deref()?, spell.season)));
    [released, recorded]
        .into_iter()
        .flatten()
        .max_by_key(|(_, season)| *season)
}

/// How many seasons back a free agent's last club still counts as one the staff watched.
const FAMILIAR_SEASONS: u32 = 1;

/// The club holds his contract (a loaned-out player's `team_id` is the borrower) or he plays for it
/// (a loaned-in player's `team_id` is the club).
fn is_at_or_owned_by(player: &Player, club_id: &str) -> bool {
    player.team_id.as_deref() == Some(club_id)
        || player
            .active_loan
            .as_ref()
            .is_some_and(|loan| loan.parent_team_id == club_id)
}

/// The league table a club contests. The legacy `game.league` never stands in for one.
fn division_of<'a>(game: &'a Game, club: &str) -> Option<&'a str> {
    crate::end_of_season::club_league_table(game, club).map(|league| league.id.as_str())
}

fn scouted_or_unknown(game: &Game, player: &Player) -> PlayerKnowledge {
    match crate::slices::scouted_report::query_scouted_report(game, &player.id) {
        Some(view) => PlayerKnowledge::Scouted {
            current: !view.out_of_date,
            scouted_on: view.report.scouted_on,
        },
        None => PlayerKnowledge::Unknown,
    }
}

/// The knowledge of each requested player. An id no player has is left out of the answer.
pub fn players_knowledge(game: &Game, player_ids: &[String]) -> HashMap<String, PlayerKnowledge> {
    let wanted: HashSet<&str> = player_ids.iter().map(String::as_str).collect();
    let viewer = Viewer::of(game);
    game.players
        .iter()
        .filter(|player| wanted.contains(player.id.as_str()))
        .map(|player| (player.id.clone(), knowledge_from(game, &viewer, player)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use crate::game::ScoutedPlayer;
    use crate::test_support::uniform_attributes;
    use chrono::{TimeZone, Utc};
    use domain::league::League;
    use domain::manager::Manager;
    use domain::player::{ActiveLoan, Position};

    const MY_CLUB: &str = "mine";

    fn player(id: &str, team_id: Option<&str>) -> Player {
        let mut player = Player::new(
            id.to_string(),
            id.to_string(),
            id.to_string(),
            "2000-01-01".to_string(),
            "GB".to_string(),
            Position::Midfielder,
            uniform_attributes(60),
        );
        player.team_id = team_id.map(str::to_string);
        player
    }

    fn loan(parent: &str, borrower: &str) -> ActiveLoan {
        ActiveLoan {
            parent_team_id: parent.to_string(),
            loan_team_id: borrower.to_string(),
            loan_team_name: None,
            start_date: "2026-07-01".to_string(),
            end_date: "2027-06-30".to_string(),
            wage_contribution_pct: 100,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: domain::player::LoanTermsSource::Agreed,
            return_place_held: true,
        }
    }

    fn division(id: &str, clubs: &[&str]) -> League {
        let clubs: Vec<String> = clubs.iter().map(|club| club.to_string()).collect();
        League::new(id.to_string(), id.to_string(), 2026, &clubs)
    }

    /// My club and "rival" play in division one; "faraway" plays in division two.
    fn world(manager_club: Option<&str>, players: Vec<Player>) -> Game {
        let mut manager = Manager::new(
            "m1".to_string(),
            "A".to_string(),
            "B".to_string(),
            "1980-01-01".to_string(),
            "GB".to_string(),
        );
        manager.team_id = manager_club.map(str::to_string);
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 9, 15, 12, 0, 0).unwrap());
        let mut game = Game::new(clock, manager, vec![], players, vec![], vec![]);
        game.competitions = vec![
            division("division-one", &[MY_CLUB, "rival"]),
            division("division-two", &["faraway", "other"]),
        ];
        game
    }

    fn scouted(game: &mut Game, player_id: &str, scouted_on: &str) {
        game.scouted_players.push(ScoutedPlayer {
            player_id: player_id.to_string(),
            scouted_on: scouted_on.to_string(),
            attributes: uniform_attributes(60),
        });
    }

    fn knowledge_of(game: &Game, player_id: &str) -> PlayerKnowledge {
        let player = game.players.iter().find(|p| p.id == player_id).unwrap();
        player_knowledge(game, player)
    }

    /// Given a player at the manager's club
    /// When the club's knowledge of him is asked
    /// Then he is the club's own
    #[test]
    fn a_player_at_the_club_is_its_own() {
        let game = world(Some(MY_CLUB), vec![player("p", Some(MY_CLUB))]);

        assert_eq!(knowledge_of(&game, "p"), PlayerKnowledge::Own);
    }

    /// Given a player the club has loaned out to a club in another division
    /// When the club's knowledge of him is asked
    /// Then he is still its own: it holds his contract
    #[test]
    fn a_player_the_club_loaned_out_is_still_its_own() {
        let mut loanee = player("p", Some("faraway"));
        loanee.active_loan = Some(loan(MY_CLUB, "faraway"));
        let game = world(Some(MY_CLUB), vec![loanee]);

        assert_eq!(knowledge_of(&game, "p"), PlayerKnowledge::Own);
    }

    /// Given a player another division's club has loaned to the manager's club
    /// When the club's knowledge of him is asked
    /// Then he is its own: he trains with it every day
    #[test]
    fn a_player_loaned_in_is_the_clubs_own() {
        let mut loanee = player("p", Some(MY_CLUB));
        loanee.active_loan = Some(loan("faraway", MY_CLUB));
        let game = world(Some(MY_CLUB), vec![loanee]);

        assert_eq!(knowledge_of(&game, "p"), PlayerKnowledge::Own);
    }

    /// Given a player at a club in the manager's own division
    /// When the club's knowledge of him is asked
    /// Then he is known, without a scout
    #[test]
    fn a_rival_in_the_same_division_is_known() {
        let game = world(Some(MY_CLUB), vec![player("p", Some("rival"))]);

        assert_eq!(knowledge_of(&game, "p"), PlayerKnowledge::Known);
    }

    /// Given a player at a club in another division, never scouted
    /// When the club's knowledge of him is asked
    /// Then nothing is known
    #[test]
    fn a_player_in_another_division_is_unknown() {
        let game = world(Some(MY_CLUB), vec![player("p", Some("faraway"))]);

        assert_eq!(knowledge_of(&game, "p"), PlayerKnowledge::Unknown);
    }

    /// Given a player in another division whom a scout reported on
    /// When the club's knowledge of him is asked
    /// Then it is the scout's report, dated, current or not exactly as the report itself says
    #[test]
    fn a_scouted_player_is_known_through_the_report_and_its_own_verdict() {
        for scouted_on in ["2026-03-10", "2026-09-01"] {
            let mut game = world(Some(MY_CLUB), vec![player("p", Some("faraway"))]);
            game.season_context.season_start = Some("2026-08-01".to_string());
            scouted(&mut game, "p", scouted_on);
            let report_is_out_of_date =
                crate::slices::scouted_report::query_scouted_report(&game, "p")
                    .unwrap()
                    .out_of_date;

            assert_eq!(
                knowledge_of(&game, "p"),
                PlayerKnowledge::Scouted {
                    scouted_on: scouted_on.to_string(),
                    current: !report_is_out_of_date,
                }
            );
        }
    }

    /// Given a free agent, never scouted, and one a scout reported on
    /// When the club's knowledge of each is asked
    /// Then the first is unknown (no club puts him in anyone's division) and the second is scouted
    #[test]
    fn a_free_agent_is_unknown_unless_scouted() {
        let mut game = world(
            Some(MY_CLUB),
            vec![player("free", None), player("free-scouted", None)],
        );
        scouted(&mut game, "free-scouted", "2026-09-01");

        assert_eq!(knowledge_of(&game, "free"), PlayerKnowledge::Unknown);
        assert!(matches!(
            knowledge_of(&game, "free-scouted"),
            PlayerKnowledge::Scouted { .. }
        ));
    }

    fn released_from(club: &str, date: &str) -> domain::player::PlayerMovementEntry {
        let mut entry = domain::player::PlayerMovementEntry::new(
            date,
            domain::player::PlayerMovementKind::Released,
        );
        entry.from_team_id = Some(club.to_string());
        entry
    }

    fn free_agent_released_by(club: &str, date: &str) -> Player {
        let mut free = player("free", None);
        free.record_movement(released_from(club, date))
            .expect("release recorded");
        free
    }

    /// Given a free agent released this summer by a club of the manager's own division
    /// When the club's knowledge of him is asked
    /// Then he is known: the staff saw him play every week, with no scout and nothing granted
    ///   beyond what a player of the division shows
    #[test]
    fn a_free_agent_who_left_a_club_of_the_division_is_known() {
        let game = world(
            Some(MY_CLUB),
            vec![free_agent_released_by("rival", "2026-06-30")],
        );

        assert_eq!(knowledge_of(&game, "free"), PlayerKnowledge::Known);
    }

    /// Given free agents released by a club of another division, and one released by the
    ///   division's club three seasons ago
    /// When the club's knowledge of each is asked
    /// Then none is known: the familiarity is the division's, and it fades
    #[test]
    fn a_free_agent_from_elsewhere_or_long_gone_is_still_unknown() {
        let mut stale = free_agent_released_by("rival", "2023-06-30");
        stale.id = "stale".to_string();
        let mut abroad = free_agent_released_by("faraway", "2026-06-30");
        abroad.id = "abroad".to_string();
        let game = world(Some(MY_CLUB), vec![stale, abroad]);

        assert_eq!(knowledge_of(&game, "stale"), PlayerKnowledge::Unknown);
        assert_eq!(knowledge_of(&game, "abroad"), PlayerKnowledge::Unknown);
    }

    /// Given an imported free agent with no release in the game but a recorded last season at a
    ///   club of the manager's division
    /// When the club's knowledge of him is asked
    /// Then he is known, as the recorded past says he was there last season; and not when that
    ///   spell was a loan from elsewhere (the club he belonged to is not the division's)
    #[test]
    fn an_imported_free_agents_recorded_last_club_counts() {
        use domain::career_background::{BackgroundSpell, CareerBackground};
        let spell = |team: &str, loan: bool| BackgroundSpell {
            season: 2025,
            club_name: team.to_string(),
            team_id: Some(team.to_string()),
            loan,
            ..BackgroundSpell::default()
        };
        let mut recorded = player("recorded", None);
        recorded.background = Some(CareerBackground {
            spells: vec![spell("rival", false)],
            ..CareerBackground::default()
        });
        let mut on_loan_only = player("loaned", None);
        on_loan_only.background = Some(CareerBackground {
            spells: vec![spell("rival", true)],
            ..CareerBackground::default()
        });
        let game = world(Some(MY_CLUB), vec![recorded, on_loan_only]);

        assert_eq!(knowledge_of(&game, "recorded"), PlayerKnowledge::Known);
        assert_eq!(knowledge_of(&game, "loaned"), PlayerKnowledge::Unknown);
    }

    /// Given an unemployed manager
    /// When his knowledge of a player in division one, and of a scouted one, is asked
    /// Then no division is his, so the first is unknown, and the scouted one is still scouted
    #[test]
    fn an_unemployed_manager_knows_only_what_was_scouted() {
        let mut game = world(
            None,
            vec![player("p", Some("rival")), player("s", Some("faraway"))],
        );
        scouted(&mut game, "s", "2026-09-01");

        assert_eq!(knowledge_of(&game, "p"), PlayerKnowledge::Unknown);
        assert!(matches!(
            knowledge_of(&game, "s"),
            PlayerKnowledge::Scouted { .. }
        ));
    }

    /// Given two clubs in no league table, sharing only the old single league a legacy save keeps
    /// When the knowledge of the other club's player is asked
    /// Then the old league does not stand in for a division: he is unknown
    #[test]
    fn a_club_outside_every_table_knows_no_division() {
        let mut game = world(Some("homeless"), vec![player("p", Some("neighbour"))]);
        game.league = Some(division("legacy", &["homeless", "neighbour"]));

        assert_eq!(knowledge_of(&game, "p"), PlayerKnowledge::Unknown);
    }

    /// Given a request for several players, one of them an id no player has
    /// When their knowledge is asked in one go
    /// Then each real player is answered and the unknown id is left out
    #[test]
    fn a_bulk_request_answers_each_player_and_skips_unknown_ids() {
        let game = world(
            Some(MY_CLUB),
            vec![
                player("own", Some(MY_CLUB)),
                player("rival-player", Some("rival")),
            ],
        );
        let ids = ["own", "rival-player", "nobody"].map(str::to_string);

        let answer = players_knowledge(&game, &ids);

        assert_eq!(answer.len(), 2);
        assert_eq!(answer["own"], PlayerKnowledge::Own);
        assert_eq!(answer["rival-player"], PlayerKnowledge::Known);
    }
}
