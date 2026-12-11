//! The club-season ledger's writer: what each of the manager's club's players did for it, match by
//! match, from the one canonical result path.
//!
//! The season counters on a player (`Player::stats`) are *his* season, whatever club he played for,
//! and are reset at the rollover; a leader read from them credits the club with goals scored
//! elsewhere and forgets anyone who has left. The ledger counts a line only for the club the player
//! was playing for in that match, and once per match.

use domain::season_review::ClubSeasonLedger;

use crate::game::Game;
use crate::match_rating::is_rated;

/// Which match a ledger is being fed from.
pub(crate) struct LedgerMatch<'a> {
    pub fixture_id: &'a str,
    pub competition_id: &'a str,
    pub season: u32,
    pub date: &'a str,
    pub home_team_id: &'a str,
    pub away_team_id: &'a str,
}

/// The identity a match is counted under: a fixture id alone is not unique across competitions and
/// editions.
fn match_key(on: &LedgerMatch<'_>) -> String {
    format!("{}:{}:{}", on.competition_id, on.season, on.fixture_id)
}

/// Adds a finished competitive match of `club` to its season's ledger. A match the club did not
/// play, or one already counted, changes nothing. Returns whether it was counted.
pub(crate) fn record_match(
    game: &mut Game,
    club: &str,
    on: &LedgerMatch<'_>,
    report: &engine::MatchReport,
) -> bool {
    if on.home_team_id != club && on.away_team_id != club {
        return false;
    }
    let key = match_key(on);
    let mut lines: Vec<(&String, &engine::PlayerMatchStats, String)> = report
        .player_stats
        .iter()
        .filter(|(_, stats)| stats.minutes_played > 0)
        .filter_map(|(id, stats)| {
            let player = game.players.iter().find(|p| &p.id == id)?;
            // The club he played for in this match: the fixture settles it, the registration is
            // only how we find which side he was on.
            (player.team_id.as_deref() == Some(club))
                .then(|| (id, stats, player.match_name.clone()))
        })
        .collect();
    // Sorted, so the ledger's order never depends on a hash map's.
    lines.sort_by(|a, b| a.0.cmp(b.0));
    let ledger: &mut ClubSeasonLedger = game.season_reviews.ledger_mut(club, on.season, on.date);
    if ledger.counted.contains(&key) {
        return false;
    }
    ledger.counted.push(key);
    ledger.matches += 1;
    for (id, stats, name) in lines {
        let line = ledger.line_mut(id, &name);
        line.appearances += 1;
        line.goals += u32::from(stats.goals);
        line.assists += u32::from(stats.assists);
        if is_rated(stats.rating) {
            line.rated_appearances += 1;
            line.rating_sum += f64::from(stats.rating);
        }
    }
    true
}
