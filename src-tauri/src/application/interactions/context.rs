//! What is true of the club, read from the game and from nothing the caller says.
//!
//! Every function takes the game and a club and returns facts: results over the last matches of
//! every competition (so a club in three competitions is not judged on one), a measure of how much
//! stronger one side is than another, where the club stands in its league. A topic is offered only
//! when these facts justify it, and with a sample large enough to say anything.

use domain::league::{CompetitionType, Fixture, FixtureCompetition};
use domain::player::{Player, SquadRole};
use ofm_core::game::Game;

/// Matches a form is read over, however many competitions they were played in.
pub(super) const FORM_WINDOW: usize = 5;
/// Fewest matches a form needs before it is called good or poor.
pub(super) const FORM_SAMPLE: usize = 3;
/// How far apart two sides' strength has to be, in rating points, for one to be the favourite.
pub(super) const FAVOURITE_GAP: i32 = 5;
/// Days ahead a match counts as "coming up".
pub(super) const UPCOMING_DAYS: i64 = 7;
/// Share of a league season that has to have been played before the table says anything.
pub(super) const TABLE_SAMPLE_SHARE: f32 = 0.3;
/// Places at the top and the bottom of the table that count as the two ends of it.
pub(super) const TABLE_END: usize = 3;
/// A heavy defeat: this many goals or more.
pub(super) const HEAVY_DEFEAT_MARGIN: u8 = 3;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Form {
    pub played: usize,
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
}

impl Form {
    /// Points per match, over the sample.
    pub fn points_per_match(&self) -> f32 {
        if self.played == 0 {
            return 0.0;
        }
        (self.wins * 3 + self.draws) as f32 / self.played as f32
    }

    pub fn is_poor(&self) -> bool {
        self.played >= FORM_SAMPLE && self.points_per_match() < 0.8 && self.losses >= 2
    }

    pub fn is_good(&self) -> bool {
        self.played > FORM_SAMPLE && self.points_per_match() >= 2.2
    }
}

/// A match of the club that has been played, from the club's side.
#[derive(Debug, Clone)]
pub(super) struct Played {
    pub fixture_id: String,
    pub date: String,
    pub opponent_id: String,
    pub goals_for: u8,
    pub goals_against: u8,
}

impl Played {
    pub fn margin(&self) -> i32 {
        i32::from(self.goals_for) - i32::from(self.goals_against)
    }
}

fn is_home(fixture: &Fixture, team_id: &str) -> bool {
    fixture.home_team_id == team_id
}

fn involves(fixture: &Fixture, team_id: &str) -> bool {
    fixture.home_team_id == team_id || fixture.away_team_id == team_id
}

/// The club's played matches, most recent first, on or before `today`. Friendlies and national
/// team matches do not say how the club is doing.
pub(super) fn played_matches(game: &Game, team_id: &str, today: &str) -> Vec<Played> {
    let mut matches: Vec<Played> = game
        .competitions
        .iter()
        .filter(|c| {
            c.kind != CompetitionType::FriendlyCup && c.kind != CompetitionType::InternationalNation
        })
        .flat_map(|c| c.fixtures.iter())
        .filter(|f| {
            involves(f, team_id)
                && f.result.is_some()
                && f.date.as_str() <= today
                && !matches!(
                    f.competition,
                    FixtureCompetition::Friendly
                        | FixtureCompetition::FriendlyCup
                        | FixtureCompetition::PreseasonTournament
                        | FixtureCompetition::InternationalNation
                )
        })
        .filter_map(|f| {
            let result = f.result.as_ref()?;
            let home = is_home(f, team_id);
            Some(Played {
                fixture_id: f.id.clone(),
                date: f.date.clone(),
                opponent_id: if home {
                    f.away_team_id.clone()
                } else {
                    f.home_team_id.clone()
                },
                goals_for: if home {
                    result.home_goals
                } else {
                    result.away_goals
                },
                goals_against: if home {
                    result.away_goals
                } else {
                    result.home_goals
                },
            })
        })
        .collect();
    matches.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then_with(|| b.fixture_id.cmp(&a.fixture_id))
    });
    matches
}

pub(super) fn form_of(matches: &[Played]) -> Form {
    let mut form = Form::default();
    for played in matches.iter().take(FORM_WINDOW) {
        form.played += 1;
        match played.margin() {
            m if m > 0 => form.wins += 1,
            0 => form.draws += 1,
            _ => form.losses += 1,
        }
    }
    form
}

/// A grievance the manager has not resolved that words only half answer, and one they cannot
/// answer at all: the same cut-offs `team_talk::cap_team_talk_delta` applies, so a topic is never
/// offered for a grievance the talk's own rules would not treat as one.
pub(super) const GRIEVANCE_SEVERITY: u8 = 50;
pub(super) const SERIOUS_GRIEVANCE_SEVERITY: u8 = 75;

/// The club's registered seniors: the squad a manager speaks to and the eleven that is measured.
pub(super) fn seniors<'a>(game: &'a Game, team_id: &'a str) -> impl Iterator<Item = &'a Player> {
    game.players.iter().filter(move |p| {
        p.team_id.as_deref() == Some(team_id) && p.squad_role == SquadRole::Senior && !p.retired
    })
}

/// The mean rating of a club's best eleven registered seniors: the plain measure of how good a
/// side is, the same for every club whatever its name.
pub(super) fn strength(game: &Game, team_id: &str) -> f32 {
    let mut ratings: Vec<u8> = seniors(game, team_id).map(|p| p.ovr).collect();
    ratings.sort_unstable_by(|a, b| b.cmp(a));
    ratings.truncate(11);
    if ratings.is_empty() {
        return 0.0;
    }
    ratings.iter().map(|r| f32::from(*r)).sum::<f32>() / ratings.len() as f32
}

/// How much stronger the club is than its opponent, in rating points (negative: weaker).
pub(super) fn strength_gap(game: &Game, team_id: &str, opponent_id: &str) -> i32 {
    (strength(game, team_id) - strength(game, opponent_id)).round() as i32
}

/// Where the club stands in its league: position, clubs, and the share of the season played.
pub(super) fn table_position(game: &Game, team_id: &str) -> Option<(usize, usize, f32)> {
    let league = game.competitions.iter().find(|c| {
        c.kind == CompetitionType::League && c.participant_ids.iter().any(|id| id == team_id)
    })?;
    // The one ordering of a league table, with its authored tie-breakers and a league phase.
    let table = league.sorted_standings();
    let size = table.len();
    let position = table.iter().position(|e| e.team_id == team_id)? + 1;
    let own = table.iter().find(|e| e.team_id == team_id)?;
    let season = (2 * size.saturating_sub(1)).max(1);
    Some((position, size, own.played as f32 / season as f32))
}

/// The club's next unplayed match within a week of `today`.
pub(super) fn upcoming_match<'a>(
    game: &'a Game,
    team_id: &str,
    today: &str,
) -> Option<&'a Fixture> {
    let horizon = chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d")
        .ok()?
        .checked_add_signed(chrono::Duration::days(UPCOMING_DAYS))?
        .format("%Y-%m-%d")
        .to_string();
    game.competitions
        .iter()
        .flat_map(|c| c.fixtures.iter())
        .filter(|f| {
            involves(f, team_id)
                && f.result.is_none()
                && f.date.as_str() >= today
                && f.date.as_str() <= horizon.as_str()
        })
        .min_by(|a, b| a.date.cmp(&b.date).then_with(|| a.id.cmp(&b.id)))
}

/// Whether a match matters more than a league week: a cup or continental tie, or a side clearly
/// stronger than the club's own.
pub(super) fn is_important(game: &Game, team_id: &str, fixture: &Fixture) -> bool {
    let opponent = if is_home(fixture, team_id) {
        &fixture.away_team_id
    } else {
        &fixture.home_team_id
    };
    matches!(
        fixture.competition,
        FixtureCompetition::Cup
            | FixtureCompetition::ContinentalClub
            | FixtureCompetition::InternationalClub
    ) || strength_gap(game, team_id, opponent) <= -FAVOURITE_GAP
}

/// How many registered seniors carry a grievance the manager has not resolved, at what weight.
pub(super) fn unresolved_grievances(game: &Game, team_id: &str) -> (usize, usize) {
    let (mut any, mut serious) = (0, 0);
    for player in seniors(game, team_id) {
        if let Some(issue) = player.morale_core.unresolved_issue.as_ref() {
            if issue.severity >= GRIEVANCE_SEVERITY {
                any += 1;
            }
            if issue.severity >= SERIOUS_GRIEVANCE_SEVERITY {
                serious += 1;
            }
        }
    }
    (any, serious)
}

/// How the match to come reads for the squad: the favourite, the underdog, or level.
pub(super) fn pre_match_topic(gap: i32) -> &'static str {
    if gap >= FAVOURITE_GAP {
        "favourite"
    } else if gap <= -FAVOURITE_GAP {
        "underdog"
    } else {
        "even"
    }
}

/// How a match at half time reads, from the score alone: behind, level, ahead.
pub(super) fn half_time_topic(goals_for: u32, goals_against: u32) -> &'static str {
    match goals_for.cmp(&goals_against) {
        std::cmp::Ordering::Less => "behind",
        std::cmp::Ordering::Equal => "level",
        std::cmp::Ordering::Greater => "ahead",
    }
}

/// How a finished match reads against what was expected of it.
pub(super) fn post_match_topic(played: &Played, gap: i32) -> &'static str {
    let margin = played.margin();
    if margin > 0 {
        if gap <= -FAVOURITE_GAP {
            "winSurprising"
        } else {
            "winExpected"
        }
    } else if margin == 0 {
        if gap >= FAVOURITE_GAP {
            "drawDisappointing"
        } else {
            "drawFair"
        }
    } else if -margin >= i32::from(HEAVY_DEFEAT_MARGIN) || gap >= FAVOURITE_GAP {
        "lossBad"
    } else {
        "lossExpected"
    }
}

/// `win`, `draw` or `loss`: the three variants the press questions come in.
pub(super) fn result_variant(played: &Played) -> &'static str {
    match played.margin() {
        m if m > 0 => "win",
        0 => "draw",
        _ => "loss",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given the plain forms of a short run of results
    /// Then a club is not called poor or good on too small a sample.
    #[test]
    fn a_form_needs_a_sample_before_it_is_called() {
        let two_defeats = Form {
            played: 2,
            wins: 0,
            draws: 0,
            losses: 2,
        };
        assert!(!two_defeats.is_poor());
        let three_defeats = Form {
            played: 3,
            wins: 0,
            draws: 0,
            losses: 3,
        };
        assert!(three_defeats.is_poor());
        let three_wins = Form {
            played: 3,
            wins: 3,
            draws: 0,
            losses: 0,
        };
        assert!(!three_wins.is_good());
        let four_wins = Form {
            played: 4,
            wins: 4,
            draws: 0,
            losses: 0,
        };
        assert!(four_wins.is_good());
    }

    /// Given the same margin against a much stronger and a much weaker side
    /// Then the result reads against what was expected, not only as a win or a loss.
    #[test]
    fn a_result_reads_against_what_was_expected() {
        let played = |for_, against| Played {
            fixture_id: "f".into(),
            date: "2026-08-01".into(),
            opponent_id: "o".into(),
            goals_for: for_,
            goals_against: against,
        };
        assert_eq!(post_match_topic(&played(1, 0), -8), "winSurprising");
        assert_eq!(post_match_topic(&played(1, 0), 0), "winExpected");
        assert_eq!(post_match_topic(&played(0, 0), 8), "drawDisappointing");
        assert_eq!(post_match_topic(&played(0, 0), -8), "drawFair");
        assert_eq!(post_match_topic(&played(0, 1), 0), "lossExpected");
        assert_eq!(post_match_topic(&played(0, 1), 8), "lossBad");
        assert_eq!(post_match_topic(&played(0, 3), 0), "lossBad");
    }

    #[test]
    fn the_match_to_come_reads_by_strength_not_by_name() {
        assert_eq!(pre_match_topic(5), "favourite");
        assert_eq!(pre_match_topic(-5), "underdog");
        assert_eq!(pre_match_topic(4), "even");
    }
}
