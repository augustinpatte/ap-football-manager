//! What makes the winter window different from the summer one for the clubs run by the AI.
//!
//! The summer window is the market's main event: after the first weeks every club looks, because a
//! new season is being built. January is a repair window. A club shops in it when its squad has a
//! real hole (a long injury, thin cover, a position left bare: the needs the squad model already
//! reads) or when the season has put it under pressure it can see in the table (a relegation
//! fight, a title race). A balanced club in mid-table does nothing, and the market as a whole
//! closes fewer deals a day than it does in August. Nothing here raises a spending ceiling or
//! forces a purchase; it only decides who goes looking.
//!
//! Only what the clubs can know is used: the table as it stands, never a result still to be
//! played.

use crate::game::Game;
use domain::league::CompetitionType;
use domain::season::TransferWindowKind;
use std::collections::HashSet;

/// Clubs from the bottom of the table that count as fighting relegation.
const RELEGATION_FIGHT_PLACES: usize = 3;
/// Clubs from the top of the table that count as in the title race.
const TITLE_RACE_PLACES: usize = 2;
/// A table smaller than this has no relegation fight or title race worth the name.
const MIN_CLUBS_IN_TABLE: usize = 12;
/// Share of a league's matches that must be played before its table is read as a verdict.
const MIN_SEASON_SHARE_PLAYED: f64 = 0.35;
/// Share (of 100) of pressed clubs without a hole in the squad that go looking on a given day.
const PRESSED_CLUB_SHOPS_PCT: u64 = 35;
/// The market's daily deal ceiling in January, against 1 in August.
pub(super) const WINTER_ACTIVITY_SHARE: f64 = 0.6;

/// Whether the window the clock is in is the winter one.
pub(super) fn is_winter(game: &Game) -> bool {
    game.season_context.transfer_window.kind == Some(TransferWindowKind::Winter)
}

/// Clubs whose place in a domestic league table, once the season is far enough along, puts them in
/// a relegation fight or the title race.
pub(super) fn pressed_clubs(game: &Game) -> HashSet<String> {
    let mut pressed = HashSet::new();
    for league in game
        .competitions
        .iter()
        .filter(|league| league.kind == CompetitionType::League)
    {
        let table = league.sorted_standings();
        if table.len() < MIN_CLUBS_IN_TABLE {
            continue;
        }
        let rounds = (table.len() - 1) * 2;
        let played = table.iter().map(|row| row.played).max().unwrap_or(0);
        if (f64::from(played)) < MIN_SEASON_SHARE_PLAYED * rounds as f64 {
            continue;
        }
        pressed.extend(
            table
                .iter()
                .take(TITLE_RACE_PLACES)
                .map(|r| r.team_id.clone()),
        );
        pressed.extend(
            table
                .iter()
                .rev()
                .take(RELEGATION_FIGHT_PLACES)
                .map(|r| r.team_id.clone()),
        );
    }
    pressed
}

/// Whether a club waits for the summer window instead of shopping today. Only a *real* hole takes it
/// to the market in January: a position its depth leaves bare (`positional_need`) or an urgent hole
/// the squad model reads (`squad_need`). A *loan need* is not one. It is true of a club whenever any
/// player of a position the club could improve on is listed for loan, which is the case of nearly
/// every club on nearly every day (measured in the FM24 world: 92 to 98 per cent of club-days in
/// both windows), so counting it as a reason to shop made the winter gate wait for nobody and a
/// balanced club bought replacement-level players in January. A pressed club (title race,
/// relegation fight) still looks on some days, as before.
pub(super) fn waits_for_summer(
    positional_need: bool,
    squad_need: bool,
    pressed: bool,
    draw: u64,
) -> bool {
    !(positional_need || squad_need || shops_without_a_hole(pressed, draw))
}

/// Whether a club in January with no hole in its squad goes looking today. A pressed club looks on
/// some days (`draw` is a stable per-club-per-day number); a comfortable one never does.
pub(super) fn shops_without_a_hole(pressed: bool, draw: u64) -> bool {
    pressed && draw % 100 < PRESSED_CLUB_SHOPS_PCT
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::league::{League, StandingEntry};

    fn table(rows: &[(&str, u32, u32)]) -> League {
        League {
            id: "d1".to_string(),
            kind: CompetitionType::League,
            standings: rows
                .iter()
                .map(|(id, played, points)| {
                    let mut row = StandingEntry::new((*id).to_string());
                    row.played = *played;
                    row.points = *points;
                    row
                })
                .collect(),
            ..Default::default()
        }
    }

    fn twenty_club_table(played: u32) -> League {
        let rows: Vec<(String, u32, u32)> = (0..20)
            .map(|place| (format!("c{place}"), played, 60 - place as u32 * 2))
            .collect();
        let borrowed: Vec<(&str, u32, u32)> = rows
            .iter()
            .map(|(id, played, points)| (id.as_str(), *played, *points))
            .collect();
        table(&borrowed)
    }

    fn game_with(league: League) -> Game {
        let mut game = crate::game::Game::new(
            crate::clock::GameClock::new(chrono::Utc::now()),
            domain::manager::Manager::new(
                "m".into(),
                "A".into(),
                "B".into(),
                "1980-01-01".into(),
                "ENG".into(),
            ),
            vec![],
            vec![],
            vec![],
            vec![],
        );
        game.competitions = vec![league];
        game
    }

    /// Given a twenty-club league halfway through its season
    /// When the pressed clubs are read
    /// Then they are the top two and the bottom three, and nobody in between.
    #[test]
    fn the_title_race_and_the_relegation_fight_are_pressed() {
        let pressed = pressed_clubs(&game_with(twenty_club_table(19)));
        let expected: HashSet<String> = ["c0", "c1", "c17", "c18", "c19"]
            .iter()
            .map(|id| (*id).to_string())
            .collect();
        assert_eq!(pressed, expected);
    }

    /// Given a league whose season has barely begun
    /// When the pressed clubs are read
    /// Then none is pressed: three matches do not make a relegation fight.
    #[test]
    fn an_early_table_presses_nobody() {
        assert!(pressed_clubs(&game_with(twenty_club_table(3))).is_empty());
    }

    /// Given a small league
    /// When the pressed clubs are read
    /// Then none is pressed: the table is too short to have a fight.
    #[test]
    fn a_small_table_presses_nobody() {
        let league = table(&[("a", 20, 30), ("b", 20, 20), ("c", 20, 10)]);
        assert!(pressed_clubs(&game_with(league)).is_empty());
    }

    /// Given a club whose only "need" is a loan need (it is true of almost every club)
    /// When it decides whether to wait for summer
    /// Then it waits; and a club with a bare position or an urgent squad hole does not, whatever
    ///      the table says, while a pressed club without a hole shops on its minority of days.
    #[test]
    fn only_a_real_hole_or_pressure_takes_a_club_to_the_january_market() {
        for draw in 0..100 {
            assert!(waits_for_summer(false, false, false, draw), "balanced");
            assert!(!waits_for_summer(true, false, false, draw), "bare position");
            assert!(
                !waits_for_summer(false, true, false, draw),
                "urgent squad hole"
            );
            assert!(!waits_for_summer(true, true, true, draw));
        }
        let pressed_days = (0..100)
            .filter(|draw| !waits_for_summer(false, false, true, *draw))
            .count();
        let shops_on = (0..100)
            .filter(|draw| shops_without_a_hole(true, *draw))
            .count();
        assert_eq!(
            pressed_days, shops_on,
            "a pressed club shops exactly when the draw says so"
        );
        assert!(pressed_days > 0 && pressed_days < 100);
    }

    /// Given a pressed club and a comfortable one across every possible daily draw
    /// When each is asked whether it shops without a hole in its squad
    /// Then the comfortable club never does and the pressed one does on a minority of days.
    #[test]
    fn a_comfortable_club_never_shops_without_a_hole_and_a_pressed_one_sometimes_does() {
        let comfortable = (0..100)
            .filter(|draw| shops_without_a_hole(false, *draw))
            .count();
        let pressed = (0..100)
            .filter(|draw| shops_without_a_hole(true, *draw))
            .count();
        assert_eq!(comfortable, 0);
        assert_eq!(pressed, 35, "a pressed club shops on 35 days in a hundred");
    }
}
