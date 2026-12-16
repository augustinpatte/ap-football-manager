use chrono::NaiveDate;

use super::*;
use crate::dynamics::testkit::{arrived, game, played, player};

fn on() -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 2, 22).unwrap()
}

/// Given a young captain, a long-serving leader, and a veteran who arrived last month with high
/// leadership
/// Then the captain and the long-serving player lead, and the veteran is a newcomer.
#[test]
fn a_young_captain_leads_and_a_new_veteran_does_not_outrank_the_room() {
    let mut young = played(player("young", 60), 25);
    young.date_of_birth = "2006-01-01".into();
    young.attributes.leadership = 55;
    let mut stalwart = played(arrived(player("stalwart", 60), "2021-07-01"), 40);
    stalwart.attributes.leadership = 85;
    let mut veteran = arrived(player("veteran", 60), "2027-01-20");
    veteran.date_of_birth = "1992-01-01".into();
    veteran.attributes.leadership = 90;
    veteran.attributes.teamwork = 90;
    let mut game = game(vec![young, stalwart, veteran, player("plain", 60)]);
    game.teams[0].match_roles.captain = Some("young".into());

    let room = hierarchy(&game, "club", on());
    let tier = |id: &str| room.iter().find(|s| s.player_id == id).map(|s| s.tier);
    assert_eq!(tier("young"), Some(Tier::Leader));
    assert_eq!(tier("stalwart"), Some(Tier::Leader));
    assert_eq!(tier("veteran"), Some(Tier::Newcomer));
    let mut lead = leaders(&game, "club", on());
    lead.sort();
    assert_eq!(lead, vec!["stalwart", "young"]);
}

/// Given many players of leader quality
/// Then only three lead, the captain among them.
#[test]
fn a_room_has_at_most_three_leaders() {
    let players: Vec<Player> = (0..8)
        .map(|i| {
            let mut p = played(arrived(player(&format!("p{i}"), 60), "2020-07-01"), 40);
            p.attributes.leadership = 90;
            p
        })
        .collect();
    let mut game = game(players);
    game.teams[0].match_roles.captain = Some("p7".into());
    let leaders = leaders(&game, "club", on());
    assert_eq!(leaders.len(), LEADERS_MOST);
    assert!(leaders.contains(&"p7".to_string()));
}
