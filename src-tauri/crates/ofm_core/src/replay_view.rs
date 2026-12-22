//! A stored M12 replay as the 2D viewer is handed it.
//!
//! The stored document records, at every tick, each player's velocity, heading and condition by
//! name: some 60 MB, of which the viewer draws a seventh. What it draws is passed on exactly, in
//! arrays instead of named fields; nothing is rounded or left out of what is shown. The stored
//! document stays as the engine wrote it.
//!
//! The shape is read by `src/components/match/replayView.ts`, which knows both.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::borrow::Cow;
use std::collections::HashMap;

/// The version of the shape, beside the engine's own `schema_version`.
pub const REPLAY_VIEW_VERSION: u8 = 1;

#[derive(Deserialize)]
struct Document<'a> {
    schema_version: u32,
    #[serde(borrow)]
    home_team: Cow<'a, str>,
    #[serde(borrow)]
    away_team: Cow<'a, str>,
    #[serde(borrow)]
    roster: Vec<Cow<'a, str>>,
    /// The other sections are small and pass through as written.
    #[serde(borrow)]
    events: &'a RawValue,
    #[serde(borrow)]
    frames: Vec<Frame<'a>>,
    #[serde(borrow, default)]
    home_stats: Option<&'a RawValue>,
    #[serde(borrow, default)]
    away_stats: Option<&'a RawValue>,
    #[serde(borrow, default)]
    player_stats: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Frame<'a> {
    t_ms: u32,
    #[serde(borrow)]
    period: Cow<'a, str>,
    ball: Ball,
    score: Score,
    players: Vec<FramePlayer>,
    #[serde(borrow, default)]
    possession: Option<Cow<'a, str>>,
    #[serde(borrow, default)]
    extras: Option<Extras<'a>>,
}

#[derive(Deserialize)]
struct Ball {
    x: f32,
    y: f32,
    z: f32,
}

#[derive(Deserialize)]
struct Score {
    home: u8,
    away: u8,
}

#[derive(Deserialize)]
struct FramePlayer {
    x: f32,
    y: f32,
    on_pitch: bool,
}

#[derive(Deserialize)]
struct Extras<'a> {
    #[serde(borrow)]
    agents: Vec<Agent<'a>>,
}

#[derive(Deserialize)]
struct Agent<'a> {
    #[serde(borrow)]
    id: Cow<'a, str>,
    cond: u8,
}

#[derive(Serialize)]
struct View<'a> {
    view_version: u8,
    schema_version: u32,
    home_team: &'a str,
    away_team: &'a str,
    roster: &'a [Cow<'a, str>],
    events: &'a RawValue,
    #[serde(skip_serializing_if = "Option::is_none")]
    home_stats: Option<&'a RawValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    away_stats: Option<&'a RawValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    player_stats: Option<&'a RawValue>,
    frames: Vec<ViewFrame<'a>>,
}

#[derive(Serialize)]
struct ViewFrame<'a> {
    t: u32,
    /// The period, in its first frame only.
    #[serde(skip_serializing_if = "Option::is_none")]
    period: Option<&'a str>,
    ball: [f32; 3],
    /// The score, whenever it is not the previous frame's.
    #[serde(skip_serializing_if = "Option::is_none")]
    score: Option<[u8; 2]>,
    /// The roster index of the player on the ball.
    #[serde(skip_serializing_if = "Option::is_none")]
    on_ball: Option<usize>,
    /// By roster index; `null` for a player who is not on the pitch.
    at: Vec<Option<[f32; 2]>>,
    /// Match conditions by roster index, whenever they are not the previous frame's.
    #[serde(skip_serializing_if = "Option::is_none")]
    condition: Option<Vec<Option<u8>>>,
}

/// The replay for the viewer, or `None` when the stored text is not a document this reads: the
/// caller then hands over the text itself, and the viewer says what is wrong with it.
pub fn replay_for_viewing(stored: &str) -> Option<String> {
    let document: Document = serde_json::from_str(stored).ok()?;
    let frames = view_frames(&document)?;
    serde_json::to_string(&View {
        view_version: REPLAY_VIEW_VERSION,
        schema_version: document.schema_version,
        home_team: &document.home_team,
        away_team: &document.away_team,
        roster: &document.roster,
        events: document.events,
        home_stats: document.home_stats,
        away_stats: document.away_stats,
        player_stats: document.player_stats,
        frames,
    })
    .ok()
}

fn view_frames<'a>(document: &'a Document<'a>) -> Option<Vec<ViewFrame<'a>>> {
    let index_of: HashMap<&str, usize> = document
        .roster
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_ref(), index))
        .collect();
    let mut period = None;
    let mut score = None;
    let mut condition = None;
    document
        .frames
        .iter()
        .map(|frame| {
            let on_ball = match &frame.possession {
                Some(id) => Some(*index_of.get(id.as_ref())?),
                None => None,
            };
            let recorded = match &frame.extras {
                Some(extras) => Some(conditions(extras, &index_of)?),
                None => None,
            };
            Some(ViewFrame {
                t: frame.t_ms,
                period: when_changed(&mut period, Some(frame.period.as_ref())),
                ball: [frame.ball.x, frame.ball.y, frame.ball.z],
                score: when_changed(&mut score, Some([frame.score.home, frame.score.away])),
                on_ball,
                at: frame
                    .players
                    .iter()
                    .map(|player| player.on_pitch.then_some([player.x, player.y]))
                    .collect(),
                condition: when_changed(&mut condition, recorded),
            })
        })
        .collect()
}

/// `now` when it is known and not what was last passed on.
fn when_changed<T: PartialEq + Clone>(last: &mut Option<T>, now: Option<T>) -> Option<T> {
    if now.is_none() || *last == now {
        return None;
    }
    last.clone_from(&now);
    now
}

fn conditions(extras: &Extras, index_of: &HashMap<&str, usize>) -> Option<Vec<Option<u8>>> {
    let mut by_index = vec![None; index_of.len()];
    for agent in &extras.agents {
        by_index[*index_of.get(agent.id.as_ref())?] = Some(agent.cond);
    }
    Some(by_index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn frame(t_ms: u32, home: u8, conditions: [u8; 2]) -> Value {
        json!({
            "t_ms": t_ms, "period": "first_half",
            "ball": {"x": 52.51, "y": 34.02, "z": 0.3, "vx": 1.0, "vy": 0.0, "vz": 0.0},
            "possession": "b", "state": "in_play", "score": {"home": home, "away": 0},
            "players": [
                {"x": 2.44, "y": 34.41, "heading": 0.477, "on_pitch": true, "vx": 1.0, "vy": 0.2},
                {"x": 0.0, "y": 0.0, "heading": 0.0, "on_pitch": false},
                {"x": 90.1, "y": 12.0, "heading": 0.1, "on_pitch": true},
            ],
            "extras": {"phase": [1, 2], "agents": [
                {"id": "a", "cond": conditions[0], "act": 1},
                {"id": "b", "cond": conditions[1], "act": 1},
            ]},
        })
    }

    fn document(frames: Vec<Value>) -> Value {
        json!({
            "schema_version": 1, "home_team": "h", "away_team": "w", "seed": 7,
            "roster": ["a", "bench", "b"],
            "events": [{"t_ms": 500, "type": "goal", "side": "home", "scorer": "a"}],
            "home_stats": {"shots": 1}, "away_stats": {"shots": 0}, "player_stats": [],
            "frames": frames,
        })
    }

    fn view(document: &Value) -> Value {
        serde_json::from_str(&replay_for_viewing(&document.to_string()).expect("a view")).unwrap()
    }

    /// Given a stored replay
    /// When it is prepared for the viewer
    /// Then every position drawn, the holder, the events and the totals are the recorded ones.
    #[test]
    fn everything_the_viewer_shows_is_passed_on_exactly() {
        let shown = view(&document(vec![frame(0, 0, [90, 91])]));
        assert_eq!(shown["view_version"], 1);
        assert_eq!(shown["roster"], json!(["a", "bench", "b"]));
        assert_eq!(shown["events"][0]["scorer"], "a");
        assert_eq!(shown["home_stats"]["shots"], 1);
        let first = &shown["frames"][0];
        assert_eq!(first["ball"], json!([52.51, 34.02, 0.3]));
        assert_eq!(first["at"], json!([[2.44, 34.41], null, [90.1, 12.0]]));
        assert_eq!(first["on_ball"], 2);
        assert_eq!(first["condition"], json!([90, null, 91]));
        assert_eq!(first["period"], "first_half");
        assert_eq!(first["score"], json!([0, 0]));
    }

    /// Given frames in which the score and a condition change once
    /// When they are prepared
    /// Then period, score and conditions are written where they change and nowhere else.
    #[test]
    fn what_does_not_change_is_written_once() {
        let shown = view(&document(vec![
            frame(0, 0, [90, 91]),
            frame(500, 0, [90, 91]),
            frame(1000, 1, [90, 90]),
        ]));
        let frames = shown["frames"].as_array().unwrap();
        assert_eq!(frames[1].get("score"), None);
        assert_eq!(frames[1].get("condition"), None);
        assert_eq!(frames[2].get("period"), None);
        assert_eq!(frames[2]["score"], json!([1, 0]));
        assert_eq!(frames[2]["condition"], json!([90, null, 90]));
    }

    /// Given a text that is not a replay, or one whose holder is on no roster
    /// When it is prepared
    /// Then nothing is made of it.
    #[test]
    fn a_document_that_cannot_be_read_gives_no_view() {
        assert_eq!(replay_for_viewing("{"), None);
        assert_eq!(replay_for_viewing("{\"schema_version\":2}"), None);
        let mut stranger = document(vec![frame(0, 0, [90, 91])]);
        stranger["frames"][0]["possession"] = json!("nobody");
        assert_eq!(replay_for_viewing(&stranger.to_string()), None);
    }
}
