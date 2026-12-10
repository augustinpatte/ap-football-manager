//! A press conference as a management act: the answers are chosen from the questions the backend
//! asked, their effect comes from the stance each authored answer takes, and the article that
//! reports them names the answers by their text keys, never by text a client typed.

use std::collections::HashMap;

use domain::interactions::Choice;
use domain::news::{NewsArticle, NewsCategory};
use ofm_core::game::Game;
use serde::Serialize;

use super::catalog::Stance;
use super::plan::{Occasion, TopicKind};

#[derive(Debug, Serialize)]
struct LocalizedQuote {
    key: String,
    fallback: String,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    params: HashMap<String, String>,
}

/// The translation key of an answer's wording, which the interface and the news both resolve.
pub(crate) fn answer_text_key(question: &str, variant: &str, option: &str) -> String {
    match question {
        "result" => format!("match.press.result.responses.{variant}.{option}.text"),
        "player_focus" => format!("match.press.playerFocus.responses.{option}.text"),
        "tactics" => format!("match.press.tactics.responses.{option}.text"),
        "fans" => format!("match.press.fans.responses.{variant}.{option}.text"),
        "ahead" => format!("match.press.ahead.responses.{option}.text"),
        other => format!("interaction.press.{other}.{option}"),
    }
}

/// The stance of each chosen answer, with the player it names, in the order they were asked.
pub(super) fn stances<'a>(
    occasion: &'a Occasion,
    choices: &'a [Choice],
) -> Vec<(Stance, Option<&'a str>, &'a str, &'a str)> {
    choices
        .iter()
        .filter_map(|choice| {
            let topic = occasion.topics.iter().find(|t| t.id == choice.topic)?;
            let TopicKind::Press(question) = topic.kind else {
                return None;
            };
            let option = question.options.iter().find(|o| o.id == choice.option)?;
            Some((
                option.stance,
                topic.target_player_id.as_deref(),
                topic.id.as_str(),
                topic.variant.as_str(),
            ))
        })
        .collect()
}

/// The article a post-match conference files: one per match, built from what was chosen.
pub(super) fn file_article(
    game: &mut Game,
    occasion: &Occasion,
    team_id: &str,
    choices: &[Choice],
) {
    let Some(fixture_id) = occasion.fixture_id.as_deref() else {
        return;
    };
    let article_id = format!(
        "press_conf_{}_{}",
        occasion.competition_id.as_deref().unwrap_or(""),
        fixture_id
    );
    if game.news.iter().any(|a| a.id == article_id) {
        return;
    }
    let team_name = game
        .teams
        .iter()
        .find(|t| t.id == team_id)
        .map_or_else(|| team_id.to_string(), |t| t.name.clone());
    let (goals_for, goals_against) = occasion.score.unwrap_or((0, 0));
    let quotes: Vec<LocalizedQuote> = choices
        .iter()
        .filter_map(|choice| {
            let topic = occasion.topics.iter().find(|t| t.id == choice.topic)?;
            let mut params: HashMap<String, String> = topic.params.clone().into_iter().collect();
            params.retain(|key, _| {
                key == "playerName" || key == "oppName" || key == "userScore" || key == "oppScore"
            });
            Some(LocalizedQuote {
                key: answer_text_key(&topic.id, &topic.variant, &choice.option),
                fallback: String::new(),
                params,
            })
        })
        .collect();
    let body_key = match quotes.len() {
        0 => "be.news.pressConference.bodyNone",
        1 => "be.news.pressConference.bodySingle",
        _ => "be.news.pressConference.bodyMultiple",
    };
    let headline_key = if quotes.is_empty() {
        "be.news.pressConference.headlinePostMatch"
    } else {
        "be.news.pressConference.headlinePressConf"
    };
    let mut params = HashMap::new();
    params.insert("team".to_string(), team_name.clone());
    params.insert(
        "result".to_string(),
        format!(
            "{team_name} {goals_for} - {goals_against} {}",
            occasion.opponent_name
        ),
    );
    if let Ok(serialized) = serde_json::to_string(&quotes) {
        params.insert("quotesData".to_string(), serialized);
    }
    let named: Vec<String> = choices
        .iter()
        .filter_map(|c| {
            occasion
                .topics
                .iter()
                .find(|t| t.id == c.topic)?
                .target_player_id
                .clone()
        })
        .collect();
    let article = NewsArticle::new(
        article_id,
        String::new(),
        String::new(),
        String::new(),
        occasion.today.clone(),
        NewsCategory::MatchReport,
    )
    .with_teams(vec![team_id.to_string()])
    .with_players(named)
    .with_i18n(headline_key, body_key, "be.source.sportsDaily", params);
    game.news.push(article);
}
