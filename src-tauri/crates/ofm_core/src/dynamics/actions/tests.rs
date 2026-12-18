use domain::player::{PlayerIssue, PlayerIssueCategory};

use super::*;
use crate::dynamics::familiarity::welcomed_since_arrival;
use crate::dynamics::testkit::{arrived, game, played, player};

/// Given a recent arrival
/// When he is welcomed, then welcomed again
/// Then the first lifts him once and is remembered, and the second is refused unchanged.
#[test]
fn an_arrival_is_welcomed_once() {
    let mut game = game(vec![arrived(player("new", 60), "2027-02-01")]);

    assert_eq!(welcome(&mut game, "new"), Ok(()));
    assert_eq!(welcome(&mut game, "new"), Err(ALREADY_WELCOMED));

    assert_eq!(game.players[0].morale, 62);
    assert!(welcomed_since_arrival(&game.players[0], "club"));
    assert_eq!(game.dynamics.events.len(), 1);
}

/// Given a long-standing player, a player of another club, or nobody
/// Then nothing happens.
#[test]
fn only_a_newcomer_of_the_club_can_be_welcomed() {
    let mut elsewhere = arrived(player("away", 60), "2027-02-01");
    elsewhere.team_id = Some("other".into());
    let mut game = game(vec![arrived(player("old", 60), "2025-07-01"), elsewhere]);
    for id in ["old", "away", "nobody"] {
        assert_eq!(welcome(&mut game, id), Err(NOT_A_NEWCOMER), "{id}");
    }
    assert!(game.players.iter().all(|p| p.morale == 60));
}

/// Given an arrival with a serious grievance
/// Then the welcome is remembered but lifts nothing.
#[test]
fn a_welcome_does_not_cure_a_serious_grievance() {
    let mut new = arrived(player("new", 40), "2027-02-01");
    new.morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::Contract,
        severity: 80,
    });
    let mut game = game(vec![new]);
    assert_eq!(welcome(&mut game, "new"), Ok(()));
    assert_eq!(game.players[0].morale, 40);
}

/// Given an arrival with a grievance of middling weight
/// When he is welcomed
/// Then the welcome lifts him only a little: the grievance stands.
#[test]
fn a_grievance_limits_what_a_welcome_lifts() {
    let mut arrival = arrived(player("new", 60), "2027-02-01");
    arrival.morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::PlayingTime,
        severity: 60,
    });
    let mut game = game(vec![arrival]);

    assert_eq!(welcome(&mut game, "new"), Ok(()));

    assert_eq!(game.players[0].morale, 61);
}

/// Given a player the manager made a promise to
/// When the manager takes another job
/// Then the promise lapses: whoever comes next made none.
#[test]
fn a_promise_lapses_when_its_manager_leaves() {
    let mut promised = player("a", 60);
    promised.morale_core.pending_promise = Some(domain::player::PlayerPromise::default());
    let mut game = game(vec![promised]);
    let mut vacant = game.teams[0].clone();
    vacant.id = "other".into();
    vacant.manager_id = None;
    game.teams.push(vacant);

    crate::job_offers::hire_manager(&mut game, "other", "2027-02-22").expect("hired");

    assert!(game.players[0].morale_core.pending_promise.is_none());
}

// --- Answering an influential player's serious concern ---------------------------------------

fn captain_with_concern(severity: u8, category: PlayerIssueCategory) -> Game {
    let mut cap = played(player("cap", 40), 12);
    cap.morale_core.manager_trust = 50;
    cap.morale_core.unresolved_issue = Some(PlayerIssue { category, severity });
    let mut game = game(vec![cap, played(player("other", 60), 12)]);
    game.teams[0].match_roles.captain = Some("cap".into());
    game
}

/// Given the captain with a serious playing-time concern and no commitment made to him
/// Then he can be listened to, be given the reasons, or told it is not the moment: no more.
#[test]
fn a_serious_concern_from_the_captain_offers_proportionate_answers() {
    let game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    assert_eq!(
        concern_options(&game, "cap"),
        vec![
            ConcernResponse::Listen,
            ConcernResponse::Explain,
            ConcernResponse::Decline
        ]
    );
}

/// Given the same captain with a promise of time already made to him
/// Then he can also be spoken to about that promise, and the answer is no new promise.
#[test]
fn a_commitment_already_made_can_be_gone_over_but_not_added_to() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    game.players[0].morale_core.pending_promise = Some(domain::player::PlayerPromise {
        kind: domain::player::PlayerPromiseKind::PlayingTime,
        matches_remaining: 2,
    });
    assert!(concern_options(&game, "cap").contains(&ConcernResponse::Discuss));
    let promise = game.players[0].morale_core.pending_promise.clone();

    let reply = respond_to_concern(&mut game, "cap", ConcernResponse::Discuss).unwrap();

    assert_eq!((reply.trust_before, reply.trust_after), (50, 53));
    assert_eq!(
        game.players[0].morale_core.pending_promise, promise,
        "no new promise"
    );
}

/// Given an answer is given,
/// Then trust moves by the bounded amount, the grievance and morale do not, the answer and the
///      event are written down, and a second answer the same day is refused and changes nothing.
#[test]
fn an_answer_moves_trust_a_little_writes_itself_down_and_is_not_repeatable() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    let issue = game.players[0].morale_core.unresolved_issue.clone();

    let reply = respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();

    assert_eq!((reply.trust_before, reply.trust_after), (50, 52));
    assert!(reply.still_unresolved);
    assert_eq!(
        game.players[0].morale_core.unresolved_issue, issue,
        "words settle nothing"
    );
    assert_eq!(
        game.players[0].morale, 40,
        "a serious grievance allows no lift"
    );
    assert_eq!(game.dynamics.concern_replies.len(), 1);
    assert!(
        game.dynamics
            .events
            .iter()
            .any(|e| e.kind == DynamicsEventKind::ConcernAnswered)
    );

    let before = serde_json::to_string(&game).unwrap();
    assert_eq!(
        respond_to_concern(&mut game, "cap", ConcernResponse::Decline),
        Err(ANSWERED_LATELY)
    );
    assert_eq!(
        serde_json::to_string(&game).unwrap(),
        before,
        "a refusal writes nothing"
    );
    assert!(concern_options(&game, "cap").is_empty());
}

/// Given a concern that is not serious, a player who is not influential, a player of another
///       club and an answer the options do not include,
/// Then each is refused with its own key and nothing is written.
#[test]
fn what_cannot_be_answered_is_refused_without_a_write() {
    let mut mild = captain_with_concern(55, PlayerIssueCategory::PlayingTime);
    let mut newcomer = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    newcomer.teams[0].match_roles.captain = None;
    newcomer.players[0] = arrived(newcomer.players[0].clone(), "2027-02-15");
    let mut elsewhere = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    elsewhere.players[0].team_id = Some("other-club".into());
    let mut discuss_nothing = captain_with_concern(80, PlayerIssueCategory::PlayingTime);

    for (game, response, expected) in [
        (&mut mild, ConcernResponse::Listen, NO_SERIOUS_CONCERN),
        (&mut newcomer, ConcernResponse::Listen, NOT_INFLUENTIAL),
        (&mut elsewhere, ConcernResponse::Listen, NO_SERIOUS_CONCERN),
        (
            &mut discuss_nothing,
            ConcernResponse::Discuss,
            RESPONSE_NOT_AVAILABLE,
        ),
    ] {
        let before = serde_json::to_string(&*game).unwrap();
        assert_eq!(respond_to_concern(game, "cap", response), Err(expected));
        assert_eq!(serde_json::to_string(&*game).unwrap(), before);
    }
}

/// Given a brush-off, then trust falls a little and never below nothing; and the record of
///       answers is bounded to the newest.
#[test]
fn a_brush_off_costs_a_little_trust_and_the_record_is_bounded() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::Morale);
    game.players[0].morale_core.manager_trust = 1;
    let reply = respond_to_concern(&mut game, "cap", ConcernResponse::Decline).unwrap();
    assert_eq!(reply.trust_after, 0);

    for k in 0..30 {
        game.dynamics.record_reply(domain::dynamics::ConcernReply {
            date: format!("2027-01-{:02}", k % 28 + 1),
            player_id: "cap".into(),
            player_name: "CAP".into(),
            response: ConcernResponse::Listen,
            trust_before: 50,
            trust_after: 52,
            still_unresolved: true,
        });
    }
    assert_eq!(
        game.dynamics.concern_replies.len(),
        domain::dynamics::REPLY_LIMIT
    );
}

/// Given a standing grievance that was answered (and trust moved),
/// When the cooldown has passed and the same grievance still stands, months on,
/// Then he is not answerable again and nothing more can be had from it: a hearing moves trust once
///      per grievance, not once a fortnight.
#[test]
fn the_same_grievance_is_answered_once_and_cannot_be_farmed_for_trust() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    assert_eq!(game.players[0].morale_core.manager_trust, 52);

    for days in [ANSWER_COOLDOWN_DAYS, 60, 200, 400] {
        game.clock.current_date += chrono::Duration::days(days);
        assert!(
            concern_options(&game, "cap").is_empty(),
            "still answerable {days} days on"
        );
        let before = serde_json::to_string(&game).unwrap();
        assert_eq!(
            respond_to_concern(&mut game, "cap", ConcernResponse::Discuss),
            Err(ALREADY_ANSWERED)
        );
        assert_eq!(serde_json::to_string(&game).unwrap(), before);
    }
    assert_eq!(game.players[0].morale_core.manager_trust, 52);
}

/// Given a player just answered and then the record of answers filled with other players' answers
///       (more than it keeps),
/// Then he is still locked, and the room still says when he was answered: the lockout is not read
///      from a list that holds twenty.
#[test]
fn many_other_answers_do_not_release_a_lockout() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    let answered_on = game.clock.current_date.format("%Y-%m-%d").to_string();
    for k in 0..(domain::dynamics::REPLY_LIMIT + 5) {
        game.dynamics.record_reply(domain::dynamics::ConcernReply {
            date: format!("2027-02-{:02}", k % 28 + 1),
            player_id: format!("other-{k}"),
            player_name: "OTHER".into(),
            response: ConcernResponse::Listen,
            trust_before: 50,
            trust_after: 52,
            still_unresolved: true,
        });
    }
    assert!(
        !game
            .dynamics
            .concern_replies
            .iter()
            .any(|reply| reply.player_id == "cap"),
        "his answer has left the display history"
    );

    assert_eq!(
        respond_to_concern(&mut game, "cap", ConcernResponse::Listen),
        Err(ANSWERED_LATELY)
    );
    let room = crate::dynamics::room::dressing_room(&game).expect("a room");
    assert_eq!(
        room.concerns[0].answered_on.as_deref(),
        Some(answered_on.as_str())
    );
}

/// Given an answered grievance that is then replaced by a different kind,
/// Then the new one is a new situation and can be answered.
#[test]
fn a_different_grievance_can_be_answered() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    game.players[0].morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::Contract,
        severity: 80,
    });

    assert!(!concern_options(&game, "cap").is_empty());
    assert!(respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok());
}

/// Given an answered grievance that settles (and is seen to settle) and later returns of the same
///       kind,
/// Then it is a new grievance and can be answered.
#[test]
fn a_grievance_that_settled_and_came_back_can_be_answered_again() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    game.players[0].morale_core.unresolved_issue = None;
    game.clock.current_date += chrono::Duration::days(7);
    crate::dynamics::notices::weekly_look(&mut game);
    game.players[0].morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::PlayingTime,
        severity: 80,
    });

    assert!(respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok());
}

/// Given an answered player who leaves the club and comes back, Then the old answer does not bind
///       the new situation.
#[test]
fn a_player_who_left_and_returned_is_a_new_situation() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    game.players[0].team_id = Some("elsewhere".into());
    game.clock.current_date += chrono::Duration::days(7);
    crate::dynamics::notices::weekly_look(&mut game);
    game.players[0].team_id = Some("club".into());

    assert!(game.dynamics.concern_locks.is_empty());
    assert!(respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok());
}

/// Given an answered player and a new appointment at another club (and a return),
/// Then the old club's answers are not carried into the new tenure.
#[test]
fn a_new_appointment_starts_the_locks_afresh() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    game.dynamics.follow("another-club");
    game.dynamics.follow("club");

    assert!(game.dynamics.concern_locks.is_empty());
    assert!(respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok());
}

/// Given an answer chosen on a screen that showed another career, another club or another grievance
///       than the game now holds (a delayed or stale request),
/// Then it is refused with its own key and nothing is written.
#[test]
fn an_answer_meant_for_another_situation_is_refused_without_a_write() {
    let base = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    let seen = ConcernExpectation {
        career_token: base.career_token,
        club_id: "club".into(),
        category: PlayerIssueCategory::PlayingTime,
    };
    for (label, expected) in [
        (
            "another career",
            ConcernExpectation {
                career_token: base.career_token + 1,
                ..seen.clone()
            },
        ),
        (
            "another club",
            ConcernExpectation {
                club_id: "elsewhere".into(),
                ..seen.clone()
            },
        ),
        (
            "another grievance",
            ConcernExpectation {
                category: PlayerIssueCategory::Contract,
                ..seen.clone()
            },
        ),
    ] {
        let mut game = base.clone();
        let before = serde_json::to_string(&game).unwrap();
        assert_eq!(
            respond_to_expected_concern(&mut game, "cap", ConcernResponse::Listen, &expected),
            Err(CONCERN_CHANGED),
            "{label}"
        );
        assert_eq!(serde_json::to_string(&game).unwrap(), before, "{label}");
    }
    let mut game = base.clone();
    assert!(
        respond_to_expected_concern(&mut game, "cap", ConcernResponse::Listen, &seen).is_ok(),
        "the control: what the screen saw is what is answered"
    );
}

/// Given a player answered today, and an ordinary talk with him on the same day (which writes his
///       talk cooldown as "today", as the inbox conversations do),
/// When the next day comes,
/// Then he still cannot be answered: the lockout is the record of answers, not a field the
///      other conversations overwrite.
#[test]
fn an_ordinary_talk_does_not_reopen_an_answered_player() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    game.players[0].morale_core.talk_cooldown_until =
        Some(game.clock.current_date.format("%Y-%m-%d").to_string());
    game.clock.current_date += chrono::Duration::days(1);
    assert!(concern_options(&game, "cap").is_empty());
    assert_eq!(
        respond_to_concern(&mut game, "cap", ConcernResponse::Listen),
        Err(ANSWERED_LATELY)
    );
}

/// Given an explanation to a captain whose concern is about his morale, and another whose concern
///       is about his place,
/// Then the first moves his trust by one and the second by nothing: explaining does not mend a
///      place he is not given.
#[test]
fn an_explanation_helps_a_morale_concern_and_not_a_playing_time_one() {
    let mut morale = captain_with_concern(80, PlayerIssueCategory::Morale);
    let reply = respond_to_concern(&mut morale, "cap", ConcernResponse::Explain).unwrap();
    assert_eq!((reply.trust_before, reply.trust_after), (50, 51));
    let mut place = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    let reply = respond_to_concern(&mut place, "cap", ConcernResponse::Explain).unwrap();
    assert_eq!((reply.trust_before, reply.trust_after), (50, 50));
}

/// Given an answer today, then the day before the cooldown ends,
/// Then he still cannot be answered; and the newest answers are the ones kept when the record fills.
#[test]
fn the_lockout_holds_until_its_last_day_and_the_record_keeps_the_newest() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    game.clock.current_date += chrono::Duration::days(ANSWER_COOLDOWN_DAYS - 1);
    assert!(
        concern_options(&game, "cap").is_empty(),
        "day 13 is still locked"
    );

    for k in 0..25u32 {
        game.dynamics.record_reply(domain::dynamics::ConcernReply {
            date: format!("2027-03-{:02}", k % 28 + 1),
            player_id: "other".into(),
            player_name: "OTHER".into(),
            response: ConcernResponse::Listen,
            trust_before: k as u8,
            trust_after: k as u8,
            still_unresolved: true,
        });
    }
    let kept: Vec<u8> = game
        .dynamics
        .concern_replies
        .iter()
        .map(|r| r.trust_before)
        .collect();
    assert_eq!(kept.len(), domain::dynamics::REPLY_LIMIT);
    assert_eq!(kept.last(), Some(&24), "the newest is kept");
    assert_eq!(
        kept.first(),
        Some(&5),
        "the first five of the twenty-five were dropped"
    );
}

fn reply_on(date: &str, player_id: &str) -> domain::dynamics::ConcernReply {
    domain::dynamics::ConcernReply {
        date: date.into(),
        player_id: player_id.into(),
        player_name: "CAP".into(),
        response: ConcernResponse::Listen,
        trust_before: 50,
        trust_after: 52,
        still_unresolved: true,
    }
}

fn date_of(game: &Game) -> String {
    game.clock.current_date.format("%Y-%m-%d").to_string()
}

/// Given an answered grievance that settles and comes back of the same kind BEFORE the next weekly
///       look (the lock was only ever released by that look),
/// When the days between are ticked,
/// Then it is a new grievance and can be answered: the settling was seen the day it happened.
#[test]
fn a_grievance_that_settled_and_returned_within_the_week_is_new() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    game.players[0].morale_core.unresolved_issue = None;
    game.clock.current_date += chrono::Duration::days(1);
    crate::dynamics::notices::daily_lock_release(&mut game);
    game.clock.current_date += chrono::Duration::days(1);
    game.players[0].morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::PlayingTime,
        severity: 80,
    });

    assert!(respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok());
}

/// Given an answered grievance that never settles,
/// When thirty days are ticked one by one,
/// Then it stays locked and the trust it paid is not paid again: asking the same question over and
///      over farms nothing.
#[test]
fn an_unchanged_grievance_stays_locked_through_daily_ticks() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    respond_to_concern(&mut game, "cap", ConcernResponse::Listen).unwrap();
    let trust = game.players[0].morale_core.manager_trust;
    for _ in 0..30 {
        game.clock.current_date += chrono::Duration::days(1);
        crate::dynamics::notices::daily_lock_release(&mut game);
        assert!(respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_err());
    }
    assert_eq!(game.players[0].morale_core.manager_trust, trust);
}

/// Given a save from before locks existed: an answer is in the record three days ago and no lock
///       was kept,
/// When the manager is about to answer the same standing grievance,
/// Then it is "answered lately" until the cooldown ends, as it was when that answer was given.
#[test]
fn an_answer_given_before_locks_existed_still_counts_for_its_fortnight() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    let three_days_ago = (game.clock.current_date - chrono::Duration::days(3))
        .format("%Y-%m-%d")
        .to_string();
    game.dynamics.follow("club");
    game.dynamics.record_reply(reply_on(&three_days_ago, "cap"));
    assert!(game.dynamics.concern_locks.is_empty());

    assert_eq!(
        respond_to_concern(&mut game, "cap", ConcernResponse::Listen),
        Err(ANSWERED_LATELY)
    );
    assert!(concern_options(&game, "cap").is_empty());

    game.clock.current_date += chrono::Duration::days(12);
    assert!(
        respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok(),
        "after its fortnight the old answer binds no more"
    );
}

/// Given a save whose record holds an answer from before locks were tracked, for a grievance that
///       has since settled and returned, after locks began to be tracked,
/// Then the old answer does not bind the new grievance: only answers older than the tracking count.
#[test]
fn locks_tracked_from_a_day_make_older_answers_legacy_and_newer_ones_not() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    game.dynamics.follow("club");
    crate::dynamics::notices::daily_lock_release(&mut game);
    assert_eq!(game.dynamics.locks_since, date_of(&game));
    // An answer recorded after tracking began, whose lock was released as the grievance settled.
    game.clock.current_date += chrono::Duration::days(2);
    game.dynamics.record_reply(reply_on(&date_of(&game), "cap"));

    assert!(
        respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok(),
        "a reply the lock regime recorded and later released is not a legacy answer"
    );
}

/// Given locks tracked from today (the day the first daily look set), and an answer in the record
///       dated three days before it,
/// When the manager is about to answer the same standing grievance,
/// Then it is "answered lately" (the rule real old saves meet: tracking starts after their answer),
///      and it ends with its fortnight, to the day.
#[test]
fn an_answer_older_than_the_tracking_binds_for_its_fortnight_to_the_day() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    game.dynamics.follow("club");
    let answered = (game.clock.current_date - chrono::Duration::days(3))
        .format("%Y-%m-%d")
        .to_string();
    game.dynamics.record_reply(reply_on(&answered, "cap"));
    crate::dynamics::notices::daily_lock_release(&mut game);
    assert_eq!(game.dynamics.locks_since, date_of(&game));

    assert_eq!(
        respond_to_concern(&mut game, "cap", ConcernResponse::Listen),
        Err(ANSWERED_LATELY)
    );
    // Day 13 after the answer: still lately. Day 14: the fortnight is over.
    game.clock.current_date += chrono::Duration::days(10);
    assert_eq!(
        respond_to_concern(&mut game, "cap", ConcernResponse::Listen),
        Err(ANSWERED_LATELY)
    );
    game.clock.current_date += chrono::Duration::days(1);
    assert!(respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok());
}

/// Given an answer dated exactly on the day tracking began,
/// Then it is the lock regime's own (not a legacy answer) and the lock decides.
#[test]
fn an_answer_dated_on_the_tracking_day_is_not_a_legacy_answer() {
    let mut game = captain_with_concern(80, PlayerIssueCategory::PlayingTime);
    game.dynamics.follow("club");
    crate::dynamics::notices::daily_lock_release(&mut game);
    game.dynamics.record_reply(reply_on(&date_of(&game), "cap"));
    assert!(game.dynamics.concern_locks.is_empty());

    assert!(respond_to_concern(&mut game, "cap", ConcernResponse::Listen).is_ok());
}
