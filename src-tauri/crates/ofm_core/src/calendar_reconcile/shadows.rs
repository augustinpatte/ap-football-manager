//! Shadow bookings: dates a club could still be drawn on in a knockout it is alive in.

use crate::calendar_booking::{Booking, Layer, Occupancy};
use crate::knockout_dates::knockout_round_date;
use chrono::{Days, NaiveDate};
use domain::league::{CompetitionFormat, League};
use domain::league_phase::LeaguePhaseState;
use std::collections::{BTreeSet, HashMap};

/// Clubs that can still play in `cup`: every entrant before a bracket exists, then the clubs of
/// the latest incomplete round and its byes. A group stage has no shadows until its bracket exists.
pub(super) fn alive_clubs(cup: &League) -> Vec<&str> {
    match cup
        .knockout_rounds
        .iter()
        .rev()
        .find(|round| !round.completed)
    {
        Some(round) => {
            let mut clubs: Vec<&str> = cup
                .fixtures
                .iter()
                .filter(|fixture| round.fixture_ids.contains(&fixture.id))
                .flat_map(|fixture| [fixture.home_team_id.as_str(), fixture.away_team_id.as_str()])
                .chain(round.bye_team_ids.iter().map(String::as_str))
                .collect();
            clubs.sort_unstable();
            clubs.dedup();
            clubs
        }
        None if cup.knockout_rounds.is_empty()
            && cup.rules.format == CompetitionFormat::Knockout =>
        {
            cup.participant_ids.iter().map(String::as_str).collect()
        }
        None => Vec::new(),
    }
}

static LEGACY_PREDICTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Measurement only: date the undrawn rounds of a cup by the rule before GAMEPLAY9 A4 (the previous
/// round's last day plus the gap, ignoring the cup's authored dates), so a study can set the
/// correction against the code it replaced in one binary. Never set in the game. Remove it, and the legacy branch in
/// `predicted_rounds`, once the next mission has no use for the comparison.
pub fn set_legacy_cup_prediction(on: bool) {
    LEGACY_PREDICTION.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn legacy_prediction() -> bool {
    LEGACY_PREDICTION.load(std::sync::atomic::Ordering::Relaxed)
}

/// One round of a cup that has not been drawn, as the draw will date it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PredictedRound {
    /// The first day its matches are played.
    pub first: NaiveDate,
    /// How many days they take (`knockout_matches_per_day` ties a day).
    pub span: u64,
}

/// The rounds `cup` has not seeded yet, predicted one after another from the latest settled date of
/// its current round, each dated by the rule the draw dates it by
/// ([`crate::schedule::round_start_after`]: the cup's gap after the round before and its authored
/// date for a round of that size) and then, as the sweep does to a drawn round, off the blackout and
/// the rest window of the other cups the same clubs play.
pub(super) fn predicted_rounds<'a>(
    cup: &'a League,
    settled: &HashMap<(&'a str, &'a str), NaiveDate>,
    blackout: &BTreeSet<NaiveDate>,
    other_cup_dates: &BTreeSet<NaiveDate>,
) -> Vec<PredictedRound> {
    let alive = alive_clubs(cup);
    let mut rounds = Vec::new();
    if alive.len() < 2 {
        return rounds;
    }
    let Some(mut previous_last) = cup
        .fixtures
        .iter()
        .filter_map(|fixture| {
            settled
                .get(&(cup.id.as_str(), fixture.id.as_str()))
                .copied()
        })
        .max()
        .or_else(|| NaiveDate::parse_from_str(&cup.fixtures.first()?.date, "%Y-%m-%d").ok())
    else {
        return rounds;
    };
    let per_day = cup.rules.knockout_matches_per_day.max(1) as usize;
    // Byes go straight into the next round: only the clubs that play halve.
    let mut byes = cup
        .knockout_rounds
        .iter()
        .rev()
        .find(|round| !round.completed)
        .map_or(0, |round| round.bye_team_ids.len());
    let mut remaining = alive.len();
    loop {
        remaining = remaining.saturating_sub(byes).div_ceil(2) + byes;
        byes = 0;
        if remaining < 2 {
            return rounds;
        }
        let ties = remaining / 2;
        let drawn_on = if legacy_prediction() {
            previous_last
        } else {
            crate::schedule::round_start_after(cup, previous_last, remaining)
        };
        let Some(first) = knockout_round_date(
            drawn_on,
            Some(previous_last),
            cup.rules.knockout_round_gap_days,
            blackout,
            other_cup_dates,
        ) else {
            return rounds;
        };
        let span = ties.div_ceil(per_day).max(1) as u64;
        rounds.push(PredictedRound { first, span });
        previous_last = first.checked_add_days(Days::new(span - 1)).unwrap_or(first);
    }
}

/// Books shadows for every round `cup` has not seeded yet, on the dates [`predicted_rounds`] gives.
pub(super) fn book_cup_shadows<'a>(
    occupancy: &mut Occupancy<'a>,
    cup: &'a League,
    settled: &HashMap<(&'a str, &'a str), NaiveDate>,
    blackout: &BTreeSet<NaiveDate>,
    other_cup_dates: &BTreeSet<NaiveDate>,
    layer: Layer,
) {
    let alive = alive_clubs(cup);
    for round in predicted_rounds(cup, settled, blackout, other_cup_dates) {
        for offset in 0..round.span {
            let Some(date) = round.first.checked_add_days(Days::new(offset)) else {
                continue;
            };
            for club in &alive {
                occupancy.book_shadow(
                    club,
                    Booking {
                        competition_id: &cup.id,
                        fixture_id: "",
                        layer,
                    },
                    date,
                );
            }
        }
    }
}

/// Clubs that can still play in the knockout rounds of a league-phase competition: before the
/// league phase has an outcome every participant, afterwards the clubs that went through, less the
/// losers of the ties already decided.
fn league_phase_alive<'a>(competition: &'a League, state: &'a LeaguePhaseState) -> Vec<&'a str> {
    let mut clubs: Vec<&str> = match &state.outcome {
        Some(outcome) => outcome
            .direct
            .iter()
            .chain(&outcome.playoff)
            .map(String::as_str)
            .collect(),
        None => competition
            .participant_ids
            .iter()
            .map(String::as_str)
            .collect(),
    };
    let losers: std::collections::HashSet<&str> = state
        .ties
        .iter()
        .filter_map(|tie| {
            let winner = tie.winner_id()?;
            Some(if tie.seeded_team_id == winner {
                tie.unseeded_team_id.as_str()
            } else {
                tie.seeded_team_id.as_str()
            })
        })
        .collect();
    clubs.retain(|club| !losers.contains(club));
    clubs
}

/// How many undrawn knockout rounds are reserved at a time: the next two. A club that has not
/// been knocked out is as likely as not to play the next round and far less likely the one after;
/// the semi-finals and the final concern four clubs and two, and holding their windows for every
/// club alive made the calendars of a league's European clubs impossible for weeks (measured in
/// CALENDAR8). Each draw reserves the following round for the clubs that are still in.
const WINDOW_STAGES_AHEAD: usize = 2;

/// Books the knockout windows of a league-phase competition whose ties are not drawn
/// yet. Their dates are not a secret: the edition's template names every round's window from the
/// day the edition opens, and a tie falls on one of them whoever is drawn. Without these a league
/// match postponed in January lands on a date a February draw then claims, is moved again, and
/// again after the next draw, each time to the earliest date free of what is known.
pub(super) fn book_league_phase_windows<'a>(
    occupancy: &mut Occupancy<'a>,
    competition: &'a League,
    today: NaiveDate,
    layer: Layer,
) {
    let (Some(rules), Some(state)) = (
        crate::league_phase::rules_of(competition),
        competition.league_phase.as_ref(),
    ) else {
        return;
    };
    let Ok(edition) = crate::league_phase::calendar::edition_dates(
        &rules.calendar,
        state.calendar_year,
        rules.matches_per_club(),
    ) else {
        return;
    };
    let alive = league_phase_alive(competition, state);
    for round in edition
        .knockout
        .iter()
        .filter(|round| !state.ties.iter().any(|tie| tie.stage == round.stage))
        .take(WINDOW_STAGES_AHEAD)
    {
        for date in round
            .first_leg
            .iter()
            .chain(&round.second_leg)
            .filter(|date| **date > today)
        {
            for club in &alive {
                let booking = Booking {
                    competition_id: &competition.id,
                    fixture_id: "",
                    layer,
                };
                occupancy.book_window(club, booking, *date);
            }
        }
    }
}
