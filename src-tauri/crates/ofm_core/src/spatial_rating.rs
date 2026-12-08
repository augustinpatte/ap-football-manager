//! Marks out of ten for a match M12 played, from what M12 recorded of each player.
//!
//! M12 sends no rating of its own (its `rating` is always 0.0) and records no per-player passes or
//! tackles: its player statistics carry minutes, goals, assists and shots, and its timeline carries
//! each shot's outcome, interceptions, fouls, cards, substitutions and goals. A rating therefore
//! reads only those. It does not invent the passing and tackling the other engine's rating weighs;
//! a group's level correction keeps the four groups' means level where the recorded work differs.

use std::collections::{HashMap, HashSet};

use engine::PlayerMatchStats;
use engine::Position;
use engine::rating::{
    ASSIST_BONUS, BASE_RATING, DEFENDER_CLEAN_SHEET_BONUS, FOUL_PENALTY, GOAL_BONUS,
    GOALKEEPER_CLEAN_SHEET_BONUS, MAX_RATING, MIN_CLEAN_SHEET_MINUTES, MIN_RATED_MINUTES,
    MIN_RATING, RED_PENALTY, RESULT_EDGE, SHOT_OFF_TARGET_PENALTY, SHOT_ON_TARGET_BONUS,
    WON_BALL_BONUS, YELLOW_PENALTY,
};

use crate::spatial_match_projection::{
    ProjectionContext, SpatialCard, SpatialEventKind, SpatialMatchResult, SpatialShotOutcome,
    SpatialSide,
};

// What only M12's timeline gives a mark, and so the five-zone scale does not have.
const OWN_GOAL_PENALTY: f32 = 0.8;
const SAVE_BONUS: f32 = 0.2;
const GOALKEEPER_CONCEDED_PENALTY: f32 = 0.2;
const DEFENDER_CONCEDED_PENALTY: f32 = 0.10;

/// Writes into each player's statistics what M12's timeline records and its statistics leave at
/// zero: the shots on target and the interceptions he made. A count M12 did supply is kept.
pub(crate) fn record_timeline_work(
    stats: &mut HashMap<String, PlayerMatchStats>,
    input: &SpatialMatchResult,
) {
    for event in &input.events {
        match &event.kind {
            SpatialEventKind::Shot {
                player_id,
                outcome: SpatialShotOutcome::Saved | SpatialShotOutcome::Goal,
            } => {
                if let Some(entry) = stats.get_mut(player_id) {
                    entry.shots_on_target = entry.shots_on_target.saturating_add(1);
                }
            }
            SpatialEventKind::Interception { player_id } => {
                if let Some(entry) = stats.get_mut(player_id)
                    && input.player_stats.iter().all(|s| s.interceptions == 0)
                {
                    entry.interceptions = entry.interceptions.saturating_add(1);
                }
            }
            _ => {}
        }
    }
}

/// When a player was on the pitch, in the match's own milliseconds: from kick-off or the
/// substitution that brought him on, until the one that took him off or his dismissal.
#[derive(Clone, Copy)]
struct Presence {
    from_ms: u32,
    until_ms: u32,
}

impl Presence {
    fn covers(self, t_ms: u32) -> bool {
        (self.from_ms..self.until_ms).contains(&t_ms)
    }
}

/// What a player did that only the timeline records. Everything his statistics already hold
/// (goals, assists, shots on target, interceptions, fouls, cards) is read from them, once.
#[derive(Default)]
struct Recorded {
    own_goals: u8,
    shots_off_target: u8,
    saves: u8,
    goals_conceded_on_pitch: u8,
}

/// Every rated player's mark; a player below [`MIN_RATED_MINUTES`], or of a position the caller
/// could not name, is left out, so his rating stays the unrated `0.0`.
pub(crate) fn rate_match(
    input: &SpatialMatchResult,
    context: &ProjectionContext,
    stats: &HashMap<String, PlayerMatchStats>,
) -> HashMap<String, f32> {
    let presence = presences(input, stats);
    let side_of = |id: &str| {
        if context.home_player_ids.iter().any(|p| p == id) {
            Some(SpatialSide::Home)
        } else if context.away_player_ids.iter().any(|p| p == id) {
            Some(SpatialSide::Away)
        } else {
            None
        }
    };
    let recorded = read_timeline(input, context, &presence, &side_of);
    stats
        .iter()
        .filter(|(_, own)| own.minutes_played >= MIN_RATED_MINUTES)
        .filter_map(|(id, own)| {
            let position = *context.positions.get(id)?;
            let side = side_of(id)?;
            let result = result_edge(input, side);
            let seen = recorded.get(id.as_str());
            Some((id.clone(), rate(own, seen, position, result)))
        })
        .collect()
}

/// Who was on the pitch, and when. M12 lists every squad member in its statistics, an unused
/// substitute at zero minutes included, so "listed" is not "was on the pitch": only a player with
/// minutes, or one a substitution names as coming on (a substitute who came on in the last seconds
/// has no whole minute yet), has a presence at all. Otherwise a reserve goalkeeper would be the
/// keeper "on the pitch" for every save of the match.
fn presences<'a>(
    input: &'a SpatialMatchResult,
    stats: &'a HashMap<String, PlayerMatchStats>,
) -> HashMap<&'a str, Presence> {
    let came_on: HashSet<&str> = input
        .events
        .iter()
        .filter_map(|event| match &event.kind {
            SpatialEventKind::Substitution { player_on_id, .. } => Some(player_on_id.as_str()),
            _ => None,
        })
        .collect();
    let mut presence: HashMap<&str, Presence> = stats
        .iter()
        .filter(|(id, own)| own.minutes_played > 0 || came_on.contains(id.as_str()))
        .map(|(id, _)| {
            (
                id.as_str(),
                Presence {
                    from_ms: 0,
                    until_ms: u32::MAX,
                },
            )
        })
        .collect();
    for event in &input.events {
        match &event.kind {
            SpatialEventKind::Substitution {
                player_off_id,
                player_on_id,
            } => {
                if let Some(off) = presence.get_mut(player_off_id.as_str()) {
                    off.until_ms = off.until_ms.min(event.t_ms);
                }
                if let Some(on) = presence.get_mut(player_on_id.as_str()) {
                    on.from_ms = on.from_ms.max(event.t_ms);
                }
            }
            SpatialEventKind::Card {
                player_id,
                card: SpatialCard::Red | SpatialCard::SecondYellow,
            } => {
                if let Some(off) = presence.get_mut(player_id.as_str()) {
                    off.until_ms = off.until_ms.min(event.t_ms);
                }
            }
            _ => {}
        }
    }
    presence
}

fn read_timeline<'a>(
    input: &'a SpatialMatchResult,
    context: &ProjectionContext,
    presence: &HashMap<&'a str, Presence>,
    side_of: &impl Fn(&str) -> Option<SpatialSide>,
) -> HashMap<&'a str, Recorded> {
    let mut recorded: HashMap<&str, Recorded> = HashMap::new();
    for event in &input.events {
        match &event.kind {
            SpatialEventKind::Goal {
                scorer_id,
                own_goal,
                ..
            } => {
                if *own_goal {
                    recorded.entry(scorer_id.as_str()).or_default().own_goals += 1;
                }
                let conceding = other(event.side);
                for (id, span) in presence {
                    if side_of(id) == Some(conceding) && span.covers(event.t_ms) {
                        recorded.entry(id).or_default().goals_conceded_on_pitch += 1;
                    }
                }
            }
            SpatialEventKind::Shot { player_id, outcome } => {
                let shooter = recorded.entry(player_id.as_str()).or_default();
                if *outcome == SpatialShotOutcome::OffTarget {
                    shooter.shots_off_target += 1;
                }
                if *outcome == SpatialShotOutcome::Saved {
                    // the keeper who made the save is the one in goal for the other side just then
                    // Two keepers can only overlap if a record is inconsistent; the lower id is
                    // then credited, so the mark never depends on map iteration order.
                    let keeper = presence
                        .iter()
                        .filter(|(id, span)| {
                            side_of(id) == Some(other(event.side))
                                && span.covers(event.t_ms)
                                && context.positions.get(**id) == Some(&Position::Goalkeeper)
                        })
                        .map(|(id, _)| *id)
                        .min();
                    if let Some(id) = keeper {
                        recorded.entry(id).or_default().saves += 1;
                    }
                }
            }
            _ => {}
        }
    }
    recorded
}

fn other(side: SpatialSide) -> SpatialSide {
    match side {
        SpatialSide::Home => SpatialSide::Away,
        SpatialSide::Away => SpatialSide::Home,
    }
}

fn result_edge(input: &SpatialMatchResult, side: SpatialSide) -> f32 {
    let (own, against) = match side {
        SpatialSide::Home => (input.score.home, input.score.away),
        SpatialSide::Away => (input.score.away, input.score.home),
    };
    match own.cmp(&against) {
        std::cmp::Ordering::Greater => RESULT_EDGE,
        std::cmp::Ordering::Less => -RESULT_EDGE,
        std::cmp::Ordering::Equal => 0.0,
    }
}

fn rate(own: &PlayerMatchStats, seen: Option<&Recorded>, position: Position, result: f32) -> f32 {
    let none = Recorded::default();
    let seen = seen.unwrap_or(&none);
    let share = (f32::from(own.minutes_played) / 90.0).clamp(0.15, 1.2);
    // A second yellow is a caution and a dismissal in the statistics; it costs the dismissal only.
    let cards = if own.red_cards > 0 {
        RED_PENALTY
    } else {
        f32::from(own.yellow_cards) * YELLOW_PENALTY
    };
    let decisive = f32::from(own.goals) * GOAL_BONUS + f32::from(own.assists) * ASSIST_BONUS
        - f32::from(seen.own_goals) * OWN_GOAL_PENALTY
        - cards
        + back_line_credit(own, seen, position);
    let work = f32::from(own.shots_on_target) * SHOT_ON_TARGET_BONUS
        - f32::from(seen.shots_off_target) * SHOT_OFF_TARGET_PENALTY
        + f32::from(own.interceptions) * WON_BALL_BONUS
        + f32::from(seen.saves) * SAVE_BONUS
        - f32::from(own.fouls_committed) * FOUL_PENALTY
        + group_level_correction(position);
    (BASE_RATING + work * share.min(1.0) + decisive + result * share).clamp(MIN_RATING, MAX_RATING)
}

/// What conceding and keeping a clean sheet do to the players who stand in front of the goal.
fn back_line_credit(own: &PlayerMatchStats, seen: &Recorded, position: Position) -> f32 {
    let conceded = f32::from(seen.goals_conceded_on_pitch);
    let clean = seen.goals_conceded_on_pitch == 0 && own.minutes_played >= MIN_CLEAN_SHEET_MINUTES;
    match position {
        Position::Goalkeeper => {
            -conceded * GOALKEEPER_CONCEDED_PENALTY
                + if clean {
                    GOALKEEPER_CLEAN_SHEET_BONUS
                } else {
                    0.0
                }
        }
        Position::Defender => {
            -conceded * DEFENDER_CONCEDED_PENALTY
                + if clean {
                    DEFENDER_CLEAN_SHEET_BONUS
                } else {
                    0.0
                }
        }
        Position::Midfielder | Position::Forward => 0.0,
    }
}

/// What a group's mark is moved by so that the groups average alike over many matches: 6.2 for
/// the outfield and 6.6 for goalkeepers, whose saves and clean sheets are the one kind of work
/// M12 records in full and so the one a reader can see.
/// M12 records a keeper's saves and a forward's shots but no passing and no tackling, so without
/// it a defender averages most of a point below a goalkeeper for doing his job. Measured with the
/// `m12_rating_distribution_probe` probe (60 matches between LaLiga clubs); re-measure when M12's event mix
/// changes.
fn group_level_correction(position: Position) -> f32 {
    match position {
        Position::Goalkeeper => -0.56,
        Position::Defender => 0.33,
        Position::Midfielder => 0.10,
        Position::Forward => -0.27,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spatial_match_projection::{
        SpatialEndStatus, SpatialEvent, SpatialPlayerStats, SpatialScore, SpatialTeamStats,
    };

    fn context() -> ProjectionContext {
        let ids = |side: &str| (1..=3).map(|n| format!("{side}{n}")).collect::<Vec<_>>();
        let mut positions = HashMap::new();
        for side in ["h", "a"] {
            positions.insert(format!("{side}1"), Position::Goalkeeper);
            positions.insert(format!("{side}2"), Position::Defender);
            positions.insert(format!("{side}3"), Position::Forward);
        }
        positions.insert("h4".into(), Position::Midfielder);
        positions.insert("a4".into(), Position::Midfielder);
        positions.insert("h5".into(), Position::Defender);
        positions.insert("a5".into(), Position::Defender);
        ProjectionContext {
            match_id: "m".into(),
            home_team_id: "H".into(),
            away_team_id: "A".into(),
            home_player_ids: [ids("h"), vec!["h4".into(), "h5".into()]].concat(),
            away_player_ids: [ids("a"), vec!["a4".into(), "a5".into()]].concat(),
            positions,
        }
    }

    fn played(id: &str, minutes: u8) -> SpatialPlayerStats {
        SpatialPlayerStats {
            player_id: id.into(),
            minutes_played: minutes,
            goals: 0,
            assists: 0,
            shots: 0,
            passes_attempted: 0,
            passes_completed: 0,
            tackles_won: 0,
            interceptions: 0,
            rating: 0.0,
        }
    }

    fn at(t_ms: u32, side: SpatialSide, kind: SpatialEventKind) -> SpatialEvent {
        SpatialEvent { t_ms, side, kind }
    }

    fn goal(t_ms: u32, side: SpatialSide, scorer: &str, assist: Option<&str>) -> SpatialEvent {
        at(
            t_ms,
            side,
            SpatialEventKind::Goal {
                scorer_id: scorer.into(),
                assist_id: assist.map(Into::into),
                own_goal: false,
            },
        )
    }

    fn save(t_ms: u32, shooting_side: SpatialSide, shooter: &str) -> SpatialEvent {
        at(
            t_ms,
            shooting_side,
            SpatialEventKind::Shot {
                player_id: shooter.into(),
                outcome: SpatialShotOutcome::Saved,
            },
        )
    }

    /// A match where every listed id played the full 90 minutes unless `minutes` says otherwise.
    fn result(
        score: (u8, u8),
        events: Vec<SpatialEvent>,
        minutes: &[(&str, u8)],
    ) -> SpatialMatchResult {
        let mut stats: Vec<SpatialPlayerStats> = ["h1", "h2", "h3", "h4", "a1", "a2", "a3", "a4"]
            .iter()
            .map(|id| played(id, 90))
            .chain([played("h5", 0), played("a5", 0)])
            .collect();
        for (id, m) in minutes {
            if let Some(stat) = stats.iter_mut().find(|s| s.player_id == *id) {
                stat.minutes_played = *m;
            }
        }
        for event in &events {
            if let SpatialEventKind::Goal {
                scorer_id,
                assist_id,
                own_goal: false,
            } = &event.kind
            {
                for stat in &mut stats {
                    if stat.player_id == *scorer_id {
                        stat.goals += 1;
                    }
                    if Some(&stat.player_id) == assist_id.as_ref() {
                        stat.assists += 1;
                    }
                }
            }
        }
        SpatialMatchResult {
            schema_version: 1,
            match_id: "m".into(),
            home_team_id: "H".into(),
            away_team_id: "A".into(),
            score: SpatialScore {
                home: score.0,
                away: score.1,
            },
            end_status: SpatialEndStatus::RegulationComplete,
            events,
            home_stats: SpatialTeamStats::default(),
            away_stats: SpatialTeamStats::default(),
            player_stats: stats,
        }
    }

    /// The statistics `project` hands the rating: M12's own, the timeline's shots on target and
    /// interceptions, and the fouls and cards `record_discipline` writes from the timeline.
    fn stats_of(input: &SpatialMatchResult) -> HashMap<String, PlayerMatchStats> {
        let mut stats: HashMap<String, PlayerMatchStats> = input
            .player_stats
            .iter()
            .map(|s| {
                (
                    s.player_id.clone(),
                    PlayerMatchStats {
                        minutes_played: s.minutes_played,
                        goals: s.goals,
                        assists: s.assists,
                        shots: s.shots,
                        ..PlayerMatchStats::default()
                    },
                )
            })
            .collect();
        record_timeline_work(&mut stats, input);
        for event in &input.events {
            match &event.kind {
                SpatialEventKind::Foul { player_id } => {
                    if let Some(entry) = stats.get_mut(player_id) {
                        entry.fouls_committed += 1;
                    }
                }
                SpatialEventKind::Card { player_id, card } => {
                    if let Some(entry) = stats.get_mut(player_id) {
                        match card {
                            SpatialCard::Yellow => entry.yellow_cards += 1,
                            SpatialCard::SecondYellow => {
                                entry.yellow_cards += 1;
                                entry.red_cards += 1;
                            }
                            SpatialCard::Red => entry.red_cards += 1,
                        }
                    }
                }
                _ => {}
            }
        }
        stats
    }

    fn marks(input: &SpatialMatchResult) -> HashMap<String, f32> {
        rate_match(input, &context(), &stats_of(input))
    }

    /// Given a player on the pitch for fewer minutes than the threshold, When rated, Then he has no
    /// mark at all, however much he did.
    #[test]
    fn a_brief_cameo_stays_unrated() {
        let input = result(
            (1, 0),
            vec![goal(1_000, SpatialSide::Home, "h3", None)],
            &[("h3", MIN_RATED_MINUTES - 1)],
        );
        assert!(!marks(&input).contains_key("h3"));
        assert!(marks(&input).contains_key("h4"));
    }

    /// Given the same 1-0 win, When one forward scores it, sets it up, or does neither, Then his mark
    /// is highest for the goal, lower for the assist, and lowest for neither.
    #[test]
    fn a_goal_is_worth_more_than_an_assist_and_both_more_than_nothing() {
        let scored = marks(&result(
            (1, 0),
            vec![goal(1_000, SpatialSide::Home, "h3", None)],
            &[],
        ));
        let assisted = marks(&result(
            (1, 0),
            vec![goal(1_000, SpatialSide::Home, "h4", Some("h3"))],
            &[],
        ));
        let neither = marks(&result(
            (1, 0),
            vec![goal(1_000, SpatialSide::Home, "h4", None)],
            &[],
        ));
        assert!(
            scored["h3"] > assisted["h3"] + 0.05,
            "{scored:?} {assisted:?}"
        );
        assert!(
            assisted["h3"] > neither["h3"] + 0.3,
            "{assisted:?} {neither:?}"
        );
    }

    /// Given a goalkeeper who makes twelve saves in a 0-2 defeat, When rated, Then his mark is good
    /// (at least 7.0) although his team lost, and he is the best-rated player of his side.
    #[test]
    fn a_busy_keeper_on_the_losing_side_can_earn_a_good_mark() {
        let mut events: Vec<SpatialEvent> = (0..12)
            .map(|n| save(10_000 + n * 1_000, SpatialSide::Away, "a3"))
            .collect();
        events.push(goal(900_000, SpatialSide::Away, "a3", None));
        events.push(goal(950_000, SpatialSide::Away, "a4", None));
        let input = result((0, 2), events, &[]);
        let m = marks(&input);
        // the saves are the home keeper's: the shooting side is the away side
        assert!(m["h1"] >= 7.0, "{m:?}");
        assert!(
            ["h2", "h3", "h4"].iter().all(|id| m["h1"] > m[*id]),
            "{m:?}"
        );
    }

    /// Given a winning side, When one of its defenders is booked and fouls repeatedly, Then he is
    /// rated below the beaten side's keeper, who made ten saves: a result does not lift every
    /// winner above every loser.
    #[test]
    fn not_every_winner_outrates_every_loser() {
        let mut events = vec![goal(1_000, SpatialSide::Home, "h3", None)];
        for n in 0..6 {
            events.push(at(
                20_000 + n,
                SpatialSide::Home,
                SpatialEventKind::Foul {
                    player_id: "h2".into(),
                },
            ));
        }
        for n in 0..10 {
            events.push(save(30_000 + n, SpatialSide::Home, "h3"));
        }
        events.push(at(
            40_000,
            SpatialSide::Home,
            SpatialEventKind::Card {
                player_id: "h2".into(),
                card: SpatialCard::Yellow,
            },
        ));
        let input = result((1, 0), events, &[]);
        let m = marks(&input);
        assert!(m["a1"] > m["h2"], "{m:?}");
    }

    /// Given a goalless draw, When rated, Then the keeper and the defender are credited for the clean
    /// sheet, a midfielder is not, and a defender who left before the hour is not either.
    #[test]
    fn a_clean_sheet_belongs_to_the_back_line_that_was_there_for_most_of_it() {
        let m = marks(&result((0, 0), vec![], &[]));
        let early_exit = marks(&result((0, 0), vec![], &[("h2", 45)]));
        assert!(m["h1"] > 6.0, "{m:?}");
        assert!(m["h2"] > m["h4"] + 0.4, "{m:?}");
        assert!((m["h4"] - 6.1).abs() < 0.05, "{m:?}");
        assert!(early_exit["h2"] < m["h2"] - 0.3, "{early_exit:?} {m:?}");
    }

    /// Given a goal conceded before a substitute defender came on, When rated, Then it is not
    /// counted against him; the same goal after he came on is.
    #[test]
    fn a_goal_conceded_before_a_substitute_came_on_is_not_his() {
        let swap = at(
            3_000_000,
            SpatialSide::Home,
            SpatialEventKind::Substitution {
                player_off_id: "h2".into(),
                player_on_id: "h5".into(),
            },
        );
        let minutes = [("h2", 50), ("h5", 40)];
        let before = marks(&result(
            (0, 1),
            vec![goal(10_000, SpatialSide::Away, "a3", None), swap.clone()],
            &minutes,
        ));
        let after = marks(&result(
            (0, 1),
            vec![swap, goal(4_000_000, SpatialSide::Away, "a3", None)],
            &minutes,
        ));
        assert!(before["h5"] > after["h5"] + 0.05, "{before:?} {after:?}");
        assert!(before["h2"] < after["h2"] - 0.05, "{before:?} {after:?}");
    }

    /// The ten-a-side test context plus an unused reserve keeper (`h6`, `a6`) on each bench.
    fn context_with_reserve_keepers() -> ProjectionContext {
        let mut context = context();
        for (side, ids) in [
            ("h", &mut context.home_player_ids),
            ("a", &mut context.away_player_ids),
        ] {
            ids.push(format!("{side}6"));
        }
        context.positions.insert("h6".into(), Position::Goalkeeper);
        context.positions.insert("a6".into(), Position::Goalkeeper);
        context
    }

    /// `result` with the two unused reserve keepers on the pitch list at zero minutes, as M12
    /// lists every squad member whether or not he played.
    fn result_with_reserve_keepers(
        score: (u8, u8),
        events: Vec<SpatialEvent>,
        minutes: &[(&str, u8)],
    ) -> SpatialMatchResult {
        let mut input = result(score, events, minutes);
        input.player_stats.push(played("h6", 0));
        input.player_stats.push(played("a6", 0));
        input
    }

    fn saves_credited(input: &SpatialMatchResult, keeper: &str) -> u8 {
        let stats = stats_of(input);
        let presence = presences(input, &stats);
        let context = context_with_reserve_keepers();
        let side_of = |id: &str| {
            if context.home_player_ids.iter().any(|p| p == id) {
                Some(SpatialSide::Home)
            } else if context.away_player_ids.iter().any(|p| p == id) {
                Some(SpatialSide::Away)
            } else {
                None
            }
        };
        read_timeline(input, &context, &presence, &side_of)
            .get(keeper)
            .map_or(0, |recorded| recorded.saves)
    }

    /// Given a starting keeper and an unused reserve keeper on the same bench, and away shots saved
    /// When the timeline is read (the presence map is a HashMap, so each call may iterate it in a
    ///   different order)
    /// Then every save is the starter's and the reserve is credited with none, on every call.
    #[test]
    fn an_unused_reserve_keeper_is_never_credited_with_a_save() {
        let events: Vec<SpatialEvent> = (0..4)
            .map(|n| save(10_000 + n * 1_000, SpatialSide::Away, "a3"))
            .collect();
        let input = result_with_reserve_keepers((0, 0), events, &[]);
        for _ in 0..64 {
            assert_eq!(saves_credited(&input, "h6"), 0, "the reserve made no save");
            assert_eq!(saves_credited(&input, "h1"), 4, "the starter made them all");
        }
    }

    /// Given a keeper substituted at minute 60 for the reserve keeper, with one save before and one
    ///   after, and a save at the very millisecond of the change
    /// When the timeline is read
    /// Then the starter keeps the first, the reserve takes the second and the one at the change.
    #[test]
    fn a_goalkeeper_substitution_moves_the_saves_to_the_keeper_on_the_pitch() {
        let swap_at = 3_600_000;
        let events = vec![
            save(1_000_000, SpatialSide::Away, "a3"),
            at(
                swap_at,
                SpatialSide::Home,
                SpatialEventKind::Substitution {
                    player_off_id: "h1".into(),
                    player_on_id: "h6".into(),
                },
            ),
            save(swap_at, SpatialSide::Away, "a3"),
            save(4_500_000, SpatialSide::Away, "a3"),
        ];
        let input = result_with_reserve_keepers((0, 0), events, &[("h1", 60), ("h6", 30)]);
        assert_eq!(saves_credited(&input, "h1"), 1);
        assert_eq!(saves_credited(&input, "h6"), 2);
    }

    /// Given a reserve keeper who came on in the last seconds and so has zero whole minutes
    /// When the timeline is read
    /// Then he is still the keeper from the substitution on: his entry is recorded by the event, not
    ///   by his minutes (he stays unrated, below the playing-time threshold).
    #[test]
    fn a_keeper_who_came_on_for_seconds_still_owns_the_saves_after_the_change() {
        let swap_at = 5_399_000;
        let events = vec![
            at(
                swap_at,
                SpatialSide::Home,
                SpatialEventKind::Substitution {
                    player_off_id: "h1".into(),
                    player_on_id: "h6".into(),
                },
            ),
            save(5_399_500, SpatialSide::Away, "a3"),
        ];
        let input = result_with_reserve_keepers((0, 0), events, &[("h1", 89), ("h6", 0)]);
        assert_eq!(saves_credited(&input, "h6"), 1);
        assert_eq!(saves_credited(&input, "h1"), 0);
    }

    /// Given an inconsistent record in which two keepers of a side are both on the pitch (no
    ///   substitution between them) and the side's shots are saved
    /// When the timeline is read many times (the presence map is a HashMap)
    /// Then the lower id is credited every time: the mark never depends on iteration order.
    #[test]
    fn two_keepers_on_the_pitch_at_once_are_resolved_by_id_not_by_map_order() {
        let events: Vec<SpatialEvent> = (0..3)
            .map(|n| save(10_000 + n * 1_000, SpatialSide::Away, "a3"))
            .collect();
        let input = result_with_reserve_keepers((0, 0), events, &[("h6", 30)]);
        for _ in 0..64 {
            assert_eq!(saves_credited(&input, "h1"), 3, "the lower id takes them");
            assert_eq!(saves_credited(&input, "h6"), 0);
        }
    }

    /// Given a keeper sent off with no keeper substitution, and a save afterwards
    /// When the timeline is read
    /// Then nobody is credited: the unused reserve keeper is not the one in goal.
    #[test]
    fn a_save_after_the_keeper_is_sent_off_without_a_keeper_on_is_nobodys() {
        let events = vec![
            at(
                600_000,
                SpatialSide::Home,
                SpatialEventKind::Card {
                    player_id: "h1".into(),
                    card: SpatialCard::Red,
                },
            ),
            save(700_000, SpatialSide::Away, "a3"),
        ];
        let input = result_with_reserve_keepers((0, 0), events, &[("h1", 10)]);
        for _ in 0..64 {
            assert_eq!(saves_credited(&input, "h6"), 0);
            assert_eq!(saves_credited(&input, "h1"), 0);
        }
    }

    fn sent_off_keeper(card: SpatialCard, goals_after: u32) -> f32 {
        let mut events = vec![at(
            600_000,
            SpatialSide::Home,
            SpatialEventKind::Card {
                player_id: "h1".into(),
                card,
            },
        )];
        for n in 0..goals_after {
            events.push(goal(2_000_000 + n, SpatialSide::Away, "a3", None));
        }
        marks(&result((0, goals_after as u8), events, &[("h1", 10)]))["h1"]
    }

    /// Given a goalkeeper sent off (straight red, or a second yellow) after ten minutes
    /// When three goals follow
    /// Then none is charged to him: his mark differs from the same dismissal in a goalless match
    ///   only by the defeat's share of his ten minutes (0.3 x 0.15), not by three conceded goals (0.6).
    #[test]
    fn goals_after_a_dismissal_are_not_charged_to_the_dismissed_player() {
        for card in [SpatialCard::Red, SpatialCard::SecondYellow] {
            let after_three = sent_off_keeper(card, 3);
            let goalless = sent_off_keeper(card, 0);
            let defeat_share = RESULT_EDGE * 0.15;
            assert!(
                (goalless - defeat_share - after_three).abs() < 0.01,
                "{card:?}: {after_three} against {goalless}"
            );
        }
    }

    /// A quiet full match of the home midfielder `h4`, and the same match with `extra` events: the
    /// difference between his two marks.
    fn h4_delta(extra: Vec<SpatialEvent>, score: (u8, u8)) -> f32 {
        let quiet = marks(&result(score, vec![], &[]))["h4"];
        marks(&result(score, extra, &[]))["h4"] - quiet
    }

    fn by_h4(kind: SpatialEventKind) -> Vec<SpatialEvent> {
        vec![at(1_000, SpatialSide::Home, kind)]
    }

    /// Given the same goalless match
    /// When the home midfielder commits a foul, is booked, is sent off on a second yellow, puts a
    ///   shot on target, misses the target, or makes an interception
    /// Then his mark moves by exactly that event's weight on the shared scale.
    #[test]
    fn each_recorded_event_moves_the_mark_by_its_own_weight() {
        let cases: [(SpatialEventKind, f32); 6] = [
            (
                SpatialEventKind::Foul {
                    player_id: "h4".into(),
                },
                -FOUL_PENALTY,
            ),
            (
                SpatialEventKind::Card {
                    player_id: "h4".into(),
                    card: SpatialCard::Yellow,
                },
                -YELLOW_PENALTY,
            ),
            (
                SpatialEventKind::Card {
                    player_id: "h4".into(),
                    card: SpatialCard::SecondYellow,
                },
                -RED_PENALTY,
            ),
            (
                SpatialEventKind::Shot {
                    player_id: "h4".into(),
                    outcome: SpatialShotOutcome::Saved,
                },
                SHOT_ON_TARGET_BONUS,
            ),
            (
                SpatialEventKind::Shot {
                    player_id: "h4".into(),
                    outcome: SpatialShotOutcome::OffTarget,
                },
                -SHOT_OFF_TARGET_PENALTY,
            ),
            (
                SpatialEventKind::Interception {
                    player_id: "h4".into(),
                },
                WON_BALL_BONUS,
            ),
        ];
        for (kind, weight) in cases {
            let delta = h4_delta(by_h4(kind.clone()), (0, 0));
            assert!(
                (delta - weight).abs() < 0.001,
                "{kind:?}: {delta} against {weight}"
            );
        }
    }

    /// Given a 0-1 defeat
    /// When the goal is the home midfielder's own goal instead of an away forward's
    /// Then his mark is lower by the own-goal penalty.
    #[test]
    fn an_own_goal_costs_its_scorer() {
        let own_goal = vec![at(
            1_000,
            SpatialSide::Away,
            SpatialEventKind::Goal {
                scorer_id: "h4".into(),
                assist_id: None,
                own_goal: true,
            },
        )];
        let theirs = marks(&result(
            (0, 1),
            vec![goal(1_000, SpatialSide::Away, "a3", None)],
            &[],
        ))["h4"];
        let his = marks(&result((0, 1), own_goal, &[]))["h4"];
        assert!(
            (theirs - his - OWN_GOAL_PENALTY).abs() < 0.001,
            "{theirs} {his}"
        );
    }

    /// Given a goalless match in which nobody did anything recorded
    /// When rated
    /// Then each group sits at the base moved by its measured level correction (a keeper and a
    ///   defender also keep a clean sheet): the corrections are wired, not only declared.
    #[test]
    fn a_quiet_match_shows_each_groups_level_correction() {
        let m = marks(&result((0, 0), vec![], &[]));
        let expect = [
            ("h1", BASE_RATING + GOALKEEPER_CLEAN_SHEET_BONUS - 0.56),
            ("h2", BASE_RATING + DEFENDER_CLEAN_SHEET_BONUS + 0.33),
            ("h4", BASE_RATING + 0.10),
            ("h3", BASE_RATING - 0.27),
        ];
        for (id, mark) in expect {
            assert!(
                (m[id] - mark).abs() < 0.001,
                "{id}: {} against {mark}",
                m[id]
            );
        }
    }

    /// Given a player whose position nobody could name, When rated, Then he stays unrated: the
    /// position decides what his mark credits, and a guess would be a fabricated mark.
    #[test]
    fn a_player_of_unknown_position_stays_unrated() {
        let input = result((0, 0), vec![], &[]);
        let mut context = context();
        context.positions.remove("h4");
        let m = rate_match(&input, &context, &stats_of(&input));
        assert!(!m.contains_key("h4"));
        assert!(m.contains_key("h3"));
    }

    /// Given any match, When rated, Then every mark is on the 1-10 scale.
    #[test]
    fn marks_stay_on_the_scale() {
        let events = (0..30)
            .map(|n| goal(1_000 + n, SpatialSide::Away, "a3", None))
            .collect();
        let input = result((0, 30), events, &[]);
        for mark in marks(&input).values() {
            assert!((MIN_RATING..=MAX_RATING).contains(mark), "{mark}");
        }
    }
}
