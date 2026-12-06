//! What an imported source records about a player's career before this game began.
//!
//! Kept apart from [`crate::player::Player::career`], which holds the seasons this game played (or
//! a generated world invented): nothing here is counted, awarded or priced by the simulation. A
//! profile shows it, as the source states it.

use serde::{Deserialize, Serialize};

/// Which matches a source's appearance and goal counts cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatScope {
    /// League matches only: no cups, continental or international matches.
    #[default]
    League,
    AllCompetitions,
}

/// One spell at one club in one season. A season can hold several (a transfer, a loan).
/// A count the source does not record is `None`, never zero.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BackgroundSpell {
    /// The first calendar year of the season: 2017 for 2017/18.
    pub season: u32,
    pub club_name: String,
    /// The world's team id, when the club is part of the world. A club outside it keeps only
    /// its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_id: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loan: bool,
    /// A youth-side spell, as the source classes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub youth: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearances: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goals: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assists: Option<u32>,
}

/// A real player's recorded past.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CareerBackground {
    #[serde(default)]
    pub scope: StatScope,
    /// Oldest first; spells of one season in the order the source holds them. A season after the
    /// last one here is not known to be empty: it is not recorded.
    pub spells: Vec<BackgroundSpell>,
}

/// One imported player's recorded past, with what proves it is his: the world he came from names
/// him by id, full name and birth date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedCareer {
    pub id: String,
    pub full_name: String,
    pub date_of_birth: String,
    #[serde(default)]
    pub background: Option<CareerBackground>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{Player, PlayerAttributes, Position};
    use crate::retired_player::RetiredPlayer;

    fn player() -> Player {
        let attributes: PlayerAttributes = serde_json::from_str(
            r#"{"pace":50,"stamina":50,"strength":50,"agility":50,"passing":50,"shooting":50,
            "tackling":50,"dribbling":50,"defending":50,"positioning":50,"vision":50,
            "decisions":50,"composure":50,"aggression":50,"teamwork":50,"leadership":50,
            "handling":50,"reflexes":50,"aerial":50}"#,
        )
        .expect("attributes");
        Player::new(
            "fm-p-1".into(),
            "K".into(),
            "Real One".into(),
            "1998-12-20".into(),
            "FR".into(),
            Position::Forward,
            attributes,
        )
    }

    fn background() -> CareerBackground {
        CareerBackground {
            scope: StatScope::League,
            spells: vec![BackgroundSpell {
                season: 2017,
                club_name: "Paris Saint-Germain".into(),
                team_id: Some("fm-c-498".into()),
                loan: true,
                youth: false,
                appearances: Some(27),
                goals: Some(13),
                assists: None,
            }],
        }
    }

    /// Given a spell whose assists the source does not record, when it is serialized, then the
    /// field is absent rather than a zero, and it reads back as unknown.
    #[test]
    fn an_unknown_count_is_absent_not_zero() {
        let json = serde_json::to_value(background()).expect("serialize");

        assert!(json["spells"][0].get("assists").is_none());
        let read: CareerBackground = serde_json::from_value(json).expect("read");
        assert_eq!(read, background());
    }

    /// Given a player written before the field existed, when read, then he has no background.
    #[test]
    fn a_player_from_before_the_field_has_no_background() {
        let mut json = serde_json::to_value(player()).expect("serialize");
        json.as_object_mut().expect("object").remove("background");

        let read: Player = serde_json::from_value(json).expect("read");

        assert_eq!(read.background, None);
    }

    /// Given a player with a background, when the state is prepared for the screens, then it is
    /// left out: only the profile that asks for a history receives it.
    #[test]
    fn the_background_is_not_sent_with_the_whole_game_state() {
        let mut one = player();
        one.background = Some(background());

        one.elide_history_for_wire();

        assert_eq!(one.background, None);
    }

    /// Given a real player with a recorded past, when he retires into the archive and is shown
    /// again, then the past is still there.
    #[test]
    fn a_retired_player_keeps_his_recorded_past() {
        let mut one = player();
        one.background = Some(background());

        let record = RetiredPlayer::from_player(&one, "2035-06-30", 2035);

        assert_eq!(record.to_player().background, Some(background()));
    }
}
