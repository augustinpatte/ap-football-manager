//! The season's leaders, read from the club-season ledger and nothing else.
//!
//! Each line counts what a player did for *this club* in the competitive matches the ledger saw:
//! never his personal season counters, which follow him from club to club and are reset at the
//! rollover. A player who has since left or retired is still a leader of the season he played.

use domain::season_review::{ClubSeasonLedger, LedgerLine, PlayerLine};

/// A season average counts for the "best rated" line only from this many rated matches, or this
/// share of the club's matches, whichever is more: a few brilliant matches are not a season.
const BEST_RATED_MIN_MATCHES: u32 = 5;
const BEST_RATED_MIN_SHARE: f64 = 0.4;

pub(super) struct Leaders {
    pub top_scorer: Option<PlayerLine>,
    pub assist_leader: Option<PlayerLine>,
    pub best_rated: Option<PlayerLine>,
}

fn line_of(line: &LedgerLine, value: f64, appearances: u32) -> PlayerLine {
    PlayerLine {
        player_id: line.player_id.clone(),
        name: line.name.clone(),
        value,
        appearances,
    }
}

/// The player with the most `of`, ties to the fewer appearances and then the id, so the answer is
/// the same however the ledger is ordered.
fn leader(ledger: &ClubSeasonLedger, of: impl Fn(&LedgerLine) -> u32) -> Option<PlayerLine> {
    ledger
        .players
        .iter()
        .filter(|l| of(l) >= 1)
        .max_by(|a, b| {
            of(a)
                .cmp(&of(b))
                .then_with(|| b.appearances.cmp(&a.appearances))
                .then_with(|| b.player_id.cmp(&a.player_id))
        })
        .map(|l| line_of(l, f64::from(of(l)), l.appearances))
}

/// The best average over the matches the player was rated in, from the floor of rated matches the
/// club's matches set. Ties go to the lower id.
fn best_rated(ledger: &ClubSeasonLedger) -> Option<PlayerLine> {
    let floor = BEST_RATED_MIN_MATCHES
        .max((BEST_RATED_MIN_SHARE * f64::from(ledger.matches)).ceil() as u32);
    let average = |l: &LedgerLine| l.rating_sum / f64::from(l.rated_appearances);
    ledger
        .players
        .iter()
        .filter(|l| l.rated_appearances >= floor)
        .max_by(|a, b| {
            average(a)
                .total_cmp(&average(b))
                .then_with(|| b.player_id.cmp(&a.player_id))
        })
        .map(|l| line_of(l, average(l), l.rated_appearances))
}

pub(super) fn from_ledger(ledger: &ClubSeasonLedger) -> Leaders {
    Leaders {
        top_scorer: leader(ledger, |l| l.goals),
        assist_leader: leader(ledger, |l| l.assists),
        best_rated: best_rated(ledger),
    }
}
