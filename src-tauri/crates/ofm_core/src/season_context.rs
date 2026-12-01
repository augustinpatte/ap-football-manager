use crate::end_of_season::{is_league_complete, is_season_complete};
use crate::game::Game;
use chrono::NaiveDate;
use domain::league::League;
use domain::season::{SeasonContext, SeasonPhase, TransferWindowContext};

pub fn refresh_game_context(game: &mut Game) {
    pin_transfer_calendar(game);
    game.season_context = derive_season_context(game);
}

/// Fixes the world's transfer calendar the first time the user's league has a published season
/// start, and never touches it again: from then on no fixture, postponement, change of club or
/// reload can move a window.
fn pin_transfer_calendar(game: &mut Game) {
    if game.transfer_calendar_anchor.is_some() {
        return;
    }
    let anchor = game
        .league
        .as_ref()
        .and_then(|league| league_boundary_date(league, Boundary::Start));
    game.transfer_calendar_anchor = anchor.map(format_date);
}

pub fn derive_season_context(game: &Game) -> SeasonContext {
    let Some(league) = &game.league else {
        // No league to read a season from, but a career that already pinned its calendar still
        // has windows: they hang from the pinned date, not from the fixtures.
        return SeasonContext {
            transfer_window: window_context(game, None, game.clock.current_date.date_naive()),
            ..SeasonContext::default()
        };
    };

    let season_start = league_boundary_date(league, Boundary::Start);
    let season_end = league_boundary_date(league, Boundary::End);
    let current_date = game.clock.current_date.date_naive();

    let phase = if is_league_complete(league) {
        SeasonPhase::PostSeason
    } else if league_has_started(league) {
        SeasonPhase::InSeason
    } else {
        SeasonPhase::Preseason
    };

    let days_until_season_start = season_start.and_then(|start| {
        let days = (start - current_date).num_days();
        (days >= 0).then_some(days)
    });

    let transfer_window = window_context(game, season_start, current_date);

    SeasonContext {
        phase,
        season_start: season_start.map(format_date),
        season_end: season_end.map(format_date),
        days_until_season_start,
        transfer_window,
        season_complete: is_season_complete(game),
    }
}

#[derive(Copy, Clone)]
enum Boundary {
    Start,
    End,
}

fn league_boundary_date(league: &League, boundary: Boundary) -> Option<NaiveDate> {
    league
        .fixtures
        .iter()
        .filter(|fixture| fixture.counts_for_league_standings())
        .filter_map(|fixture| {
            let date = NaiveDate::parse_from_str(&fixture.date, "%Y-%m-%d").ok()?;
            // A season starts on the day its first match was *published* for. A postponement moves
            // a match, never the season: the transfer window, and every seasonal allowance read from
            // it (an AI club's academy reassignment, MARKET7.1), hang from this date, and a whole
            // opening round taken by an international window would otherwise slide them all.
            // `original_date` is kept from the first move, so this is stable however often the match
            // is moved again, and a save without the record reads as it always did.
            Some(match (&boundary, &fixture.postponement) {
                (Boundary::Start, Some(postponement)) => {
                    NaiveDate::parse_from_str(&postponement.original_date, "%Y-%m-%d")
                        .map_or(date, |original| original.min(date))
                }
                _ => date,
            })
        })
        .reduce(|left, right| match boundary {
            Boundary::Start => left.min(right),
            Boundary::End => left.max(right),
        })
}

fn league_has_started(league: &League) -> bool {
    league.standings.iter().any(|entry| entry.played > 0)
        || league.fixtures.iter().any(|fixture| {
            fixture.counts_for_league_standings()
                && fixture.status == domain::league::FixtureStatus::Completed
        })
}

/// The date the world's transfer calendar hangs from: the one the career already carries, else
/// the season start the user's league has published (an old save's first refresh, or a career
/// whose league has no fixtures yet, which then has no window at all).
fn calendar_anchor(game: &Game, season_start: Option<NaiveDate>) -> Option<NaiveDate> {
    game.transfer_calendar_anchor
        .as_deref()
        .and_then(|stored| NaiveDate::parse_from_str(stored, "%Y-%m-%d").ok())
        .or(season_start)
}

fn window_context(
    game: &Game,
    season_start: Option<NaiveDate>,
    current_date: NaiveDate,
) -> TransferWindowContext {
    calendar_anchor(game, season_start).map_or_else(TransferWindowContext::default, |anchor| {
        crate::transfer_windows::derive_window_context(anchor, current_date)
    })
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::{derive_season_context, refresh_game_context};
    use crate::clock::GameClock;
    use crate::game::Game;
    use chrono::{TimeZone, Utc};
    use domain::league::{
        Fixture, FixtureCompetition, FixtureStatus, League, MatchResult, StandingEntry,
    };
    use domain::manager::Manager;
    use domain::season::{SeasonPhase, TransferWindowStatus};
    use domain::team::Team;

    /// The dashboard decides whether to show the end-of-season screen, and it
    /// must agree with `advance_to_next_season`, which refuses to roll over
    /// unless `is_season_complete`. The screen used to be driven from the
    /// *first* competition in the list — in a generated world that is a foreign
    /// league on another calendar, so an English career whose season ended in
    /// April was told to wait for an Argentine Apertura that runs to October.
    /// The screen never appeared and the player could not continue.
    #[test]
    fn season_complete_reports_the_users_own_season_not_the_first_competition() {
        let mut ours = make_league(vec![
            make_fixture("f1", "2035-08-10", FixtureStatus::Completed, 1),
            make_fixture("f2", "2036-04-10", FixtureStatus::Completed, 2),
        ]);
        ours.id = "eng-d1".to_string();
        ours.participant_ids = vec!["team1".to_string(), "team2".to_string()];

        // A foreign league that sorts first and is still mid-season.
        let mut foreign = make_league(vec![
            make_fixture("g1", "2036-02-10", FixtureStatus::Completed, 1),
            make_fixture("g2", "2036-10-10", FixtureStatus::Scheduled, 2),
        ]);
        foreign.id = "ar-d1-apertura".to_string();
        foreign.country_id = Some("AR".to_string());
        foreign.participant_ids = vec!["team3".to_string(), "team4".to_string()];

        let mut game = make_game((2036, 4, 20), Some(ours.clone()));
        game.manager.hire("team1".to_string());
        ours.country_id = Some("ENG".to_string());
        game.competitions = vec![foreign, ours];

        let context = derive_season_context(&game);

        assert!(
            context.season_complete,
            "the user's own season is over, whatever the first competition is doing"
        );
        assert_eq!(context.phase, SeasonPhase::PostSeason);
    }

    fn make_team(id: &str, name: &str) -> Team {
        Team::new(
            id.to_string(),
            name.to_string(),
            name.to_string(),
            "England".to_string(),
            "Test City".to_string(),
            format!("{} Ground", name),
            20_000,
        )
    }

    fn make_fixture(id: &str, date: &str, status: FixtureStatus, matchday: u32) -> Fixture {
        Fixture {
            id: id.to_string(),
            matchday,
            date: date.to_string(),
            home_team_id: "team1".to_string(),
            away_team_id: "team2".to_string(),
            competition: FixtureCompetition::League,
            status: status.clone(),
            result: (status == FixtureStatus::Completed).then_some(MatchResult {
                home_goals: 1,
                away_goals: 0,
                home_scorers: vec![],
                away_scorers: vec![],
                report: None,
                home_penalties: None,
                away_penalties: None,
            }),
            ..Default::default()
        }
    }

    fn make_league(fixtures: Vec<Fixture>) -> League {
        League {
            id: "league1".to_string(),
            name: "Premier Division".to_string(),
            season: 2036,
            fixtures,
            standings: vec![
                StandingEntry::new("team1".to_string()),
                StandingEntry::new("team2".to_string()),
            ],
            ..Default::default()
        }
    }

    fn make_game(current_date: (i32, u32, u32), league: Option<League>) -> Game {
        let clock = GameClock::new(
            Utc.with_ymd_and_hms(current_date.0, current_date.1, current_date.2, 12, 0, 0)
                .unwrap(),
        );
        let manager = Manager::new(
            "mgr1".to_string(),
            "Alex".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        let mut game = Game::new(
            clock,
            manager,
            vec![
                make_team("team1", "Alpha FC"),
                make_team("team2", "Beta FC"),
            ],
            vec![],
            vec![],
            vec![],
        );
        game.league = league;
        game
    }

    #[test]
    fn derives_preseason_context_before_first_fixture() {
        let league = League {
            id: "league1".to_string(),
            name: "Premier Division".to_string(),
            season: 2026,
            fixtures: vec![make_fixture(
                "fx1",
                "2026-08-01",
                FixtureStatus::Scheduled,
                1,
            )],
            standings: vec![
                StandingEntry::new("team1".to_string()),
                StandingEntry::new("team2".to_string()),
            ],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..Default::default()
        };
        let game = make_game((2026, 7, 10), Some(league));

        let context = derive_season_context(&game);

        assert_eq!(context.phase, SeasonPhase::Preseason);
        assert_eq!(context.season_start.as_deref(), Some("2026-08-01"));
        assert_eq!(context.days_until_season_start, Some(22));
        assert_eq!(context.transfer_window.status, TransferWindowStatus::Open);
        assert_eq!(context.transfer_window.days_remaining, Some(52));
    }

    #[test]
    fn derives_deadline_day_window_status() {
        let league = League {
            id: "league1".to_string(),
            name: "Premier Division".to_string(),
            season: 2026,
            fixtures: vec![make_fixture(
                "fx1",
                "2026-08-01",
                FixtureStatus::Scheduled,
                1,
            )],
            standings: vec![
                StandingEntry::new("team1".to_string()),
                StandingEntry::new("team2".to_string()),
            ],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..Default::default()
        };
        let game = make_game((2026, 8, 31), Some(league));

        let context = derive_season_context(&game);

        assert_eq!(
            context.transfer_window.status,
            TransferWindowStatus::DeadlineDay
        );
        assert_eq!(context.transfer_window.days_remaining, Some(0));
    }

    #[test]
    fn derives_next_window_after_current_window_has_closed() {
        let league = League {
            id: "league1".to_string(),
            name: "Premier Division".to_string(),
            season: 2026,
            fixtures: vec![make_fixture(
                "fx1",
                "2026-08-01",
                FixtureStatus::Completed,
                1,
            )],
            standings: vec![
                StandingEntry::new("team1".to_string()),
                StandingEntry::new("team2".to_string()),
            ],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..Default::default()
        };
        let game = make_game((2026, 9, 15), Some(league));

        let context = derive_season_context(&game);

        assert_eq!(context.transfer_window.status, TransferWindowStatus::Closed);
        assert_eq!(
            context.transfer_window.kind,
            Some(domain::season::TransferWindowKind::Winter)
        );
        assert_eq!(
            context.transfer_window.opens_on.as_deref(),
            Some("2027-01-01")
        );
        assert_eq!(
            context.transfer_window.closes_on.as_deref(),
            Some("2027-01-31")
        );
        assert_eq!(context.transfer_window.days_until_opens, Some(108));
        assert_eq!(context.transfer_window.days_remaining, None);
    }

    #[test]
    fn derives_in_season_context_after_matches_begin() {
        let mut alpha = StandingEntry::new("team1".to_string());
        alpha.record_result(2, 1);
        let mut beta = StandingEntry::new("team2".to_string());
        beta.record_result(1, 2);
        let league = League {
            id: "league1".to_string(),
            name: "Premier Division".to_string(),
            season: 2026,
            fixtures: vec![make_fixture(
                "fx1",
                "2026-08-01",
                FixtureStatus::Completed,
                1,
            )],
            standings: vec![alpha, beta],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..Default::default()
        };
        let game = make_game((2026, 8, 5), Some(league));

        let context = derive_season_context(&game);

        assert_eq!(context.phase, SeasonPhase::InSeason);
        assert_eq!(context.days_until_season_start, None);
        assert_eq!(context.transfer_window.status, TransferWindowStatus::Open);
    }

    #[test]
    fn derives_postseason_context_once_league_is_complete() {
        let mut alpha = StandingEntry::new("team1".to_string());
        alpha.record_result(2, 1);
        let mut beta = StandingEntry::new("team2".to_string());
        beta.record_result(1, 2);
        let league = League {
            id: "league1".to_string(),
            name: "Premier Division".to_string(),
            season: 2026,
            fixtures: vec![
                make_fixture("fx1", "2026-08-01", FixtureStatus::Completed, 1),
                make_fixture("fx2", "2026-08-08", FixtureStatus::Completed, 2),
            ],
            standings: vec![alpha, beta],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..Default::default()
        };
        let game = make_game((2026, 8, 9), Some(league));

        let context = derive_season_context(&game);

        assert_eq!(context.phase, SeasonPhase::PostSeason);
        assert_eq!(context.season_end.as_deref(), Some("2026-08-08"));
    }

    /// The opening round of a league on `date`, every match moved to `moved_to` and recorded as
    /// postponed from `date` (an international window took the whole round, say).
    fn opening_round_postponed(date: &str, moved_to: &str) -> League {
        let mut fixtures = vec![
            make_fixture("a", moved_to, FixtureStatus::Scheduled, 1),
            make_fixture("b", moved_to, FixtureStatus::Scheduled, 1),
            make_fixture("c", "2026-09-12", FixtureStatus::Scheduled, 2),
        ];
        for fixture in &mut fixtures[..2] {
            fixture.postponement = Some(domain::league::Postponement {
                original_date: date.to_string(),
                reason: domain::league::RescheduleReason::InternationalWindow,
            });
        }
        League {
            id: "league1".to_string(),
            season: 2026,
            fixtures,
            standings: vec![
                StandingEntry::new("team1".to_string()),
                StandingEntry::new("team2".to_string()),
            ],
            ..Default::default()
        }
    }

    /// Given a league whose whole opening round was postponed two weeks
    /// When the season's context is derived
    /// Then the season still starts, and the summer transfer window still opens and closes, on the
    ///      dates the round was published for: a postponement moves a match, not the season.
    #[test]
    fn a_postponed_opening_round_does_not_move_the_season_or_its_transfer_window() {
        let unmoved = derive_season_context(&make_game(
            (2026, 7, 20),
            Some(opening_round_postponed("2026-08-15", "2026-08-15")),
        ));
        let postponed = derive_season_context(&make_game(
            (2026, 7, 20),
            Some(opening_round_postponed("2026-08-15", "2026-08-29")),
        ));
        assert_eq!(postponed.season_start.as_deref(), Some("2026-08-15"));
        assert_eq!(postponed.transfer_window, unmoved.transfer_window);
        assert_eq!(
            postponed.transfer_window.opens_on.as_deref(),
            Some("2026-07-04")
        );
    }

    /// Given the same postponed round and a day in the middle of the season
    /// When the next summer window is derived
    /// Then it opens a year after the published start, not a year after the postponed one.
    #[test]
    fn the_next_windows_dates_do_not_follow_a_postponement_either() {
        let context = derive_season_context(&make_game(
            (2027, 3, 20),
            Some(opening_round_postponed("2026-08-15", "2026-08-29")),
        ));
        assert_eq!(context.transfer_window.status, TransferWindowStatus::Closed);
        assert_eq!(
            context.transfer_window.opens_on.as_deref(),
            Some("2027-07-04")
        );
    }

    /// Given a career whose transfer calendar was pinned from its first league
    /// When the managed club changes to one in a league on another calendar (its fixtures start
    ///      in March)
    /// Then the world's windows do not move: the calendar belongs to the career, not to the club.
    #[test]
    fn changing_the_managed_clubs_league_does_not_move_the_worlds_windows() {
        let mut game = make_game(
            (2026, 7, 10),
            Some(make_league(vec![make_fixture(
                "a",
                "2026-08-15",
                FixtureStatus::Scheduled,
                1,
            )])),
        );
        refresh_game_context(&mut game);
        let before = game.season_context.transfer_window.clone();

        game.league = Some(make_league(vec![make_fixture(
            "z",
            "2026-03-08",
            FixtureStatus::Completed,
            1,
        )]));
        refresh_game_context(&mut game);

        assert_eq!(game.season_context.transfer_window, before);
        assert_eq!(game.transfer_calendar_anchor.as_deref(), Some("2026-08-15"));
    }

    /// Given a save from before the anchor was stored (no anchor, a league with fixtures)
    /// When it is refreshed
    /// Then the anchor is pinned from the league's published season start, once.
    #[test]
    fn an_old_save_pins_its_calendar_from_its_published_season_start() {
        let mut game = make_game(
            (2026, 11, 2),
            Some(make_league(vec![
                make_fixture("a", "2026-08-15", FixtureStatus::Completed, 1),
                make_fixture("b", "2026-12-01", FixtureStatus::Scheduled, 2),
            ])),
        );
        assert_eq!(game.transfer_calendar_anchor, None);

        refresh_game_context(&mut game);
        assert_eq!(game.transfer_calendar_anchor.as_deref(), Some("2026-08-15"));

        game.league = None;
        refresh_game_context(&mut game);
        assert_eq!(
            game.transfer_calendar_anchor.as_deref(),
            Some("2026-08-15"),
            "pinned once, never cleared"
        );
    }

    /// Given a league saved before postponements were recorded (no original date on any match)
    /// When its context is derived
    /// Then the season starts on the earliest date it has, as it always did.
    #[test]
    fn a_league_without_postponement_records_starts_on_its_earliest_date() {
        let context = derive_season_context(&make_game(
            (2026, 7, 20),
            Some(make_league(vec![
                make_fixture("a", "2026-08-29", FixtureStatus::Scheduled, 1),
                make_fixture("b", "2026-09-12", FixtureStatus::Scheduled, 2),
            ])),
        ));
        assert_eq!(context.season_start.as_deref(), Some("2026-08-29"));
    }
}
