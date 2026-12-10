//! Whether the manager can speak now, about what, and to whom: the whole of an occasion, derived
//! from the game and the live match and from nothing the caller says.
//!
//! An occasion has a stable identity (its `key`), the topics that are justified by the career's
//! state, the authored options of each, and the players who would hear it. Everything that can
//! make it unavailable is a named reason, so the interface can say why in words and a refused
//! request mutates nothing.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use domain::interactions::{InteractionKind, MEETING_COOLDOWN_DAYS};
use domain::league::Fixture;
use ofm_core::game::Game;

use super::catalog::{self, PressQuestionDef, TopicDef};
use super::context::{self, HEAVY_DEFEAT_MARGIN};
use super::live::LiveFacts;
use super::Request;

/// Days after a match during which the talk and the press about it can still be held.
const AFTER_MATCH_DAYS: i64 = 2;
/// Days a heavy defeat remains a reason for a meeting.
const HEAVY_DEFEAT_DAYS: i64 = 10;

/// Why the manager cannot speak now. `key` is `interaction.unavailable.<key>` in the interface
/// and `be.error.interaction.<key>` when a request is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable {
    pub key: &'static str,
    /// Days left, for the meeting's cooldown.
    pub days: Option<i64>,
}

fn no(key: &'static str) -> Unavailable {
    Unavailable { key, days: None }
}

/// What a topic is, for the code that applies it.
#[derive(Debug, Clone, Copy)]
pub(super) enum TopicKind {
    Talk(&'static TopicDef),
    Press(PressQuestionDef),
}

#[derive(Debug, Clone)]
pub(super) struct TopicOccasion {
    pub id: String,
    /// A word the text varies on (a result for a press question).
    pub variant: String,
    /// Names and figures the text quotes, as strings.
    pub params: BTreeMap<String, String>,
    pub options: Vec<String>,
    pub kind: TopicKind,
    /// The player a question is about, chosen here.
    pub target_player_id: Option<String>,
}

#[derive(Debug, Clone)]
pub(super) struct Occasion {
    pub key: String,
    pub kind: InteractionKind,
    pub today: String,
    pub trigger: String,
    pub topics: Vec<TopicOccasion>,
    /// Who hears it, by id, in a stable order.
    pub audience: Vec<String>,
    pub competition_id: Option<String>,
    pub fixture_id: Option<String>,
    pub opponent_name: String,
    pub score: Option<(u8, u8)>,
    /// Marks out of ten of the players who played, where the engine kept them.
    pub ratings: BTreeMap<String, f32>,
}

pub(super) fn today_of(game: &Game) -> String {
    game.clock.current_date.format("%Y-%m-%d").to_string()
}

pub(super) fn days_between(from: &str, to: &str) -> Option<i64> {
    let from = NaiveDate::parse_from_str(from, "%Y-%m-%d").ok()?;
    let to = NaiveDate::parse_from_str(to, "%Y-%m-%d").ok()?;
    Some((to - from).num_days())
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids.dedup();
    ids
}

fn find_fixture<'a>(game: &'a Game, request: &Request) -> Option<&'a Fixture> {
    let (competition_id, fixture_id) = (
        request.competition_id.as_deref()?,
        request.fixture_id.as_deref()?,
    );
    game.competition_by_id(competition_id)?
        .fixtures
        .iter()
        .find(|f| f.id == fixture_id)
}

fn talk_topic(
    kind: InteractionKind,
    id: &str,
    mood_params: BTreeMap<String, String>,
) -> Option<TopicOccasion> {
    let def = catalog::topic(kind, id)?;
    Some(TopicOccasion {
        id: def.id.to_string(),
        variant: String::new(),
        params: mood_params,
        options: def.options.iter().map(|o| o.id.to_string()).collect(),
        kind: TopicKind::Talk(def),
        target_player_id: None,
    })
}

fn param(pairs: &[(&str, String)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), v.clone()))
        .collect()
}

/// The occasion a request asks for, or why there is none.
pub(super) fn occasion(
    game: &Game,
    live: Option<&LiveFacts>,
    request: &Request,
) -> Result<Occasion, Unavailable> {
    let team_id = game.manager.team_id.clone().ok_or_else(|| no("noClub"))?;
    match request.kind {
        InteractionKind::TeamMeeting => meeting(game, live, &team_id),
        InteractionKind::PreMatchTalk | InteractionKind::PreMatchPress => {
            pre_match(game, live, request, &team_id)
        }
        InteractionKind::HalfTimeTalk => half_time(game, live, request, &team_id),
        InteractionKind::PostMatchTalk | InteractionKind::PostMatchPress => {
            post_match(game, live, request, &team_id)
        }
    }
}

fn meeting(game: &Game, live: Option<&LiveFacts>, team_id: &str) -> Result<Occasion, Unavailable> {
    if live.is_some() {
        return Err(no("matchInProgress"));
    }
    let today = today_of(game);
    let played = context::played_matches(game, team_id, &today);
    // A heavy defeat the manager has not yet held a meeting about.
    let defeat = played.iter().find(|m| {
        -m.margin() >= i32::from(HEAVY_DEFEAT_MARGIN)
            && days_between(&m.date, &today).is_some_and(|d| (0..=HEAVY_DEFEAT_DAYS).contains(&d))
            && !game
                .interactions
                .records
                .iter()
                .any(|r| r.trigger == m.fixture_id)
    });
    let mut justified = justified_topics(game, team_id, &today, &played, defeat);
    let trigger = cooldown_gate(game, team_id, &today, defeat, &mut justified)?;
    let topics = justified
        .into_iter()
        .filter_map(|(id, params)| talk_topic(InteractionKind::TeamMeeting, id, params))
        .collect();
    let audience = sorted(
        context::seniors(game, team_id)
            .map(|p| p.id.clone())
            .collect(),
    );
    Ok(Occasion {
        key: meeting_key(team_id, &today),
        kind: InteractionKind::TeamMeeting,
        today,
        trigger,
        topics,
        audience,
        competition_id: None,
        fixture_id: None,
        opponent_name: String::new(),
        score: None,
        ratings: BTreeMap::new(),
    })
}

/// The identity of the meeting a club holds on a day: one a day for each club's squad.
pub(super) fn meeting_key(club_id: &str, today: &str) -> String {
    format!("meeting:{club_id}:{today}")
}

/// What a meeting's key was before records named a club. Read, never written.
pub(super) fn legacy_meeting_key(today: &str) -> String {
    format!("meeting:{today}")
}

type Justified = Vec<(&'static str, BTreeMap<String, String>)>;

/// The topics the career justifies for a meeting, each with the facts its wording quotes.
fn justified_topics(
    game: &Game,
    team_id: &str,
    today: &str,
    played: &[context::Played],
    defeat: Option<&context::Played>,
) -> Justified {
    let form = context::form_of(played);
    let mut justified: Justified = Vec::new();
    if let Some(m) = defeat {
        justified.push((
            "heavyDefeat",
            param(&[("opponent", game.team_name_or_id(&m.opponent_id))]),
        ));
    }
    if form.is_poor() {
        justified.push((
            "poorRun",
            param(&[
                ("played", form.played.to_string()),
                ("losses", form.losses.to_string()),
            ]),
        ));
    }
    if form.is_good() {
        justified.push((
            "goodRun",
            param(&[
                ("played", form.played.to_string()),
                ("wins", form.wins.to_string()),
            ]),
        ));
    }
    if let Some(next) = context::upcoming_match(game, team_id, today) {
        if context::is_important(game, team_id, next) {
            let opponent = opponent_of(next, team_id);
            justified.push((
                "importantMatch",
                param(&[("opponent", game.team_name_or_id(opponent))]),
            ));
        }
    }
    let (any, serious) = context::unresolved_grievances(game, team_id);
    if any >= 3 || serious >= 2 {
        justified.push(("unrest", BTreeMap::new()));
    }
    if let Some((position, size, share)) = context::table_position(game, team_id) {
        if size >= 8 && share >= context::TABLE_SAMPLE_SHARE {
            let params = param(&[
                ("position", position.to_string()),
                ("clubs", size.to_string()),
            ]);
            if position <= context::TABLE_END {
                justified.push(("ambition", params));
            } else if position > size - context::TABLE_END {
                justified.push(("survival", params));
            }
        }
    }
    justified.push(("focus", BTreeMap::new()));
    justified
}

/// The meeting cooldown, with its one honest exception: a new heavy defeat since the last
/// meeting, about which alone the manager may speak again. Returns the fixture the meeting is
/// about (empty when none), so the same defeat is not a reason twice.
fn cooldown_gate(
    game: &Game,
    team_id: &str,
    today: &str,
    defeat: Option<&context::Played>,
    justified: &mut Justified,
) -> Result<String, Unavailable> {
    if let Some(last) = game
        .interactions
        .last_held_for(InteractionKind::TeamMeeting, team_id)
    {
        let since = days_between(&last.date, today).unwrap_or(i64::MAX);
        if since < MEETING_COOLDOWN_DAYS {
            let newer = defeat.filter(|m| m.date.as_str() > last.date.as_str());
            return match newer {
                Some(m) if since >= 1 => {
                    justified.retain(|(id, _)| *id == "heavyDefeat");
                    Ok(m.fixture_id.clone())
                }
                _ => Err(Unavailable {
                    key: "cooldown",
                    days: Some(MEETING_COOLDOWN_DAYS - since),
                }),
            };
        }
    }
    Ok(defeat.map(|m| m.fixture_id.clone()).unwrap_or_default())
}

fn opponent_of<'a>(fixture: &'a Fixture, team_id: &str) -> &'a str {
    if fixture.home_team_id == team_id {
        &fixture.away_team_id
    } else {
        &fixture.home_team_id
    }
}

fn pre_match(
    game: &Game,
    live: Option<&LiveFacts>,
    request: &Request,
    team_id: &str,
) -> Result<Occasion, Unavailable> {
    let fixture = find_fixture(game, request).ok_or_else(|| no("noMatch"))?;
    if fixture.home_team_id != team_id && fixture.away_team_id != team_id {
        return Err(no("notParticipant"));
    }
    let today = today_of(game);
    if fixture.result.is_some() {
        return Err(no("alreadyPlayed"));
    }
    if fixture.date != today {
        return Err(no("notDue"));
    }
    // Before kick-off only: once the match is under way the squad has been sent out.
    if let Some(live) = live {
        if live.fixture_id != fixture.id || live.competition_id != fixture.competition_id {
            return Err(no("matchInProgress"));
        }
        if live.spectator {
            return Err(no("spectator"));
        }
        if !live.before_kickoff {
            return Err(no("matchInProgress"));
        }
    }
    let opponent = opponent_of(fixture, team_id).to_string();
    let gap = context::strength_gap(game, team_id, &opponent);
    let situation = context::pre_match_topic(gap);
    let opponent_name = game.team_name_or_id(&opponent);
    let kind = request.kind;
    let key = format!("{}:{}:{}", kind.tag(), fixture.competition_id, fixture.id);
    let topics = if kind == InteractionKind::PreMatchTalk {
        talk_topic(
            kind,
            situation,
            param(&[("opponent", opponent_name.clone())]),
        )
        .into_iter()
        .collect()
    } else {
        pre_match_questions(
            situation,
            &opponent_name,
            &context::form_of(&context::played_matches(game, team_id, &today)),
        )
    };
    // The players who could be named: not injured, not suspended.
    let audience = sorted(
        context::seniors(game, team_id)
            .filter(|p| p.can_play())
            .map(|p| p.id.clone())
            .collect(),
    );
    Ok(Occasion {
        key,
        kind,
        today,
        trigger: fixture.id.clone(),
        topics,
        audience,
        competition_id: Some(fixture.competition_id.clone()),
        fixture_id: Some(fixture.id.clone()),
        opponent_name,
        score: None,
        ratings: BTreeMap::new(),
    })
}

fn pre_match_questions(
    situation: &str,
    opponent_name: &str,
    form: &context::Form,
) -> Vec<TopicOccasion> {
    catalog::PRE_MATCH_PRESS
        .iter()
        .map(|question| TopicOccasion {
            id: question.id.to_string(),
            variant: if question.id == "confidence" {
                if form.is_poor() {
                    "poor".into()
                } else if form.is_good() {
                    "good".into()
                } else {
                    "mixed".into()
                }
            } else {
                situation.to_string()
            },
            params: param(&[("opponent", opponent_name.to_string())]),
            options: question.options.iter().map(|o| o.id.to_string()).collect(),
            kind: TopicKind::Press(*question),
            target_player_id: None,
        })
        .collect()
}

fn half_time(
    game: &Game,
    live: Option<&LiveFacts>,
    request: &Request,
    team_id: &str,
) -> Result<Occasion, Unavailable> {
    let live = live.ok_or_else(|| no("notHalfTime"))?;
    if live.spectator {
        return Err(no("spectator"));
    }
    let facts = live.half_time.as_ref().ok_or_else(|| no("notHalfTime"))?;
    // Whatever the request names, it has to be this match.
    if request
        .fixture_id
        .as_deref()
        .is_some_and(|id| id != live.fixture_id)
        || request
            .competition_id
            .as_deref()
            .is_some_and(|id| id != live.competition_id)
    {
        return Err(no("notHalfTime"));
    }
    let fixture = game
        .competition_by_id(&live.competition_id)
        .and_then(|c| c.fixtures.iter().find(|f| f.id == live.fixture_id))
        .ok_or_else(|| no("noMatch"))?;
    let opponent_name = game.team_name_or_id(opponent_of(fixture, team_id));
    let situation = context::half_time_topic(facts.goals_for, facts.goals_against);
    let topics = talk_topic(
        InteractionKind::HalfTimeTalk,
        situation,
        param(&[
            ("opponent", opponent_name.clone()),
            ("goalsFor", facts.goals_for.to_string()),
            ("goalsAgainst", facts.goals_against.to_string()),
        ]),
    )
    .into_iter()
    .collect();
    // Only those in the dressing room who are the club's registered seniors: not an academy
    // player, not a player who is out on loan.
    let senior_ids: Vec<&str> = context::seniors(game, team_id)
        .map(|p| p.id.as_str())
        .collect();
    let audience = sorted(
        facts
            .present
            .iter()
            .filter(|id| senior_ids.contains(&id.as_str()))
            .cloned()
            .collect(),
    );
    Ok(Occasion {
        key: format!(
            "{}:{}:{}",
            InteractionKind::HalfTimeTalk.tag(),
            fixture.competition_id,
            fixture.id
        ),
        kind: InteractionKind::HalfTimeTalk,
        today: today_of(game),
        trigger: fixture.id.clone(),
        topics,
        audience,
        competition_id: Some(fixture.competition_id.clone()),
        fixture_id: Some(fixture.id.clone()),
        opponent_name,
        score: Some((
            facts.goals_for.min(255) as u8,
            facts.goals_against.min(255) as u8,
        )),
        ratings: BTreeMap::new(),
    })
}

fn post_match(
    game: &Game,
    live: Option<&LiveFacts>,
    request: &Request,
    team_id: &str,
) -> Result<Occasion, Unavailable> {
    let fixture = find_fixture(game, request).ok_or_else(|| no("noMatch"))?;
    if fixture.home_team_id != team_id && fixture.away_team_id != team_id {
        return Err(no("notParticipant"));
    }
    let result = fixture.result.as_ref().ok_or_else(|| no("notDue"))?;
    // The match must be over: a session still open for it is not yet a finished match.
    if live.is_some_and(|l| l.fixture_id == fixture.id) {
        return Err(no("matchInProgress"));
    }
    let today = today_of(game);
    if days_between(&fixture.date, &today).is_none_or(|d| !(0..=AFTER_MATCH_DAYS).contains(&d)) {
        return Err(no("tooLate"));
    }
    let home = fixture.home_team_id == team_id;
    let (goals_for, goals_against) = if home {
        (result.home_goals, result.away_goals)
    } else {
        (result.away_goals, result.home_goals)
    };
    let played = context::Played {
        fixture_id: fixture.id.clone(),
        date: fixture.date.clone(),
        opponent_id: opponent_of(fixture, team_id).to_string(),
        goals_for,
        goals_against,
    };
    let gap = context::strength_gap(game, team_id, &played.opponent_id);
    let opponent_name = game.team_name_or_id(&played.opponent_id);
    let ratings: BTreeMap<String, f32> = result
        .report
        .as_ref()
        .map(|r| {
            r.player_ratings
                .iter()
                .filter(|(id, _)| {
                    game.players
                        .iter()
                        .any(|p| &p.id == *id && p.team_id.as_deref() == Some(team_id))
                })
                .map(|(id, rating)| (id.clone(), *rating))
                .collect()
        })
        .unwrap_or_default();
    let kind = request.kind;
    let score_params = param(&[
        ("userScore", goals_for.to_string()),
        ("oppScore", goals_against.to_string()),
        ("oppName", opponent_name.clone()),
    ]);
    let topics = if kind == InteractionKind::PostMatchTalk {
        talk_topic(
            kind,
            context::post_match_topic(&played, gap),
            score_params.clone(),
        )
        .into_iter()
        .collect()
    } else {
        post_match_questions(
            game,
            context::result_variant(&played),
            &score_params,
            &ratings,
            result,
            team_id,
            home,
        )
    };
    // A talk is to those who played (the registered seniors where the marks were not kept); the
    // press is heard by the whole squad.
    let audience = if ratings.is_empty() || kind == InteractionKind::PostMatchPress {
        sorted(
            context::seniors(game, team_id)
                .map(|p| p.id.clone())
                .collect(),
        )
    } else {
        sorted(ratings.keys().cloned().collect())
    };
    Ok(Occasion {
        key: format!("{}:{}:{}", kind.tag(), fixture.competition_id, fixture.id),
        kind,
        today,
        trigger: fixture.id.clone(),
        topics,
        audience,
        competition_id: Some(fixture.competition_id.clone()),
        fixture_id: Some(fixture.id.clone()),
        opponent_name,
        score: Some((goals_for, goals_against)),
        ratings,
    })
}

fn post_match_questions(
    game: &Game,
    variant: &str,
    score_params: &BTreeMap<String, String>,
    ratings: &BTreeMap<String, f32>,
    result: &domain::league::MatchResult,
    team_id: &str,
    home: bool,
) -> Vec<TopicOccasion> {
    // The player the question is about: the best of the day, or, after a defeat in which somebody
    // was clearly poor, the worst. Never picked at random: the same match asks the same question.
    let best = ratings
        .iter()
        .max_by(|a, b| a.1.total_cmp(b.1).then_with(|| b.0.cmp(a.0)));
    let worst = ratings
        .iter()
        .min_by(|a, b| a.1.total_cmp(b.1).then_with(|| a.0.cmp(b.0)));
    let focus = match (variant, worst) {
        ("loss", Some((id, rating))) if *rating <= 5.8 => Some(id.clone()),
        _ => best.map(|(id, _)| id.clone()),
    };
    let scorers = if home {
        &result.home_scorers
    } else {
        &result.away_scorers
    };
    catalog::post_match_press(variant)
        .into_iter()
        .filter_map(|question| {
            let (target, mut params, mut question_variant) =
                (None::<String>, score_params.clone(), variant.to_string());
            let mut target = target;
            if question.id == "player_focus" {
                let id = focus.clone()?;
                let name = game
                    .players
                    .iter()
                    .find(|p| p.id == id && p.team_id.as_deref() == Some(team_id))
                    .map(|p| p.match_name.clone())?;
                params.insert("playerName".into(), name);
                question_variant = if scorers.iter().any(|g| g.player_id == id) {
                    "scored".into()
                } else {
                    "default".into()
                };
                target = Some(id);
            }
            Some(TopicOccasion {
                id: question.id.to_string(),
                variant: question_variant,
                params,
                options: question.options.iter().map(|o| o.id.to_string()).collect(),
                kind: TopicKind::Press(question),
                target_player_id: target,
            })
        })
        .collect()
}
