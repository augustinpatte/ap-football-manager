//! Scenario tests for the manager's words: every occasion, its refusals, and what it does and
//! does not change. Each test is one Given/When/Then scenario.

use chrono::{TimeZone, Utc};
use domain::interactions::{Choice, InteractionKind, ReactionBand};
use domain::league::{
    Fixture, FixtureCompetition, FixtureStatus, League, MatchResult, StandingEntry,
};
use domain::manager::Manager;
use domain::player::{
    Player, PlayerAttributes, PlayerIssue, PlayerIssueCategory, Position, SquadRole,
};
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;

use super::live::{HalfTime, LiveFacts};
use super::{commit_in, offer_in, Request};

const TODAY: &str = "2025-06-15";

fn attributes() -> PlayerAttributes {
    PlayerAttributes {
        pace: 65,
        stamina: 65,
        strength: 65,
        agility: 65,
        passing: 65,
        shooting: 65,
        tackling: 65,
        dribbling: 65,
        defending: 65,
        positioning: 65,
        vision: 65,
        decisions: 65,
        composure: 65,
        aggression: 50,
        teamwork: 65,
        leadership: 50,
        handling: 20,
        reflexes: 20,
        aerial: 60,
    }
}

fn player(id: &str, team: &str, role: SquadRole) -> Player {
    let mut p = Player::new(
        id.into(),
        id.into(),
        id.into(),
        "1995-01-01".into(),
        "England".into(),
        Position::Midfielder,
        attributes(),
    );
    p.team_id = Some(team.into());
    p.squad_role = role;
    p.morale = 60;
    p.ovr = 70;
    p
}

fn stats() -> domain::league::CompactTeamMatchStats {
    domain::league::CompactTeamMatchStats {
        possession_pct: 50,
        shots: 10,
        shots_on_target: 4,
        fouls: 8,
        corners: 3,
        yellow_cards: 1,
        red_cards: 0,
    }
}

fn fixture(id: &str, date: &str, home: &str, away: &str, score: Option<(u8, u8)>) -> Fixture {
    Fixture {
        postponement: None,
        id: id.into(),
        competition_id: "league1".into(),
        matchday: 1,
        date: date.into(),
        home_team_id: home.into(),
        away_team_id: away.into(),
        competition: FixtureCompetition::League,
        status: if score.is_some() {
            FixtureStatus::Completed
        } else {
            FixtureStatus::Scheduled
        },
        result: score.map(|(h, a)| MatchResult {
            home_goals: h,
            away_goals: a,
            ..Default::default()
        }),
    }
}

/// "team1" (the manager's, 16 registered seniors p0..p15, one academy player, one loanee out) and
/// "team2". `results` are matches already played, as (date, goals for, goals against).
fn career(results: &[(&str, u8, u8)]) -> Game {
    let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
    let mut manager = Manager::new(
        "m".into(),
        "Test".into(),
        "Manager".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire("team1".into());
    let team = |id: &str| {
        Team::new(
            id.into(),
            id.into(),
            "TST".into(),
            "England".into(),
            "Town".into(),
            "Ground".into(),
            30_000,
        )
    };
    let mut players: Vec<Player> = (0..16)
        .map(|i| player(&format!("p{i}"), "team1", SquadRole::Senior))
        .collect();
    players.push(player("youth", "team1", SquadRole::Youth));
    players.push(player("loanee", "team2", SquadRole::Senior));
    players.extend((0..14).map(|i| player(&format!("o{i}"), "team2", SquadRole::Senior)));
    let mut fixtures: Vec<Fixture> = results
        .iter()
        .enumerate()
        .map(|(i, (date, f, a))| {
            fixture(
                &format!("played{i}"),
                date,
                "team1",
                "team2",
                Some((*f, *a)),
            )
        })
        .collect();
    fixtures.push(fixture("today", TODAY, "team1", "team2", None));
    let league = League {
        id: "league1".into(),
        name: "League".into(),
        season: 1,
        fixtures,
        standings: vec![
            StandingEntry::new("team1".into()),
            StandingEntry::new("team2".into()),
        ],
        ..League::default()
    };
    let mut game = Game::new(
        clock,
        manager,
        vec![team("team1"), team("team2")],
        players,
        vec![],
        vec![],
    );
    game.competitions = vec![league];
    game
}

fn request(kind: InteractionKind) -> Request {
    Request {
        kind,
        competition_id: None,
        fixture_id: None,
    }
}

fn fixture_request(kind: InteractionKind, fixture_id: &str) -> Request {
    Request {
        kind,
        competition_id: Some("league1".into()),
        fixture_id: Some(fixture_id.into()),
    }
}

fn pick(topic: &str, option: &str) -> Vec<Choice> {
    vec![Choice {
        topic: topic.into(),
        option: option.into(),
    }]
}

fn morale(game: &Game) -> Vec<(String, u8)> {
    game.players
        .iter()
        .map(|p| (p.id.clone(), p.morale))
        .collect()
}

fn three_defeats() -> Game {
    career(&[
        ("2025-06-05", 0, 1),
        ("2025-06-08", 0, 2),
        ("2025-06-11", 1, 2),
    ])
}

fn topics_of(game: &Game, live: Option<&LiveFacts>, request: &Request) -> Vec<String> {
    offer_in(game, live, request)
        .topics
        .into_iter()
        .map(|t| t.id)
        .collect()
}

/// Given three defeats in the last week and no other news
/// When the manager looks at what a meeting could be about
/// Then a poor run is offered, a good run is not, and the generic topic is always there.
#[test]
fn a_meeting_offers_only_the_topics_the_career_justifies() {
    let game = three_defeats();
    let topics = topics_of(&game, None, &request(InteractionKind::TeamMeeting));
    assert!(topics.contains(&"poorRun".to_string()), "{topics:?}");
    assert!(topics.contains(&"focus".to_string()));
    assert!(!topics.contains(&"goodRun".to_string()));
    assert!(!topics.contains(&"ambition".to_string()));
}

/// Given a career with no matches played
/// Then no form is invented: only the generic topic is offered.
#[test]
fn no_form_is_invented_from_no_matches() {
    let game = career(&[]);
    assert_eq!(
        topics_of(&game, None, &request(InteractionKind::TeamMeeting)),
        vec!["focus".to_string()]
    );
}

/// Given a meeting held
/// When the same call is made again
/// Then the first outcome comes back and nothing moves a second time.
#[test]
fn a_meeting_applies_once_however_often_it_is_asked() {
    let mut game = three_defeats();
    let (first, changed) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .unwrap();
    assert!(changed && !first.already_held);
    let after_first = morale(&game);
    let ledger = game.interactions.records.len();

    let (second, changed) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .unwrap();

    assert!(!changed && second.already_held);
    assert_eq!(morale(&game), after_first);
    assert_eq!(game.interactions.records.len(), ledger);
    assert_eq!(second.positive, first.positive);
}

/// Given a request for an option the occasion does not offer, a topic it does not justify, or two
/// choices for one talk
/// Then it is refused and nothing at all has changed.
#[test]
fn an_invalid_choice_changes_nothing() {
    let mut game = three_defeats();
    let before = morale(&game);
    for (bad, reason) in [
        (pick("poorRun", "blame"), "optionNotOffered"),
        (pick("goodRun", "praise"), "topicNotOffered"),
        (pick("nowhere", "believe"), "topicNotOffered"),
        (
            vec![
                pick("poorRun", "believe")[0].clone(),
                pick("focus", "encourage")[0].clone(),
            ],
            "oneChoice",
        ),
        // An empty answer is a mistake, not a decline: it must not burn the occasion.
        (Vec::new(), "oneChoice"),
    ] {
        let result = commit_in(
            &mut game,
            None,
            &request(InteractionKind::TeamMeeting),
            &bad,
            false,
        );
        assert_eq!(
            result.err().as_deref(),
            Some(format!("be.error.interaction.{reason}").as_str()),
            "{bad:?}"
        );
    }
    assert_eq!(morale(&game), before);
    assert!(game.interactions.records.is_empty());
}

/// Given a meeting held today
/// When another is asked for the next day, then on the seventh
/// Then the first is refused with the days left and the second is allowed.
#[test]
fn meetings_wait_seven_days() {
    let mut game = three_defeats();
    commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .unwrap();

    game.clock.current_date += chrono::Duration::days(1);
    let next_day = offer_in(&game, None, &request(InteractionKind::TeamMeeting));
    assert!(!next_day.available);
    let reason = next_day.unavailable.expect("a reason");
    assert_eq!((reason.key.as_str(), reason.days), ("cooldown", Some(6)));
    assert!(commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("focus", "encourage"),
        false
    )
    .is_err());

    game.clock.current_date += chrono::Duration::days(6);
    assert!(offer_in(&game, None, &request(InteractionKind::TeamMeeting)).available);
}

/// Given a meeting a v076 save recorded under the old, club-less key, today
/// When the manager looks at the meeting, and asks for it again
/// Then it is shown as held and applies nothing a second time: the upgrade did not reopen the day.
#[test]
fn a_meeting_recorded_before_clubs_were_kept_still_stands_for_its_day() {
    let mut game = three_defeats();
    game.interactions
        .record(domain::interactions::InteractionRecord {
            key: format!("meeting:{TODAY}"),
            club_id: String::new(),
            kind: InteractionKind::TeamMeeting,
            date: TODAY.into(),
            trigger: String::new(),
            choices: pick("poorRun", "believe"),
            skipped: false,
            reactions: vec![],
            mood: 1,
            match_effect: None,
        });
    let before = morale(&game);

    let offered = offer_in(&game, None, &request(InteractionKind::TeamMeeting));
    assert!(offered.held.is_some() && !offered.available);
    let (second, changed) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .unwrap();
    assert!(!changed && second.already_held);
    assert_eq!(morale(&game), before);
    assert_eq!(game.interactions.records.len(), 1);
}

/// Given a meeting held with one club's squad, and the manager takes another club's job the same day
/// When he asks for a meeting at his new club
/// Then the old club's record neither stands for it ("already held", with the old squad's
/// reactions) nor starts its cooldown, and the meeting reaches the new club's players only.
#[test]
fn a_meeting_at_the_previous_club_neither_blocks_nor_is_shown_at_the_new_one() {
    let mut game = three_defeats();
    commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .unwrap();
    let old_club_morale = morale(&game);
    game.manager.hire("team2".into());

    let offered = offer_in(&game, None, &request(InteractionKind::TeamMeeting));
    assert!(
        offered.held.is_none(),
        "the new squad was shown the old club's record"
    );
    assert!(offered.available, "{:?}", offered.unavailable);

    let topic = offered.topics.first().expect("a topic");
    let choice = pick(&topic.id, &topic.options[0]);
    let (outcome, changed) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &choice,
        false,
    )
    .unwrap();
    assert!(changed && !outcome.already_held);
    // The positive control: the new club's players did hear it, so the negative below is not
    // satisfied by an empty list.
    assert!(
        outcome
            .reactions
            .iter()
            .any(|r| r.player_id.starts_with('o')),
        "the new club's players heard nothing: {:?}",
        outcome.reactions
    );
    assert!(
        outcome
            .reactions
            .iter()
            .all(|r| !r.player_id.starts_with('p')),
        "the old club's players heard the new club's meeting"
    );
    let old_squad_unchanged = morale(&game)
        .into_iter()
        .filter(|(id, _)| id.starts_with('p'))
        .eq(old_club_morale
            .into_iter()
            .filter(|(id, _)| id.starts_with('p')));
    assert!(old_squad_unchanged);
    assert_eq!(game.interactions.records.len(), 2);
}

/// Given a meeting held, and then a heavy defeat the meeting was not about
/// When the manager asks again the next day
/// Then he may, about that defeat alone, once.
#[test]
fn a_new_heavy_defeat_allows_one_limited_exception() {
    let mut game = career(&[("2025-06-10", 1, 1)]);
    commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("focus", "encourage"),
        false,
    )
    .unwrap();
    game.clock.current_date += chrono::Duration::days(1);
    game.competitions[0].fixtures.push(fixture(
        "rout",
        "2025-06-16",
        "team1",
        "team2",
        Some((0, 4)),
    ));

    let topics = topics_of(&game, None, &request(InteractionKind::TeamMeeting));
    assert_eq!(topics, vec!["heavyDefeat".to_string()]);
    commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("heavyDefeat", "reset"),
        false,
    )
    .unwrap();

    game.clock.current_date += chrono::Duration::days(1);
    assert!(
        !offer_in(&game, None, &request(InteractionKind::TeamMeeting)).available,
        "the same defeat is not a reason twice"
    );
}

fn legacy_meeting(date: &str) -> domain::interactions::InteractionRecord {
    domain::interactions::InteractionRecord {
        key: format!("meeting:{date}"),
        club_id: String::new(),
        kind: InteractionKind::TeamMeeting,
        date: date.into(),
        trigger: String::new(),
        choices: pick("focus", "encourage"),
        skipped: false,
        reactions: vec![],
        mood: 0,
        match_effect: None,
    }
}

/// Given a meeting a v076 save recorded under the club-less key, three days ago (inside the
///   cooldown), and a heavy defeat since
/// When the manager is offered a meeting, and commits the one offered
/// Then the offer is the limited exception, about that defeat alone; the commit takes effect once
///   under the club's own key; and asking again the same day is answered "held" and changes nothing.
///   The old record's cooldown binds a meeting with no defeat, and the exception ends it.
#[test]
fn a_pre_club_meeting_still_sets_the_cooldown_and_the_defeat_exception_opens_one_meeting() {
    let mut game = career(&[("2025-06-12", 1, 1)]);
    game.interactions.record(legacy_meeting("2025-06-12"));
    // Without a defeat the legacy record binds him, as a recorded one would.
    let blocked = offer_in(&game, None, &request(InteractionKind::TeamMeeting));
    assert!(!blocked.available, "{:?}", blocked.unavailable);

    game.competitions[0].fixtures.push(fixture(
        "rout",
        "2025-06-14",
        "team1",
        "team2",
        Some((0, 4)),
    ));
    let offered = offer_in(&game, None, &request(InteractionKind::TeamMeeting));
    assert!(offered.available, "{:?}", offered.unavailable);
    let ids: Vec<&str> = offered.topics.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["heavyDefeat"]);

    let (outcome, changed) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("heavyDefeat", "reset"),
        false,
    )
    .unwrap();
    assert!(changed && !outcome.already_held);
    assert_eq!(outcome.key, format!("meeting:team1:{TODAY}"));
    assert_eq!(game.interactions.records.len(), 2);

    let again = offer_in(&game, None, &request(InteractionKind::TeamMeeting));
    assert!(again.held.is_some() && !again.available);
    let (second, changed_again) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("heavyDefeat", "reset"),
        false,
    )
    .unwrap();
    assert!(!changed_again && second.already_held);
    assert_eq!(game.interactions.records.len(), 2);
}

/// Given the exception meeting itself was held under the old key (a v076 save, today)
/// Then the offer and the commit agree: held, nothing applied twice, no second record.
#[test]
fn a_defeat_exception_held_under_the_old_key_is_held_for_offer_and_commit_alike() {
    let mut game = career(&[("2025-06-12", 1, 1)]);
    game.interactions.record(legacy_meeting("2025-06-12"));
    game.competitions[0].fixtures.push(fixture(
        "rout",
        "2025-06-14",
        "team1",
        "team2",
        Some((0, 4)),
    ));
    let mut exception = legacy_meeting(TODAY);
    exception.choices = pick("heavyDefeat", "reset");
    game.interactions.record(exception);
    let before = morale(&game);

    let offered = offer_in(&game, None, &request(InteractionKind::TeamMeeting));
    assert!(offered.held.is_some() && !offered.available);
    let (outcome, changed) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("heavyDefeat", "reset"),
        false,
    )
    .unwrap();
    assert!(!changed && outcome.already_held);
    assert_eq!(morale(&game), before);
    assert_eq!(game.interactions.records.len(), 2);
}

/// Given the manager backs out of a meeting
/// Then nothing is recorded and nobody is affected: it can still be held.
#[test]
fn backing_out_of_a_meeting_uses_nothing_up() {
    let mut game = three_defeats();
    let before = morale(&game);
    let (outcome, changed) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &[],
        true,
    )
    .unwrap();
    assert!(outcome.skipped && !changed);
    assert_eq!(morale(&game), before);
    assert!(game.interactions.records.is_empty());
    assert!(offer_in(&game, None, &request(InteractionKind::TeamMeeting)).available);
}

/// Given a match about to be played
/// When a meeting is asked for during it
/// Then it is refused: a meeting is outside a match.
#[test]
fn no_meeting_during_a_match() {
    let game = three_defeats();
    let live = LiveFacts {
        competition_id: "league1".into(),
        fixture_id: "today".into(),
        spectator: false,
        before_kickoff: false,
        half_time: None,
    };
    let offer = offer_in(&game, Some(&live), &request(InteractionKind::TeamMeeting));
    assert_eq!(
        offer.unavailable.map(|u| u.key),
        Some("matchInProgress".to_string())
    );
}

/// Given a talk with players of the squad, the academy and a loan
/// Then only the registered seniors of the club hear a meeting.
#[test]
fn a_meeting_is_heard_by_the_registered_seniors_only() {
    let mut game = three_defeats();
    let (outcome, _) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .unwrap();
    let heard: Vec<&str> = outcome
        .reactions
        .iter()
        .map(|r| r.player_id.as_str())
        .collect();
    assert_eq!(heard.len(), 16);
    assert!(
        !heard.contains(&"youth")
            && !heard.contains(&"loanee")
            && !heard.iter().any(|id| id.starts_with('o'))
    );
    let youth = game.players.iter().find(|p| p.id == "youth").unwrap();
    assert_eq!(youth.morale, 60);
}

fn pre_match_request() -> Request {
    fixture_request(InteractionKind::PreMatchTalk, "today")
}

/// Given today's match
/// When a pre-match talk is held
/// Then it is about this match, once, and a skip closes it without effect.
#[test]
fn a_pre_match_talk_is_about_this_match_and_once() {
    let mut game = three_defeats();
    let topics = topics_of(&game, None, &pre_match_request());
    assert_eq!(topics, vec!["even".to_string()]);
    commit_in(
        &mut game,
        None,
        &pre_match_request(),
        &pick("even", "ownGame"),
        false,
    )
    .unwrap();
    let after = morale(&game);
    let (again, changed) = commit_in(
        &mut game,
        None,
        &pre_match_request(),
        &pick("even", "intensity"),
        false,
    )
    .unwrap();
    assert!(again.already_held && !changed);
    assert_eq!(morale(&game), after);
}

/// Given a match that is not today's, one of another club, or one already played
/// Then a pre-match talk is refused for each of them.
#[test]
fn a_pre_match_talk_needs_a_match_due_today_and_unplayed() {
    let mut game = three_defeats();
    game.competitions[0]
        .fixtures
        .push(fixture("later", "2025-06-20", "team1", "team2", None));
    game.competitions[0]
        .fixtures
        .push(fixture("elsewhere", TODAY, "team2", "team3", None));
    for (id, reason) in [
        ("later", "notDue"),
        ("elsewhere", "notParticipant"),
        ("played0", "alreadyPlayed"),
        ("ghost", "noMatch"),
    ] {
        let offer = offer_in(
            &game,
            None,
            &fixture_request(InteractionKind::PreMatchTalk, id),
        );
        assert_eq!(
            offer.unavailable.map(|u| u.key),
            Some(reason.to_string()),
            "{id}"
        );
    }
}

/// Given the match has kicked off, or the manager is only watching
/// Then a pre-match talk is refused.
#[test]
fn no_pre_match_talk_once_the_match_is_under_way_or_for_a_spectator() {
    let game = three_defeats();
    let mut live = LiveFacts {
        competition_id: "league1".into(),
        fixture_id: "today".into(),
        spectator: false,
        before_kickoff: false,
        half_time: None,
    };
    assert_eq!(
        offer_in(&game, Some(&live), &pre_match_request())
            .unavailable
            .map(|u| u.key),
        Some("matchInProgress".into())
    );
    live.before_kickoff = true;
    live.spectator = true;
    assert_eq!(
        offer_in(&game, Some(&live), &pre_match_request())
            .unavailable
            .map(|u| u.key),
        Some("spectator".into())
    );
    live.spectator = false;
    assert!(offer_in(&game, Some(&live), &pre_match_request()).available);
}

fn half_time_live(goals_for: u32, goals_against: u32, present: &[&str]) -> LiveFacts {
    LiveFacts {
        competition_id: "league1".into(),
        fixture_id: "today".into(),
        spectator: false,
        before_kickoff: false,
        half_time: Some(HalfTime {
            goals_for,
            goals_against,
            present: present.iter().map(|s| (*s).to_string()).collect(),
        }),
    }
}

/// Given a match stopped at half time, with the academy player and the loanee not in the squad
/// Then the talk reads the score and reaches only registered seniors in the dressing room.
#[test]
fn a_half_time_talk_reads_the_score_and_reaches_only_those_present() {
    let mut game = three_defeats();
    let live = half_time_live(0, 1, &["p0", "p1", "p2", "youth", "loanee"]);
    let request = request(InteractionKind::HalfTimeTalk);
    assert_eq!(
        topics_of(&game, Some(&live), &request),
        vec!["behind".to_string()]
    );
    let (outcome, _) = commit_in(
        &mut game,
        Some(&live),
        &request,
        &pick("behind", "patient"),
        false,
    )
    .unwrap();
    let mut heard: Vec<&str> = outcome
        .reactions
        .iter()
        .map(|r| r.player_id.as_str())
        .collect();
    heard.sort_unstable();
    assert_eq!(heard, vec!["p0", "p1", "p2"]);
    assert_eq!(
        game.players.iter().find(|p| p.id == "p9").unwrap().morale,
        60,
        "an absent player is untouched"
    );
}

/// Given no match at half time, a spectator, or a request naming another fixture
/// Then there is no half-time talk.
#[test]
fn a_half_time_talk_is_only_for_the_managers_match_at_half_time() {
    let game = three_defeats();
    let none = offer_in(&game, None, &request(InteractionKind::HalfTimeTalk));
    assert_eq!(none.unavailable.map(|u| u.key), Some("notHalfTime".into()));
    let mut spectating = half_time_live(0, 0, &["p0"]);
    spectating.spectator = true;
    assert_eq!(
        offer_in(
            &game,
            Some(&spectating),
            &request(InteractionKind::HalfTimeTalk)
        )
        .unavailable
        .map(|u| u.key),
        Some("spectator".into())
    );
    let other = Request {
        kind: InteractionKind::HalfTimeTalk,
        competition_id: Some("league1".into()),
        fixture_id: Some("another".into()),
    };
    assert_eq!(
        offer_in(&game, Some(&half_time_live(0, 0, &["p0"])), &other)
            .unavailable
            .map(|u| u.key),
        Some("notHalfTime".into())
    );
}

/// Given a played match with marks for some of the squad
/// Then the post-match talk reads the result against what was expected and reaches those who played.
#[test]
fn a_post_match_talk_reaches_those_who_played() {
    let mut game = career(&[("2025-06-15", 3, 0)]);
    game.competitions[0].fixtures.retain(|f| f.id != "today");
    let report = domain::league::CompactMatchReport {
        total_minutes: 90,
        extra_time_played: None,
        home_stats: stats(),
        away_stats: stats(),
        events: vec![],
        player_ratings: [("p0".to_string(), 8.1_f32), ("p1".to_string(), 6.0_f32)]
            .into_iter()
            .collect(),
    };
    game.competitions[0].fixtures[0]
        .result
        .as_mut()
        .unwrap()
        .report = Some(report);
    let request = fixture_request(InteractionKind::PostMatchTalk, "played0");
    assert_eq!(
        topics_of(&game, None, &request),
        vec!["winExpected".to_string()]
    );
    let (outcome, _) = commit_in(
        &mut game,
        None,
        &request,
        &pick("winExpected", "praise"),
        false,
    )
    .unwrap();
    assert_eq!(outcome.reactions.len(), 2);
}

/// Given a match played a week ago
/// Then it is too late to talk about it.
#[test]
fn a_post_match_talk_is_for_the_match_just_played() {
    let game = career(&[("2025-06-01", 1, 0)]);
    let offer = offer_in(
        &game,
        None,
        &fixture_request(InteractionKind::PostMatchTalk, "played0"),
    );
    assert_eq!(offer.unavailable.map(|u| u.key), Some("tooLate".into()));
}

fn rated_match() -> Game {
    let mut game = career(&[("2025-06-15", 0, 2)]);
    game.competitions[0].fixtures.retain(|f| f.id != "today");
    let report = domain::league::CompactMatchReport {
        total_minutes: 90,
        extra_time_played: None,
        home_stats: stats(),
        away_stats: stats(),
        events: vec![],
        player_ratings: [
            ("p0".to_string(), 7.8_f32),
            ("p1".to_string(), 5.2_f32),
            ("p2".to_string(), 6.5_f32),
        ]
        .into_iter()
        .collect(),
    };
    game.competitions[0].fixtures[0]
        .result
        .as_mut()
        .unwrap()
        .report = Some(report);
    game
}

fn post_press() -> Request {
    fixture_request(InteractionKind::PostMatchPress, "played0")
}

/// Given a lost match in which one player was poor
/// Then the player question is about him, chosen by the backend, and the same every time.
#[test]
fn the_player_the_press_asks_about_is_chosen_by_the_backend() {
    let game = rated_match();
    let offer = offer_in(&game, None, &post_press());
    let focus = offer
        .topics
        .iter()
        .find(|t| t.id == "player_focus")
        .expect("a player question");
    assert_eq!(focus.target_player_id.as_deref(), Some("p1"));
    let again = offer_in(&game, None, &post_press());
    assert_eq!(
        again
            .topics
            .iter()
            .find(|t| t.id == "player_focus")
            .unwrap()
            .target_player_id,
        focus.target_player_id
    );
}

/// Given a press conference with answers that are not options of the questions asked
/// Then it is refused and nothing moves.
#[test]
fn a_press_conference_takes_only_the_answers_it_offered() {
    let mut game = rated_match();
    let before = morale(&game);
    for (bad, reason) in [
        // a win-only answer after a defeat
        (pick("result", "humble"), "optionNotOffered"),
        (pick("player_focus", "ambitious"), "optionNotOffered"),
        (pick("invented", "praise"), "topicNotOffered"),
        (
            vec![
                pick("result", "accept")[0].clone(),
                pick("result", "defiant")[0].clone(),
            ],
            "topicRepeated",
        ),
    ] {
        let result = commit_in(&mut game, None, &post_press(), &bad, false);
        assert_eq!(
            result.err().as_deref(),
            Some(format!("be.error.interaction.{reason}").as_str()),
            "{bad:?}"
        );
    }
    assert_eq!(morale(&game), before);
    assert!(game.news.is_empty());
}

/// Given a held press conference
/// Then it files one article, once, and a second call neither moves morale nor files another.
#[test]
fn a_press_conference_is_held_once_and_files_one_article() {
    let mut game = rated_match();
    let answers = vec![
        pick("result", "accept")[0].clone(),
        pick("fans", "apologize")[0].clone(),
    ];
    commit_in(&mut game, None, &post_press(), &answers, false).unwrap();
    let after = morale(&game);
    assert_eq!(game.news.len(), 1);
    let (again, changed) = commit_in(&mut game, None, &post_press(), &answers, false).unwrap();
    assert!(again.already_held && !changed);
    assert_eq!(game.news.len(), 1);
    assert_eq!(morale(&game), after);
}

/// Given a poor performer and a good one
/// When the manager criticises the poor one publicly versus the good one
/// Then the consequence follows how each played: unfair criticism hurts more than a deserved one.
#[test]
fn a_public_verdict_on_a_player_is_judged_on_how_he_played() {
    // The same man, the same words, the same game seed: only how he played differs. At 5.2 he is
    // the worst of the day and the question is about him; at 7.9 he is the best and it is again.
    let change_in_morale = |mark: f32| {
        let mut game = rated_match();
        game.competitions[0].fixtures[0]
            .result
            .as_mut()
            .unwrap()
            .report
            .as_mut()
            .unwrap()
            .player_ratings
            .insert("p1".into(), mark);
        let focus = offer_in(&game, None, &post_press())
            .topics
            .into_iter()
            .find(|t| t.id == "player_focus")
            .unwrap()
            .target_player_id;
        assert_eq!(focus.as_deref(), Some("p1"), "mark {mark}");
        let before = game.players.iter().find(|p| p.id == "p1").unwrap().morale;
        commit_in(
            &mut game,
            None,
            &post_press(),
            &pick("player_focus", "demanding"),
            false,
        )
        .unwrap();
        i32::from(game.players.iter().find(|p| p.id == "p1").unwrap().morale) - i32::from(before)
    };
    let deserved = change_in_morale(5.2);
    let unfair = change_in_morale(7.9);
    assert!(unfair < deserved, "unfair {unfair}, deserved {deserved}");
}

/// Given a player carrying a serious unresolved grievance
/// Then no talk, however apt, lifts his morale: words do not cure it.
#[test]
fn words_do_not_cure_a_serious_grievance() {
    for seed in 0..30 {
        let mut game = three_defeats();
        game.seed = seed;
        let p = game.players.iter_mut().find(|p| p.id == "p3").unwrap();
        p.morale_core.unresolved_issue = Some(PlayerIssue {
            category: PlayerIssueCategory::Morale,
            severity: 80,
        });
        commit_in(
            &mut game,
            None,
            &request(InteractionKind::TeamMeeting),
            &pick("poorRun", "believe"),
            false,
        )
        .unwrap();
        assert!(
            game.players.iter().find(|p| p.id == "p3").unwrap().morale <= 60,
            "seed {seed}"
        );
    }
}

fn mean_change(
    game_seed_range: std::ops::Range<u64>,
    topic: &str,
    option: &str,
    build: fn() -> Game,
) -> (f64, usize, usize) {
    let (mut total, mut ups, mut downs, mut n) = (0.0, 0, 0, 0.0);
    for seed in game_seed_range {
        let mut game = build();
        game.seed = seed;
        let before = morale(&game);
        commit_in(
            &mut game,
            None,
            &request(InteractionKind::TeamMeeting),
            &pick(topic, option),
            false,
        )
        .unwrap();
        for ((_, was), p) in before.iter().zip(game.players.iter()) {
            let d = i32::from(p.morale) - i32::from(*was);
            if p.team_id.as_deref() == Some("team1") && p.squad_role == SquadRole::Senior {
                total += f64::from(d);
                n += 1.0;
                ups += usize::from(d > 0);
                downs += usize::from(d < 0);
            }
        }
    }
    (total / n, ups, downs)
}

/// Given the same bad run
/// When an apt word and a misjudged one are each given across many seeds
/// Then the apt one is better on average, neither is a guaranteed boost or penalty, and every
/// figure stays on the modest scale.
#[test]
fn an_apt_word_beats_a_misjudged_one_on_average_without_being_guaranteed() {
    // heavyDefeat: "reset" is apt, "blame" is misjudged. The topic needs a heavy defeat.
    fn rout() -> Game {
        career(&[("2025-06-14", 0, 4)])
    }
    let (apt, apt_up, apt_down) = mean_change(0..40, "heavyDefeat", "reset", rout);
    let (bad, bad_up, bad_down) = mean_change(0..40, "heavyDefeat", "blame", rout);
    assert!(apt > bad + 0.5, "apt {apt:.2}, misjudged {bad:.2}");
    assert!(
        apt_down > 0 && bad_up > 0,
        "neither is guaranteed: apt down {apt_down}, misjudged up {bad_up}"
    );
    assert!(apt_up > apt_down && bad_down > bad_up);
    assert!(apt.abs() <= 5.0 && bad.abs() <= 5.0);
}

/// Given the manager has already spoken and been questioned lately
/// Then the next occasion moves the squad less: stacking is not a way to farm mood.
#[test]
fn stacking_interactions_does_not_farm_morale() {
    let total_for = |prior: usize| {
        let mut sum = 0.0;
        for seed in 0..40u64 {
            let mut game = rated_match();
            game.seed = seed;
            for i in 0..prior {
                game.interactions
                    .records
                    .push(domain::interactions::InteractionRecord {
                        key: format!("earlier{i}"),
                        club_id: String::new(),
                        kind: InteractionKind::TeamMeeting,
                        date: TODAY.into(),
                        trigger: String::new(),
                        choices: vec![],
                        skipped: false,
                        reactions: vec![],
                        mood: 0,
                        match_effect: None,
                    });
            }
            let before: i32 = game.players.iter().map(|p| i32::from(p.morale)).sum();
            let request = fixture_request(InteractionKind::PostMatchTalk, "played0");
            commit_in(
                &mut game,
                None,
                &request,
                &pick("lossExpected", "heads"),
                false,
            )
            .ok();
            let request2 = fixture_request(InteractionKind::PostMatchTalk, "played0");
            let _ = request2;
            let after: i32 = game.players.iter().map(|p| i32::from(p.morale)).sum();
            sum += f64::from(after - before);
        }
        sum
    };
    // topic for a 0-2 defeat to an equal side is lossExpected.
    let fresh = total_for(0);
    let worn = total_for(3);
    assert!(worn.abs() < fresh.abs(), "worn {worn}, fresh {fresh}");
}

/// Given morale at its bounds
/// Then no talk takes it past them.
#[test]
fn morale_never_leaves_its_bounds() {
    for seed in 0..30u64 {
        let mut game = three_defeats();
        game.seed = seed;
        for (i, p) in game
            .players
            .iter_mut()
            .filter(|p| p.team_id.as_deref() == Some("team1"))
            .enumerate()
        {
            p.morale = if i % 2 == 0 { 100 } else { 10 };
        }
        commit_in(
            &mut game,
            None,
            &request(InteractionKind::TeamMeeting),
            &pick("poorRun", "believe"),
            false,
        )
        .unwrap();
        assert!(game.players.iter().all(|p| (10..=100).contains(&p.morale)));
    }
}

/// Given the same career and the same choice
/// Then the outcome is the same: a reload and retry cannot reroll it.
#[test]
fn the_same_occasion_and_choice_always_land_the_same_way() {
    let run = || {
        let mut game = three_defeats();
        commit_in(
            &mut game,
            None,
            &request(InteractionKind::TeamMeeting),
            &pick("poorRun", "demand"),
            false,
        )
        .unwrap();
        morale(&game)
    };
    assert_eq!(run(), run());
}

/// Given a reaction recorded
/// Then what the squad is shown is a band, and the record carries no morale figure.
#[test]
fn what_is_shown_is_how_the_room_felt_not_a_figure() {
    let mut game = three_defeats();
    let (outcome, _) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .unwrap();
    assert_eq!(
        outcome.positive + outcome.neutral + outcome.negative,
        outcome.reactions.len()
    );
    assert!(outcome.reactions.iter().all(|r| matches!(
        r.band,
        ReactionBand::Positive | ReactionBand::Neutral | ReactionBand::Negative
    )));
}

/// Given an outcome as it is sent to the screens
/// Then the mood is a word and no morale figure is serialised: the room's feeling, not a number.
#[test]
fn an_outcome_carries_a_mood_word_and_no_morale_figure() {
    let mut game = three_defeats();
    let (outcome, _) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .unwrap();
    let json = serde_json::to_value(&outcome).unwrap();
    assert!(json["mood"].is_string(), "{json}");
    let text = json.to_string();
    assert!(
        !text.contains("morale") && !text.contains("delta"),
        "{text}"
    );
    assert!(json["reactions"][0].get("band").is_some());
}

/// Given a pre-match talk the manager declines
/// Then the occasion is closed without effect, a repeat returns the skip, and a decline does not
/// weigh on the next thing the manager says.
#[test]
fn declining_a_match_talk_closes_it_and_weighs_on_nobody() {
    let mut game = three_defeats();
    let before = morale(&game);
    let (declined, changed) = commit_in(&mut game, None, &pre_match_request(), &[], true).unwrap();
    assert!(declined.skipped && changed);
    assert_eq!(morale(&game), before);
    let (again, changed) = commit_in(
        &mut game,
        None,
        &pre_match_request(),
        &pick("even", "ownGame"),
        false,
    )
    .unwrap();
    assert!(again.skipped && again.already_held && !changed);
    assert_eq!(morale(&game), before);
    assert_eq!(game.interactions.held_since_for("2025-06-01", "team1"), 0);
    let offer = offer_in(&game, None, &pre_match_request());
    assert!(offer.held.is_some_and(|h| h.skipped) && !offer.available);
}

/// Given a half-time talk held
/// When the screen asks again with the same request (which names no fixture)
/// Then the offer reports it as held, so the button says "see what was said".
#[test]
fn a_half_time_talk_that_was_held_is_offered_as_held() {
    let mut game = three_defeats();
    let live = half_time_live(0, 1, &["p0", "p1"]);
    let request = request(InteractionKind::HalfTimeTalk);
    commit_in(
        &mut game,
        Some(&live),
        &request,
        &pick("behind", "patient"),
        false,
    )
    .unwrap();
    let offer = offer_in(&game, Some(&live), &request);
    assert!(!offer.available);
    assert!(offer.held.is_some(), "{offer:?}");
    assert_eq!(offer.score, Some((0, 1)));
}

/// Given a manager without a club
/// Then every occasion is refused.
#[test]
fn a_manager_without_a_club_cannot_speak() {
    let mut game = three_defeats();
    game.manager.team_id = None;
    let offer = offer_in(&game, None, &request(InteractionKind::TeamMeeting));
    assert_eq!(offer.unavailable.map(|u| u.key), Some("noClub".into()));
    assert!(commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("focus", "encourage"),
        false
    )
    .is_err());
}

#[cfg(feature = "mcp")]
mod agent_parity {
    //! The MCP tools are the same service reached by tone and by answer identifier: they refuse
    //! what the screens refuse and take effect once, the same way.

    use ofm_core::state::StateManager;

    use super::*;
    use crate::application::interactions::{press_by_answers, talk_by_tone};

    fn state_after_a_defeat() -> StateManager {
        let state = StateManager::new();
        state.set_game(rated_match());
        state
    }

    /// Given a tone the occasion does not offer
    /// Then an agent is refused and nothing changes.
    #[test]
    fn an_agent_cannot_use_a_tone_the_occasion_does_not_offer() {
        let state = state_after_a_defeat();
        let before = state.get_game(morale).unwrap();
        let result = talk_by_tone(&state, "praise");
        assert_eq!(
            result.err().as_deref(),
            Some("be.error.interaction.optionNotOffered")
        );
        assert_eq!(state.get_game(morale).unwrap(), before);
        assert!(state
            .get_game(|g| g.interactions.records.is_empty())
            .unwrap());
    }

    /// Given an offered tone
    /// When an agent gives the talk twice
    /// Then it takes effect once and the second call returns what was recorded.
    #[test]
    fn an_agent_talk_takes_effect_once() {
        let state = state_after_a_defeat();
        let first = talk_by_tone(&state, "motivational").expect("offered");
        let after = state.get_game(morale).unwrap();
        let second = talk_by_tone(&state, "motivational").expect("idempotent");
        assert!(!first.already_held && second.already_held);
        assert_eq!(state.get_game(morale).unwrap(), after);
        assert_eq!(state.get_game(|g| g.interactions.records.len()).unwrap(), 1);
    }

    /// Given a conference answered by identifiers
    /// Then it is held once, an unknown answer is refused, and no text is taken from the agent.
    #[test]
    fn an_agent_press_conference_uses_identifiers_and_is_held_once() {
        let state = state_after_a_defeat();
        let bad = press_by_answers(&state, &[("result".into(), "humble".into())]);
        assert!(bad.is_err());
        assert!(state.get_game(|g| g.news.is_empty()).unwrap());
        let answers = vec![("result".to_string(), "accept".to_string())];
        let (first, _) = press_by_answers(&state, &answers).expect("held");
        let (second, again) = press_by_answers(&state, &answers).expect("idempotent");
        assert!(!first.already_held && second.already_held);
        // A retry still reports the match it was about.
        assert_eq!(again.score, Some((0, 2)));
        assert!(!again.opponent_name.is_empty());
        assert_eq!(state.get_game(|g| g.news.len()).unwrap(), 1);
    }
}

mod live_reading {
    //! What the live match says, read from real sessions: the score from the manager's side, who
    //! is in the dressing room, whether he is only watching.

    use ofm_core::live_match_manager::{self, MatchMode};
    use ofm_core::state::StateManager;

    use super::*;
    use crate::application::interactions::{commit, commit_after, live, offer};

    fn squad(team: &str) -> Vec<Player> {
        let mut players = Vec::new();
        let positions = [
            (Position::Goalkeeper, 1),
            (Position::Defender, 4),
            (Position::Midfielder, 4),
            (Position::Forward, 2),
            (Position::Midfielder, 3),
        ];
        let mut n = 0;
        for (position, count) in positions {
            for _ in 0..count {
                let mut p = player(&format!("{team}{n}"), team, SquadRole::Senior);
                p.position = position.clone();
                p.natural_position = position.clone();
                players.push(p);
                n += 1;
            }
        }
        players
    }

    fn live_state(user_home: bool, mode: MatchMode) -> (StateManager, live::LiveFacts, u8, u8) {
        let mut game = career(&[]);
        game.players = squad("team1");
        game.players.extend(squad("team2"));
        if !user_home {
            let fixture = game.competitions[0]
                .fixtures
                .iter_mut()
                .find(|f| f.id == "today")
                .unwrap();
            fixture.home_team_id = "team2".into();
            fixture.away_team_id = "team1".into();
        }
        // The legacy mirror is taken last, so it shows the fixture as it now stands.
        game.league = game.competitions.first().cloned();
        let index = game.competitions[0]
            .fixtures
            .iter()
            .position(|f| f.id == "today")
            .unwrap();
        let mut session =
            live_match_manager::create_live_match(&game, index, mode, false).expect("a live match");
        for _ in 0..200 {
            if session.snapshot().phase == engine::MatchPhase::HalfTime {
                break;
            }
            session.step();
        }
        let snapshot = session.snapshot();
        assert_eq!(snapshot.phase, engine::MatchPhase::HalfTime);
        let (home, away) = (snapshot.home_score, snapshot.away_score);
        let state = StateManager::new();
        state.set_game(game);
        state.set_live_match(session);
        let facts = live::read(&state, "team1").expect("a live match is on");
        (state, facts, home, away)
    }

    /// Given the manager is the home side at half time
    /// Then the score is read from his side and the dressing room is his squad only.
    #[test]
    fn a_home_manager_reads_the_score_from_his_side() {
        let (_state, facts, home, away) = live_state(true, MatchMode::Live);
        let half = facts.half_time.expect("half time");
        assert_eq!(
            (half.goals_for, half.goals_against),
            (u32::from(home), u32::from(away))
        );
        assert!(!facts.spectator && !facts.before_kickoff);
        assert!(
            half.present.iter().all(|id| id.starts_with("team1")),
            "{:?}",
            half.present
        );
        assert!(half.present.len() >= 11);
    }

    /// Given the manager is the away side
    /// Then the score is swapped: his goals are the away goals.
    #[test]
    fn an_away_manager_reads_the_score_swapped() {
        let (_state, facts, home, away) = live_state(false, MatchMode::Live);
        let half = facts.half_time.expect("half time");
        assert_eq!(
            (half.goals_for, half.goals_against),
            (u32::from(away), u32::from(home))
        );
    }

    /// Given a match simulated without him
    /// Then he is a spectator and cannot address either side.
    #[test]
    fn a_match_played_without_him_is_not_his_to_address() {
        let (_state, facts, _, _) = live_state(true, MatchMode::Instant);
        assert!(facts.spectator);
    }

    fn first_player_of_team1(state: &StateManager) -> (String, u8) {
        state
            .get_game(|g| {
                let p = g
                    .players
                    .iter()
                    .find(|p| p.id.starts_with("team1"))
                    .unwrap();
                (p.id.clone(), p.morale)
            })
            .unwrap()
    }

    fn first_choice(offered: &crate::application::interactions::Offer) -> Vec<Choice> {
        let topic = offered.topics.first().expect("a topic is offered");
        pick(&topic.id, &topic.options[0])
    }

    /// Given a half-time talk offered while the match is stopped at half time
    /// When play resumes after the request arrives and before the talk is applied
    /// Then the talk is refused and nothing is recorded or moved: what the dressing room could
    /// hear is read in the same lock that applies the effect.
    #[test]
    fn a_half_time_talk_submitted_as_play_resumes_is_refused() {
        let (state, _, _, _) = live_state(true, MatchMode::Live);
        let request = request(InteractionKind::HalfTimeTalk);
        let offered = offer(&state, &request).expect("offer");
        assert!(offered.available, "premise: it is half time");
        let choice = first_choice(&offered);
        let before = first_player_of_team1(&state);

        let result = commit_after(&state, &request, &choice, false, || {
            state.with_live_match(|session| {
                session.step();
                assert_ne!(session.snapshot().phase, engine::MatchPhase::HalfTime);
            });
        });

        assert!(result.is_err(), "accepted after play resumed: {result:?}");
        assert_eq!(first_player_of_team1(&state), before);
        assert!(state
            .get_game(|g| g.interactions.records.is_empty())
            .unwrap());
    }

    /// Given the same half-time talk with nothing interleaved
    /// Then it is accepted (the refusal above is the race, not the talk).
    #[test]
    fn the_same_half_time_talk_is_accepted_when_nothing_interleaves() {
        let (state, _, _, _) = live_state(true, MatchMode::Live);
        let request = request(InteractionKind::HalfTimeTalk);
        let offered = offer(&state, &request).expect("offer");
        let choice = first_choice(&offered);
        let (outcome, changed) =
            commit_after(&state, &request, &choice, false, || {}).expect("accepted");
        assert!(changed && !outcome.already_held);
    }

    /// Given a talk that is accepted, and the manager moves to another club before a second
    /// request for the same half-time arrives
    /// Then the second request is not answered with the first club's record.
    #[test]
    fn a_talk_request_after_a_club_change_is_judged_for_the_new_club() {
        let (state, _, _, _) = live_state(true, MatchMode::Live);
        let request = request(InteractionKind::HalfTimeTalk);
        let offered = offer(&state, &request).expect("offer");
        let choice = first_choice(&offered);
        commit(&state, &request, &choice, false).expect("held at team1");

        let result = commit_after(&state, &request, &choice, false, || {
            state.update_game(|g| g.manager.hire("team2".into()));
        });

        // The live match is team1's: the new club's manager has no half-time to address.
        assert!(result.is_err(), "{result:?}");
        assert_eq!(state.get_game(|g| g.interactions.records.len()).unwrap(), 1);
    }

    /// Given several submissions of the same meeting at once
    /// Then exactly one takes effect, every caller gets the same record, and morale moved once.
    #[test]
    fn simultaneous_duplicate_submissions_take_effect_once() {
        let state = std::sync::Arc::new(StateManager::new());
        let mut game = career(&[("2025-06-05", 0, 1), ("2025-06-08", 0, 2)]);
        game.players = squad("team1");
        state.set_game(game);
        let request = request(InteractionKind::TeamMeeting);
        let offered = offer(&state, &request).expect("offer");
        let choice = first_choice(&offered);

        let handles: Vec<_> = (0..8)
            .map(|_| {
                let state = std::sync::Arc::clone(&state);
                let request = request.clone();
                let choice = choice.clone();
                std::thread::spawn(move || commit(&state, &request, &choice, false))
            })
            .collect();
        let results: Vec<_> = handles
            .into_iter()
            .map(|h| h.join().expect("no thread panicked"))
            .collect();

        let applied = results
            .iter()
            .filter(|r| matches!(r, Ok((_, true))))
            .count();
        assert_eq!(applied, 1, "{results:?}");
        assert!(results.iter().all(Result::is_ok));
        assert_eq!(state.get_game(|g| g.interactions.records.len()).unwrap(), 1);
        let reference = results
            .iter()
            .find_map(|r| r.as_ref().ok().filter(|(_, c)| *c).map(|(o, _)| o.mood))
            .unwrap();
        assert!(results
            .iter()
            .all(|r| r.as_ref().is_ok_and(|(o, _)| o.mood == reference)));
    }

    /// Given another thread holds the live match's lock while it steps play out of half time
    /// When a half-time talk is committed from a second thread during that
    /// Then the commit waits for the lock (game first, then match: no cycle), reads the match only
    ///   after it has resumed, and refuses: nothing is recorded and nobody's morale moves. This is
    ///   the real interleaving, with the lock held, not a hook run before it.
    #[test]
    fn a_commit_that_waits_on_the_live_lock_sees_the_match_after_it_resumed() {
        use std::sync::mpsc;
        let (state, _, _, _) = live_state(true, MatchMode::Live);
        let state = std::sync::Arc::new(state);
        let request = request(InteractionKind::HalfTimeTalk);
        let offered = offer(&state, &request).expect("offer");
        assert!(offered.available, "premise: it is half time");
        let choice = first_choice(&offered);
        let before = first_player_of_team1(&state);

        let (holding, held) = mpsc::channel();
        let (released, release) = mpsc::channel::<()>();
        let resumer = {
            let state = std::sync::Arc::clone(&state);
            std::thread::spawn(move || {
                state.with_live_match(|session| {
                    holding.send(()).expect("the test is listening");
                    // The commit is started while this lock is held; it cannot read the match yet.
                    release.recv().expect("the test releases it");
                    session.step();
                });
            })
        };
        held.recv().expect("the lock is held");
        let committer = {
            let state = std::sync::Arc::clone(&state);
            std::thread::spawn(move || commit(&state, &request, &choice, false))
        };
        // Give the commit time to reach the lock it must wait for, then let play resume.
        std::thread::sleep(std::time::Duration::from_millis(100));
        released.send(()).expect("the resumer is waiting");
        resumer.join().expect("the resumer finished");
        let result = committer.join().expect("the commit finished");

        assert_eq!(result.unwrap_err(), "be.error.interaction.notHalfTime");
        assert_eq!(first_player_of_team1(&state), before);
        assert!(state
            .get_game(|g| g.interactions.records.is_empty())
            .unwrap());
    }

    /// Given a request made in one career and a different career loaded before it is committed
    /// Then it is judged against the career now loaded, which has no such match: refused, and nothing
    ///   of the old career's offer is recorded in the new one.
    #[test]
    fn a_request_from_another_career_is_not_applied_to_the_one_now_loaded() {
        let (state, _, _, _) = live_state(true, MatchMode::Live);
        let request = request(InteractionKind::HalfTimeTalk);
        let offered = offer(&state, &request).expect("offer");
        let choice = first_choice(&offered);

        let result = commit_after(&state, &request, &choice, false, || {
            drop(state.take_live_match());
            let mut other = career(&[]);
            other.players = squad("team1");
            state.set_game(other);
        });

        assert_eq!(result.unwrap_err(), "be.error.interaction.notHalfTime");
        assert!(state
            .get_game(|g| g.interactions.records.is_empty())
            .unwrap());
    }

    /// Given the match session's lock is held by another thread while a commit runs
    /// Then the commit waits for it and completes once released: the order (game, then match) has
    /// no cycle with a thread that holds the match first and never asks for the game.
    #[test]
    fn a_match_session_never_waits_for_the_game_lock() {
        let (state, _, _, _) = live_state(true, MatchMode::Live);
        let state = std::sync::Arc::new(state);
        let request = request(InteractionKind::HalfTimeTalk);
        let offered = offer(&state, &request).expect("offer");
        let choice = first_choice(&offered);
        let stepper = {
            let state = std::sync::Arc::clone(&state);
            std::thread::spawn(move || {
                for _ in 0..200 {
                    state.with_live_match(|s| {
                        let _ = s.snapshot();
                    });
                    state.with_interactive_match(|_| ());
                }
            })
        };
        let result = commit(&state, &request, &choice, false);
        stepper.join().expect("the other thread finished");
        assert!(result.is_ok(), "{result:?}");
    }

    /// Given a session just selected, before kick-off
    /// Then it is before kick-off and not at half time.
    #[test]
    fn a_selected_match_is_before_kick_off() {
        let mut game = career(&[]);
        game.players = squad("team1");
        game.players.extend(squad("team2"));
        game.league = game.competitions.first().cloned();
        let index = game.competitions[0]
            .fixtures
            .iter()
            .position(|f| f.id == "today")
            .unwrap();
        let session = live_match_manager::create_live_match(&game, index, MatchMode::Live, false)
            .expect("a live match");
        let state = StateManager::new();
        state.set_game(game);
        state.set_live_match(session);
        let facts = live::read(&state, "team1").unwrap();
        assert!(facts.before_kickoff && facts.half_time.is_none());
    }
}

mod through_the_save_and_the_rollover {
    //! The ledger and what the words did to the squad, taken through the production save path, a
    //! retry after reload, and a season rollover: each occasion takes effect once.

    use db::save_manager::SaveManager;
    use ofm_core::end_of_season::advance_to_next_season;

    use super::*;

    /// "team1" has finished its season: two fixtures played, the second yesterday.
    fn finished_season() -> Game {
        let mut game = career(&[("2025-06-14", 2, 1)]);
        game.clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let league = game.competitions.first_mut().expect("a league");
        for fixture in &mut league.fixtures {
            fixture.status = FixtureStatus::Completed;
            if fixture.result.is_none() {
                fixture.date = "2025-06-15".into();
                fixture.result = Some(MatchResult {
                    home_goals: 0,
                    away_goals: 1,
                    ..Default::default()
                });
            }
        }
        league.fixtures[1].home_team_id = "team2".into();
        league.fixtures[1].away_team_id = "team1".into();
        league.standings = vec![
            {
                let mut s = StandingEntry::new("team1".into());
                s.played = 2;
                s.won = 2;
                s.goals_for = 3;
                s.goals_against = 1;
                s.points = 6;
                s
            },
            {
                let mut s = StandingEntry::new("team2".into());
                s.played = 2;
                s.lost = 2;
                s.goals_for = 1;
                s.goals_against = 3;
                s
            },
        ];
        game.league = Some(league.clone());
        game
    }

    fn trust_and_morale(game: &Game) -> Vec<(String, u8, u8)> {
        game.players
            .iter()
            .map(|p| (p.id.clone(), p.morale, p.morale_core.manager_trust))
            .collect()
    }

    /// Given a meeting held, a post-match talk held and a pre-match talk declined, then the career is
    /// saved, quit and reloaded by a fresh save manager
    /// When every occasion is asked for again (a retry), and then the season is rolled over
    /// Then the ledger is the same records, morale and trust moved exactly once and never again, and
    /// the meeting cooldown still stands after the rollover.
    #[test]
    fn each_occasion_takes_effect_once_through_save_reload_retry_and_rollover() {
        let mut game = finished_season();
        let meeting = request(InteractionKind::TeamMeeting);
        let after = fixture_request(InteractionKind::PostMatchTalk, "today");
        commit_in(
            &mut game,
            None,
            &meeting,
            &pick("focus", "encourage"),
            false,
        )
        .expect("meeting");
        let (talk, changed) = commit_in(
            &mut game,
            None,
            &after,
            &pick("winExpected", "praise"),
            false,
        )
        .expect("talk");
        assert!(changed && !talk.already_held);
        let held = game.interactions.clone();
        let moved = trust_and_morale(&game);
        assert_eq!(held.records.len(), 2);

        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let id = SaveManager::init(&saves)
            .unwrap()
            .create_save(&game, "Words")
            .unwrap();
        let mut reloaded = SaveManager::init(&saves).unwrap().load_game(&id).unwrap();

        assert_eq!(reloaded.interactions, held, "the ledger survives the save");
        assert_eq!(
            trust_and_morale(&reloaded),
            moved,
            "so does what the words did"
        );

        for (request, choice) in [
            (&meeting, pick("focus", "encourage")),
            (&after, pick("winExpected", "praise")),
        ] {
            let (outcome, changed) =
                commit_in(&mut reloaded, None, request, &choice, false).expect("a retry");
            assert!(
                !changed && outcome.already_held,
                "a retry after reload changes nothing"
            );
        }
        assert_eq!(reloaded.interactions, held);
        assert_eq!(trust_and_morale(&reloaded), moved);

        advance_to_next_season(&mut reloaded).expect("the season is complete");
        assert_eq!(
            reloaded.interactions.records.len(),
            2,
            "a rollover neither duplicates nor drops them"
        );
        let after_rollover = offer_in(&reloaded, None, &request(InteractionKind::TeamMeeting));
        assert!(
            !after_rollover.available || after_rollover.held.is_some(),
            "the last meeting is remembered across the rollover: {after_rollover:?}"
        );
    }
}

/// Given a captain listed last in the squad
/// When the manager holds a meeting
/// Then the captain, one of the leaders, hears it first.
#[test]
fn the_leaders_are_heard_before_the_others() {
    let mut game = three_defeats();
    game.teams[0].match_roles.captain = Some("p15".into());

    let (outcome, _) = commit_in(
        &mut game,
        None,
        &request(InteractionKind::TeamMeeting),
        &pick("poorRun", "believe"),
        false,
    )
    .expect("held");

    assert_eq!(outcome.reactions[0].player_id, "p15");
}
