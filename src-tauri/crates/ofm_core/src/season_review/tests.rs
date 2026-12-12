//! Scenario tests for the season review. The matches are played through the real finalisation
//! (`turn::apply_match_report`), so what is proved is what the game writes into the ledger.

use chrono::NaiveDate;
use domain::finance::CashKind;
use domain::league::FixtureCompetition;
use domain::player::{PlayerMovementEntry, PlayerMovementKind};
use domain::retired_player::RetiredPlayer;
use domain::season_review::{DivisionMove, LeaderScope};

use super::{capture, seal};
use crate::career_memory::tests::{add_fixture, career, play, report, stats};
use crate::end_of_season::{EndOfSeasonSummary, UserDivisionMove};
use crate::finances::PostRequest;
use crate::game::Game;

const SEASON: u32 = 2026;
const SEASON_START: &str = "2026-08-01";

fn summary() -> EndOfSeasonSummary {
    EndOfSeasonSummary {
        season: SEASON,
        ..EndOfSeasonSummary::default()
    }
}

/// The career with `n` league fixtures against "rival", the first one dated today.
fn season_of(n: usize) -> Game {
    let mut game = career();
    game.season_context.season_start = Some(SEASON_START.into());
    for i in 2..=n {
        add_fixture(
            &mut game,
            &format!("fx{i}"),
            &format!("2026-08-{:02}", 15 + i),
            FixtureCompetition::League,
        );
    }
    game
}

fn move_of(
    player: &mut domain::player::Player,
    date: &str,
    kind: PlayerMovementKind,
    (from, to): (&str, &str),
    fee: Option<u64>,
) {
    player
        .record_movement(PlayerMovementEntry {
            from_team_id: Some(from.into()),
            to_team_id: Some(to.into()),
            fee,
            ..PlayerMovementEntry::new(date, kind)
        })
        .expect("a recorded move");
}

fn player_mut<'a>(game: &'a mut Game, id: &str) -> &'a mut domain::player::Player {
    game.players
        .iter_mut()
        .find(|p| p.id == id)
        .expect("a player")
}

fn post(game: &mut Game, amount: i64, kind: CashKind, date: &str) {
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    crate::finances::post_all(game, &[PostRequest::new("mine", amount, kind, date)])
        .expect("posted");
}

// ---------------------------------------------------------------------------
// Leaders: club-at-match attribution
// ---------------------------------------------------------------------------

/// Given a player who joined mid-season with 12 goals scored for a previous club, and a player who
///   scored three for this club and was then sold
/// When the season is reviewed
/// Then the top scorer is the departed player with the three he scored here, and the arrival is
///   credited only with what he scored for this club; his previous club's goals are not ours.
#[test]
fn a_departed_scorer_leads_and_an_arrivals_old_goals_are_not_ours() {
    let mut game = season_of(2);
    player_mut(&mut game, "m1").stats.goals = 12;
    play(
        &mut game,
        "fx1",
        &report(
            4,
            0,
            &[("m2", stats(90, 3, 8.0)), ("m1", stats(90, 1, 7.0))],
        ),
    );
    player_mut(&mut game, "m2").team_id = Some("rival".into());
    play(
        &mut game,
        "fx2",
        &report(1, 0, &[("m1", stats(90, 1, 7.0))]),
    );

    capture(&mut game, &summary(), "league");

    let review = game.season_reviews.find("mine", SEASON).expect("a review");
    let top = review.top_scorer.as_ref().expect("a top scorer");
    assert_eq!((top.player_id.as_str(), top.value as u32), ("m2", 3));
    assert_eq!(review.leader_scope, LeaderScope::ClubCompetitive);
    assert_eq!(review.leader_matches, 2);
    assert_eq!(review.leader_from.as_deref(), Some("2026-08-15"));
}

/// Given a scorer who retired after the season's matches
/// When the season is reviewed
/// Then he is still the leader, named as he was.
#[test]
fn a_retired_scorer_is_still_the_leader_of_his_season() {
    let mut game = season_of(1);
    play(
        &mut game,
        "fx1",
        &report(2, 0, &[("m3", stats(90, 2, 7.5))]),
    );
    let at = game.players.iter().position(|p| p.id == "m3").unwrap();
    let gone = game.players.remove(at);
    game.retired_players
        .push(RetiredPlayer::from_player(&gone, "2026-08-15", SEASON));

    capture(&mut game, &summary(), "league");

    let top = game
        .season_reviews
        .find("mine", SEASON)
        .unwrap()
        .top_scorer
        .clone();
    assert_eq!(
        top.map(|l| (l.player_id, l.value as u32)),
        Some(("m3".into(), 2))
    );
}

/// Given a player of ours on loan at the rival who scores against us, and a rival's player on loan
///   to us who scores for us
/// Then the borrower counts for the club he played for, and the lender's player does not.
#[test]
fn a_loan_spell_counts_for_the_club_played_for() {
    let mut game = season_of(1);
    player_mut(&mut game, "m6").team_id = Some("rival".into());
    player_mut(&mut game, "r5").team_id = Some("mine".into());
    play(
        &mut game,
        "fx1",
        &report(
            1,
            3,
            &[("m6", stats(90, 3, 9.0)), ("r5", stats(90, 1, 7.0))],
        ),
    );

    capture(&mut game, &summary(), "league");

    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert_eq!(review.top_scorer.as_ref().unwrap().player_id, "r5");
}

/// Given a match the result path finalised, and then delivered to the observer twice more by other
///   paths (the finalisation guard does not stand in front of those)
/// Then the ledger counted it once: the matches and the scorer's goals are those of one match.
#[test]
fn a_match_delivered_again_to_the_observer_counts_once_in_the_ledger() {
    let mut game = season_of(1);
    let goal = report(1, 0, &[("m4", stats(90, 1, 7.0))]);
    play(&mut game, "fx1", &goal);
    crate::career_memory::observe_match(&mut game, "fx1", &goal);
    crate::career_memory::observe_match(&mut game, "fx1", &goal);

    assert_eq!(game.season_reviews.ledgers[0].matches, 1);
    capture(&mut game, &summary(), "league");
    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert_eq!(review.top_scorer.as_ref().unwrap().value as u32, 1);
    assert_eq!(review.leader_matches, 1);
}

/// Given a friendly played by the club
/// Then it is not in the ledger: only a competitive match is the season's.
#[test]
fn a_friendly_is_not_in_the_ledger() {
    let mut game = season_of(1);
    add_fixture(&mut game, "fr", "2026-08-10", FixtureCompetition::Friendly);
    play(&mut game, "fr", &report(1, 0, &[("m4", stats(90, 1, 7.0))]));
    assert!(game.season_reviews.ledgers.is_empty());
    capture(&mut game, &summary(), "league");
    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert!(review.top_scorer.is_none() && review.leader_matches == 0);
}

/// Given the same finished match offered to the ledger twice, and then a different competition's
///   fixture that happens to carry the same fixture id
/// Then the first counts once; the other competition's match is a different match.
#[test]
fn a_match_is_counted_by_competition_season_and_fixture() {
    let mut game = season_of(1);
    let goal = report(1, 0, &[("m4", stats(90, 1, 7.0))]);
    let feed = |game: &mut Game, competition: &str| {
        super::record_club_match(
            game,
            "mine",
            "fx9",
            (competition, SEASON, "2026-08-20"),
            ("mine", "rival"),
            &goal,
        );
    };
    feed(&mut game, "league");
    feed(&mut game, "league");
    assert_eq!(game.season_reviews.ledgers[0].matches, 1);
    feed(&mut game, "cup");
    assert_eq!(game.season_reviews.ledgers[0].matches, 2);
    assert_eq!(game.season_reviews.ledgers[0].players[0].goals, 2);
}

/// Given a season whose ledger never ran (a save from before it, upgraded mid-season) and players
///   whose season counters hold goals
/// Then the leaders are unavailable and named so; the counters are never substituted.
#[test]
fn without_a_ledger_the_leaders_are_unavailable_not_the_season_counters() {
    let mut game = season_of(1);
    player_mut(&mut game, "m1").stats.goals = 20;
    player_mut(&mut game, "m1").stats.appearances = 30;

    capture(&mut game, &summary(), "league");

    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert!(review.top_scorer.is_none() && review.best_rated.is_none());
    assert!(review.unavailable.iter().any(|u| u == "leaders"));
    assert_eq!(review.leader_matches, 0);
}

/// Given a ledger that saw fewer matches than the league season held (the manager took over late)
/// Then the review says its leaders cover part of the season.
#[test]
fn a_ledger_that_saw_part_of_the_season_says_so() {
    let mut game = season_of(1);
    play(
        &mut game,
        "fx1",
        &report(1, 0, &[("m4", stats(90, 1, 7.0))]),
    );
    let mut table = summary();
    table.user_won = 10;

    capture(&mut game, &table, "league");

    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert!(review.unavailable.iter().any(|u| u == "leadersCoverage"));
}

/// Given one player with two brilliant rated matches and another rated in all of the club's matches
/// Then the best rated is the second: a few matches are not a season. The average is of the rated
///   matches for this club, from the ledger.
#[test]
fn best_rated_needs_a_season_of_rated_matches() {
    let mut game = season_of(5);
    for i in 1..=5 {
        let mut lines = vec![("m5", stats(90, 0, 6.6))];
        if i <= 2 {
            lines.push(("m4", stats(90, 0, 9.5)));
        }
        play(&mut game, &format!("fx{i}"), &report(0, 0, &lines));
    }

    capture(&mut game, &summary(), "league");

    let best = game
        .season_reviews
        .find("mine", SEASON)
        .unwrap()
        .best_rated
        .clone()
        .expect("a best rated");
    assert_eq!(best.player_id, "m5");
    assert_eq!(best.appearances, 5);
    assert!((best.value - 6.6).abs() < 1e-3);
}

// ---------------------------------------------------------------------------
// Transfers
// ---------------------------------------------------------------------------

/// Given a permanent arrival, a permanent departure with fees, a loan with a nonzero fee, a loan
///   later converted into a purchase, a departure whose player then retired, a move before the
///   season and one after the review, and a move whose entry has no fee
/// Then each in-window move is one line, the permanent net counts only permanent fees, the loan fee
///   is kept apart, the conversion is one permanent arrival (not a second head), the retired
///   departure is there, the out-of-window moves are not, and a missing fee is counted as missing.
#[test]
fn the_season_s_moves_are_counted_once_and_by_kind() {
    let mut game = season_of(1);
    move_of(
        player_mut(&mut game, "r1"),
        "2026-08-05",
        PlayerMovementKind::PermanentTransfer,
        ("rival", "mine"),
        Some(4_000_000),
    );
    move_of(
        player_mut(&mut game, "m1"),
        "2026-08-06",
        PlayerMovementKind::PermanentTransfer,
        ("mine", "rival"),
        Some(9_000_000),
    );
    // Loans: one in with a fee that must stay out of the permanent net, later bought.
    move_of(
        player_mut(&mut game, "r2"),
        "2026-08-07",
        PlayerMovementKind::LoanStart,
        ("rival", "mine"),
        Some(250_000),
    );
    move_of(
        player_mut(&mut game, "r2"),
        "2026-08-12",
        PlayerMovementKind::LoanToBuy,
        ("rival", "mine"),
        Some(1_000_000),
    );
    // A departure whose player retired afterwards.
    move_of(
        player_mut(&mut game, "m2"),
        "2026-08-08",
        PlayerMovementKind::PermanentTransfer,
        ("mine", "rival"),
        Some(500_000),
    );
    // A purchase whose ledger entry carries no fee, and moves outside the window.
    move_of(
        player_mut(&mut game, "r3"),
        "2026-08-09",
        PlayerMovementKind::PermanentTransfer,
        ("rival", "mine"),
        None,
    );
    move_of(
        player_mut(&mut game, "r4"),
        "2026-07-20",
        PlayerMovementKind::PermanentTransfer,
        ("rival", "mine"),
        Some(7_000_000),
    );
    move_of(
        player_mut(&mut game, "r6"),
        "2026-08-20",
        PlayerMovementKind::PermanentTransfer,
        ("rival", "mine"),
        Some(7_000_000),
    );
    let at = game.players.iter().position(|p| p.id == "m2").unwrap();
    let gone = game.players.remove(at);
    game.retired_players
        .push(RetiredPlayer::from_player(&gone, "2026-08-14", SEASON));

    capture(&mut game, &summary(), "league");

    let review = game.season_reviews.find("mine", SEASON).unwrap();
    let t = review.transfers.as_ref().expect("transfers");
    let ids = |lines: &[domain::season_review::MoveLine]| -> Vec<(String, bool, bool)> {
        lines
            .iter()
            .map(|l| (l.player_id.clone(), l.loan, l.conversion))
            .collect()
    };
    assert_eq!(
        ids(&t.arrivals),
        [
            ("r1".into(), false, false),
            ("r2".into(), true, false),
            ("r3".into(), false, false),
            ("r2".into(), false, true)
        ]
    );
    assert_eq!(
        ids(&t.departures),
        [("m1".into(), false, false), ("m2".into(), false, false)]
    );
    assert!(
        t.departures
            .iter()
            .any(|l| l.player_id == "m2" && l.retired)
    );
    // Received 9.0 + 0.5 less paid 4.0 + 1.0 (the unrecorded fee is nothing, and is counted below).
    assert_eq!(
        t.net_fees_received,
        9_000_000 + 500_000 - 4_000_000 - 1_000_000
    );
    assert_eq!(t.net_loan_fees_received, -250_000);
    assert_eq!(t.permanent_moves_without_fee, 1);
    // Three people arrived (r2 once, though he came as a loan and was bought), two left.
    assert_eq!((review.squad.arrived, review.squad.left), (3, 2));
}

// ---------------------------------------------------------------------------
// Finances
// ---------------------------------------------------------------------------

/// Given a journal that opened before the season, posts through it, and one dated after the review
/// Then the review's money reconciles with the books: opening plus net movement is the closing
///   cash, income and expenses are the season-total kinds only, a transfer fee is cash movement
///   and not income, and the later post is not in it.
#[test]
fn the_season_s_money_reconciles_with_the_journal() {
    let mut game = season_of(1);
    post(&mut game, -1_000, CashKind::Upkeep, "2026-07-20");
    post(&mut game, 500_000, CashKind::Matchday, "2026-08-10");
    post(&mut game, -200_000, CashKind::PlayerWages, "2026-08-12");
    post(&mut game, -30_000, CashKind::StaffWages, "2026-08-12");
    post(
        &mut game,
        -3_000_000,
        CashKind::TransferFeeOut,
        "2026-08-05",
    );
    post(&mut game, 100_000, CashKind::PrizeMoney, "2026-08-15");
    // Another club's money on the same days, which the manager's season never sees.
    crate::finances::post(
        &mut game,
        "rival",
        9_999_999,
        CashKind::Matchday,
        NaiveDate::from_ymd_opt(2026, 8, 11).unwrap(),
    )
    .expect("posted");
    let cash_at_review = game.teams.iter().find(|t| t.id == "mine").unwrap().finance;
    capture(&mut game, &summary(), "league");
    post(&mut game, -777, CashKind::Upkeep, "2026-08-20");
    seal(&mut game, &summary());

    let finances = game
        .season_reviews
        .find("mine", SEASON)
        .unwrap()
        .finances
        .clone()
        .expect("finances");
    assert_eq!(finances.income, 600_000);
    assert_eq!(finances.expenses, 230_000);
    assert_eq!(finances.player_wages, 200_000);
    assert_eq!(finances.staff_wages, 30_000);
    assert_eq!(finances.net_cash_movement, 600_000 - 230_000 - 3_000_000);
    assert_eq!(finances.closing_cash, cash_at_review);
    assert_eq!(
        finances.opening_cash.unwrap() + finances.net_cash_movement,
        finances.closing_cash
    );
    let fee = finances
        .lines
        .iter()
        .find(|l| l.kind == "transfer_fee_out")
        .unwrap();
    assert_eq!(fee.amount, -3_000_000);
    assert_eq!(
        (finances.transfer_fees_paid, finances.transfer_fees_received),
        (3_000_000, 0)
    );
}

/// Given a club whose journal opened part-way through the season
/// Then the money before it is nobody's record: no figures, and the review says so.
#[test]
fn a_journal_that_opens_inside_the_season_gives_no_finances() {
    let mut game = season_of(1);
    post(&mut game, 500_000, CashKind::Matchday, "2026-08-10");
    capture(&mut game, &summary(), "league");
    seal(&mut game, &summary());

    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert!(review.finances.is_none());
    assert!(review.unavailable.iter().any(|u| u == "finances"));
}

fn sealed_finances(game: &mut Game) -> domain::season_review::SeasonFinances {
    capture(game, &summary(), "league");
    seal(game, &summary());
    game.season_reviews
        .find("mine", SEASON)
        .unwrap()
        .finances
        .clone()
        .expect("finances")
}

fn cash_of(game: &Game) -> i64 {
    game.teams.iter().find(|t| t.id == "mine").unwrap().finance
}

/// Given a club whose first ever movement falls on the season's first day, so that its opening
///   balance is written on that day
/// Then that balance is the season's opening cash, not nothing: opening plus movement is the
///   closing cash the club really holds.
#[test]
fn an_opening_balance_on_the_first_day_is_the_opening_cash() {
    let mut game = season_of(1);
    let before = cash_of(&game);
    post(&mut game, -1_000, CashKind::Upkeep, SEASON_START);
    post(&mut game, 500_000, CashKind::Matchday, "2026-08-10");
    let held = cash_of(&game);

    let finances = sealed_finances(&mut game);

    assert_eq!(finances.opening_cash, Some(before));
    assert_eq!(finances.net_cash_movement, 499_000);
    assert_eq!(finances.closing_cash, held);
}

/// Given cash credited to the books as an opening balance part-way through the season (the save
///   format's floor), on top of a journal that opened before it
/// Then the opening cash is what the club held on the first day, the credit is a movement line of
///   its own and not income, and the closing cash still reconciles with the books.
#[test]
fn a_later_opening_credit_is_a_movement_of_its_own_and_not_income() {
    let mut game = season_of(1);
    post(&mut game, -1_000, CashKind::Upkeep, "2026-07-20");
    let held_at_start = cash_of(&game);
    let date = NaiveDate::parse_from_str("2026-08-09", "%Y-%m-%d").unwrap();
    crate::finances::journal::credit_opening_cash(&mut game, "mine", 250_000, date).unwrap();
    post(&mut game, 500_000, CashKind::Matchday, "2026-08-10");
    let held = cash_of(&game);

    let finances = sealed_finances(&mut game);

    assert_eq!(finances.opening_cash, Some(held_at_start));
    assert_eq!(finances.income, 500_000);
    assert_eq!(finances.net_cash_movement, 750_000);
    assert_eq!(finances.closing_cash, held);
    let credit = finances.lines.iter().find(|l| l.kind == "opening_balance");
    assert_eq!(credit.map(|l| l.amount), Some(250_000));
}

/// Given instalments of a transfer paid and received, a loan fee, board support and prize money
///   paid on the season's last day
/// Then fees and loan fees move cash without being income or expense, board support and the prize
///   are income, and the books reconcile.
#[test]
fn instalments_loan_fees_financing_and_the_last_day_s_prize_reconcile() {
    let mut game = season_of(1);
    post(&mut game, -1_000, CashKind::Upkeep, "2026-07-20");
    let held_at_start = cash_of(&game);
    post(&mut game, -400_000, CashKind::TransferFeeOut, "2026-08-03");
    post(&mut game, -400_000, CashKind::TransferFeeOut, "2026-08-10");
    post(&mut game, 150_000, CashKind::TransferFeeIn, "2026-08-11");
    post(&mut game, -60_000, CashKind::LoanFee, "2026-08-12");
    post(&mut game, 900_000, CashKind::BoardSupport, "2026-08-13");
    post(&mut game, 100_000, CashKind::PrizeMoney, "2026-08-15");

    let finances = sealed_finances(&mut game);

    assert_eq!(finances.opening_cash, Some(held_at_start));
    assert_eq!((finances.income, finances.expenses), (1_000_000, 0));
    assert_eq!(finances.transfer_fees_paid, 800_000);
    assert_eq!(finances.transfer_fees_received, 150_000);
    assert_eq!(finances.net_cash_movement, 290_000);
    assert_eq!(finances.closing_cash, cash_of(&game));
}

fn sign(game: &mut Game, id: &str, date: &str) {
    move_of(
        player_mut(game, id),
        date,
        PlayerMovementKind::PermanentTransfer,
        ("rival", "mine"),
        Some(2_000_000),
    );
}

fn arrivals(game: &Game, season: u32) -> Vec<String> {
    game.season_reviews
        .find("mine", season)
        .unwrap()
        .transfers
        .as_ref()
        .unwrap()
        .arrivals
        .iter()
        .map(|m| m.player_id.clone())
        .collect()
}

/// Given a first season whose career began in July, with the books opening a few days later and a
///   signing made before the first league match in August
/// Then the signing and its fee are in the season, which the money covers from the day the books
///   opened.
#[test]
fn the_first_season_holds_the_summer_before_its_first_match() {
    let mut game = season_of(1);
    game.clock.start_date =
        chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 7, 1, 12, 0, 0).unwrap();
    post(&mut game, -1_000, CashKind::Upkeep, "2026-07-06");
    let held = cash_of(&game);
    post(
        &mut game,
        -2_000_000,
        CashKind::TransferFeeOut,
        "2026-07-10",
    );
    sign(&mut game, "r1", "2026-07-10");

    let finances = sealed_finances(&mut game);

    assert_eq!(arrivals(&game, SEASON), ["r1"]);
    assert_eq!(finances.transfer_fees_paid, 2_000_000);
    assert_eq!(finances.opening_cash, Some(held + 1_000));
    assert_eq!(finances.closing_cash, cash_of(&game));
    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert_eq!(review.started_on, "2026-07-01");
}

/// Given the season after a reviewed one, with a signing in the close season between them
/// Then it belongs to the new season, whose opening cash is the old one's closing cash, and
///   nothing of the old season is counted twice.
#[test]
fn the_close_season_belongs_to_the_season_that_follows() {
    let mut game = season_of(1);
    post(&mut game, -1_000, CashKind::Upkeep, "2026-07-20");
    sign(&mut game, "r1", "2026-08-10");
    let first = sealed_finances(&mut game);
    let ended = game
        .season_reviews
        .find("mine", SEASON)
        .unwrap()
        .ended_on
        .clone();

    post(
        &mut game,
        -2_000_000,
        CashKind::TransferFeeOut,
        "2027-07-10",
    );
    sign(&mut game, "r2", "2027-07-10");
    game.season_context.season_start = Some("2027-08-14".into());
    game.clock.current_date =
        chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2028, 5, 20, 12, 0, 0).unwrap();
    let next = EndOfSeasonSummary {
        season: SEASON + 1,
        ..EndOfSeasonSummary::default()
    };
    capture(&mut game, &next, "league");
    seal(&mut game, &next);

    assert_eq!(arrivals(&game, SEASON + 1), ["r2"]);
    let review = game.season_reviews.find("mine", SEASON + 1).unwrap();
    assert_eq!(review.started_on, ended);
    let money = review.finances.as_ref().expect("finances");
    assert_eq!(money.opening_cash, Some(first.closing_cash));
    assert_eq!(money.transfer_fees_paid, 2_000_000);
}

/// The review of the season after [`SEASON`], captured in May 2028 and sealed.
fn review_the_next_season(game: &mut Game) -> domain::season_review::SeasonReview {
    game.season_context.season_start = Some("2027-08-14".into());
    game.clock.current_date =
        chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2028, 5, 20, 12, 0, 0).unwrap();
    let next = EndOfSeasonSummary {
        season: SEASON + 1,
        ..EndOfSeasonSummary::default()
    };
    capture(game, &next, "league");
    seal(game, &next);
    game.season_reviews
        .find("mine", SEASON + 1)
        .unwrap()
        .clone()
}

/// Given money and a signing already counted on the day a season was reviewed, and more of both
///   later that same day (the rollover does not move the clock)
/// Then the later ones belong to the next season, the earlier ones are not counted again, and the
///   next season opens with the old one's closing cash.
#[test]
fn what_happens_on_the_rollover_day_after_the_review_belongs_to_the_next_season() {
    let mut game = season_of(1);
    let day = game.clock.current_date.format("%Y-%m-%d").to_string();
    post(&mut game, -1_000, CashKind::Upkeep, "2026-07-20");
    post(&mut game, -300, CashKind::Upkeep, &day);
    sign(&mut game, "r1", &day);
    let first = sealed_finances(&mut game);
    post(&mut game, -500, CashKind::Upkeep, &day);
    sign(&mut game, "r2", &day);

    let review = review_the_next_season(&mut game);

    assert_eq!(arrivals(&game, SEASON + 1), ["r2"]);
    let money = review.finances.expect("finances");
    assert_eq!(money.opening_cash, Some(first.closing_cash));
    assert_eq!(money.net_cash_movement, -500);
    assert_eq!(money.expenses, 500);
    assert_eq!(money.closing_cash, cash_of(&game));
}

fn game_day_after(day: &str) -> String {
    let date = NaiveDate::parse_from_str(day, "%Y-%m-%d").unwrap();
    date.succ_opt().unwrap().format("%Y-%m-%d").to_string()
}

/// Given a review written before the game recorded what it had counted on its last day
/// Then the next season still starts the day after it, so nothing is counted twice.
#[test]
fn a_review_without_the_record_of_its_last_day_is_not_counted_again() {
    let mut game = season_of(1);
    let day = game.clock.current_date.format("%Y-%m-%d").to_string();
    post(&mut game, -1_000, CashKind::Upkeep, "2026-07-20");
    post(&mut game, -300, CashKind::Upkeep, &day);
    sign(&mut game, "r1", &day);
    sealed_finances(&mut game);
    game.season_reviews
        .find_mut("mine", SEASON)
        .unwrap()
        .closing_day_posts = None;

    let review = review_the_next_season(&mut game);

    assert!(arrivals(&game, SEASON + 1).is_empty());
    let next_day = game_day_after(&day);
    assert_eq!(review.started_on, next_day);
    assert_eq!(review.finances.expect("finances").net_cash_movement, 0);
}

/// Given the only earlier review is of another club, sealed long before this season's summer
/// Then the season starts in its own summer, not where the other club's review ended.
#[test]
fn another_clubs_review_does_not_stretch_the_season() {
    let mut game = season_of(1);
    game.season_reviews
        .record(domain::season_review::SeasonReview {
            season: SEASON,
            club_id: "rival".into(),
            ended_on: "2025-12-07".into(),
            sealed: true,
            ..Default::default()
        });

    let review = review_the_next_season(&mut game);

    assert_eq!(review.started_on, "2027-05-14");
}

/// Given the club's only earlier review is from two seasons back (he managed elsewhere between)
/// Then this season starts in its own summer and does not swallow the year he was away.
#[test]
fn a_review_two_seasons_back_does_not_stretch_the_season() {
    let mut game = season_of(1);
    game.season_reviews
        .record(domain::season_review::SeasonReview {
            season: SEASON - 1,
            club_id: "mine".into(),
            ended_on: "2026-05-20".into(),
            closing_day_posts: Some(Vec::new()),
            sealed: true,
            ..Default::default()
        });

    let review = review_the_next_season(&mut game);

    assert_eq!(review.started_on, "2027-05-14");
}

/// Given a manager reviewed at another club in late May, who then takes this one over
/// Then this club's review starts after that day: what it earned before is its previous season's.
#[test]
fn a_new_clubs_season_starts_after_the_managers_last_review() {
    let mut game = season_of(1);
    game.season_reviews
        .record(domain::season_review::SeasonReview {
            season: SEASON,
            club_id: "rival".into(),
            ended_on: "2027-05-22".into(),
            sealed: true,
            ..Default::default()
        });

    let review = review_the_next_season(&mut game);

    assert_eq!(review.started_on, "2027-05-23");
}

// ---------------------------------------------------------------------------
// Seal
// ---------------------------------------------------------------------------

/// Given a captured season and a renewal that promotes the club
/// When the review is sealed, twice, and a later renewal says relegated
/// Then the first seal stands: the move, the next division, and sealed. A duplicate changes nothing.
#[test]
fn seal_records_the_division_move_once() {
    let mut game = season_of(1);
    capture(&mut game, &summary(), "league");
    let mut renewal = summary();
    renewal.user_division_move = UserDivisionMove::Promoted;
    renewal.user_next_league_id = "premier".into();
    renewal.user_next_league_name = "Premier".into();
    seal(&mut game, &renewal);
    let sealed = game.season_reviews.find("mine", SEASON).unwrap().clone();
    assert_eq!(sealed.division_move, DivisionMove::Promoted);
    assert!(sealed.sealed);

    renewal.user_division_move = UserDivisionMove::Relegated;
    renewal.user_next_league_id = "lower".into();
    seal(&mut game, &renewal);
    capture(&mut game, &summary(), "league");

    assert_eq!(game.season_reviews.find("mine", SEASON).unwrap(), &sealed);
    assert_eq!(game.season_reviews.reviews.len(), 1);
}

/// Given a relegated club
/// Then the review says relegated, with the division it falls to.
#[test]
fn seal_records_a_relegation() {
    let mut game = season_of(1);
    capture(&mut game, &summary(), "league");
    let mut renewal = summary();
    renewal.user_division_move = UserDivisionMove::Relegated;
    renewal.user_next_league_id = "lower".into();
    seal(&mut game, &renewal);
    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert_eq!(review.division_move, DivisionMove::Relegated);
    assert_eq!(review.next_division_id, "lower");
}

// ---------------------------------------------------------------------------
// Club-season identity, leaving mid-season, and the listing
// ---------------------------------------------------------------------------

/// Given a manager who left a club mid-season for another, and a review of each in different seasons
/// Then the club he left is not reviewed for the season he left it in (the game never saw its end),
///   his earlier review of it stays and is listed, the list can be limited to one club, and a
///   career with no club still lists everything.
#[test]
fn former_clubs_keep_their_reviews_and_an_unfinished_stint_gets_none() {
    let mut game = season_of(1);
    capture(&mut game, &summary(), "league");
    // He moves to "rival" and the next season ends there; the ledger of the club he left is stale.
    game.season_reviews
        .ledger_mut("mine", SEASON + 1, "2027-01-01");
    game.manager.team_id = Some("rival".into());
    let mut next = summary();
    next.season = SEASON + 1;
    capture(&mut game, &next, "league");

    let all = super::season_review_seasons(&game, None);
    let identities: Vec<(String, u32)> =
        all.iter().map(|l| (l.club_id.clone(), l.season)).collect();
    assert_eq!(
        identities,
        [("rival".into(), SEASON + 1), ("mine".into(), SEASON)]
    );
    assert_eq!(super::season_review_seasons(&game, Some("mine")).len(), 1);
    assert!(game.season_reviews.find("mine", SEASON + 1).is_none());
    assert!(
        game.season_reviews.ledgers.is_empty(),
        "stale ledgers are dropped"
    );

    game.manager.team_id = None;
    assert_eq!(super::season_review_seasons(&game, None).len(), 2);
}

/// Given a ledger that saw every league match of the season
/// Then the review does not claim its leaders cover only part of it (the control for the case above).
#[test]
fn a_ledger_that_saw_the_whole_season_claims_no_partial_coverage() {
    let mut game = season_of(2);
    for id in ["fx1", "fx2"] {
        play(&mut game, id, &report(1, 0, &[("m4", stats(90, 1, 7.0))]));
    }
    let mut table = summary();
    table.user_won = 2;
    capture(&mut game, &table, "league");
    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert!(!review.unavailable.iter().any(|u| u == "leadersCoverage"));
    assert_eq!(review.leader_matches, 2);
}

/// Given a season of twenty matches, and one player rated in only eight of them (above the floor of
///   five rated matches, below the club's 40 % share, which is eight... plus one) and another in all
/// Then the share of the club's matches is a floor of its own: the player of eight is not "best rated"
///   however high his average.
#[test]
fn best_rated_needs_a_share_of_the_clubs_matches_not_only_five() {
    let mut game = season_of(20);
    for i in 1..=20 {
        let mut lines = vec![("m5", stats(90, 0, 6.6))];
        if i <= 7 {
            lines.push(("m4", stats(90, 0, 9.5)));
        }
        play(&mut game, &format!("fx{i}"), &report(0, 0, &lines));
    }
    capture(&mut game, &summary(), "league");
    let best = game
        .season_reviews
        .find("mine", SEASON)
        .unwrap()
        .best_rated
        .clone()
        .expect("a best rated");
    // Seven rated matches clear the floor of five but not 40 % of twenty (eight).
    assert_eq!(best.player_id, "m5");
}

/// Given one player who appears both among the active players and in the retired archive (he came
///   back), and a free-agent signing with no fee
/// Then his move is one line, and a free signing is not counted as a fee that is missing.
#[test]
fn a_move_found_in_both_lists_is_one_line_and_a_free_signing_is_not_a_missing_fee() {
    let mut game = season_of(1);
    move_of(
        player_mut(&mut game, "r1"),
        "2026-08-05",
        PlayerMovementKind::PermanentTransfer,
        ("rival", "mine"),
        Some(2_000_000),
    );
    move_of(
        player_mut(&mut game, "r2"),
        "2026-08-06",
        PlayerMovementKind::FreeAgentSigning,
        ("rival", "mine"),
        None,
    );
    let twin = game.players.iter().find(|p| p.id == "r1").unwrap().clone();
    game.retired_players
        .push(RetiredPlayer::from_player(&twin, "2026-08-10", SEASON));

    capture(&mut game, &summary(), "league");

    let t = game
        .season_reviews
        .find("mine", SEASON)
        .unwrap()
        .transfers
        .clone()
        .unwrap();
    let ids: Vec<&str> = t.arrivals.iter().map(|l| l.player_id.as_str()).collect();
    assert_eq!(ids, ["r1", "r2"]);
    assert_eq!(t.permanent_moves_without_fee, 0);
    assert_eq!(t.net_fees_received, -2_000_000);
}

/// Given a journal whose month holding the season's days was folded into one post
/// Then the money of the season cannot be told from it, and the review says so instead of giving
///   figures from a month's lump.
#[test]
fn a_journal_folded_into_the_season_gives_no_finances() {
    let mut game = season_of(1);
    post(&mut game, -1_000, CashKind::Upkeep, "2026-07-20");
    post(&mut game, 500_000, CashKind::Matchday, "2026-08-10");
    let mut journal = game.cash_journal.clone();
    journal.fold_before("2026-08-31");
    game.cash_journal = journal;
    capture(&mut game, &summary(), "league");
    seal(&mut game, &summary());
    let review = game.season_reviews.find("mine", SEASON).unwrap();
    assert!(review.finances.is_none());
    assert!(review.unavailable.iter().any(|u| u == "finances"));
}
