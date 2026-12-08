//! DATA17: the squads a career opens with, for an audit of the imported world's strength.
//!
//! `opening_squad_strength <managed_club_id>` builds a career of the world named by `APFM_WORLD_JSON` and
//! writes, for every club of a domestic league, one JSON line: its league, its registered seniors
//! (those playing for it today) and its other players, with rating, potential, position group and
//! age. A script joins these with the source's own abilities.

use chrono::NaiveDate;
use domain::league::{CompetitionScope, CompetitionType};
use domain::player::{Player, SquadRole};
use season_harness::fm24::{build_fm24_career, world_path_from_env};

fn group(player: &Player) -> usize {
    ofm_core::squad_floor::group_index(&player.natural_position)
}

fn main() -> Result<(), String> {
    let club = std::env::args()
        .nth(1)
        .ok_or("usage: opening_squad_strength <club_id>")?;
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON is not a file")?;
    let game = build_fm24_career(&path, &club, 1)?;
    let today = game.clock.current_date.date_naive();
    let age = |p: &Player| {
        NaiveDate::parse_from_str(&p.date_of_birth, "%Y-%m-%d")
            .map_or(0, |born| today.years_since(born).unwrap_or(0))
    };
    for league in game
        .competitions
        .iter()
        .filter(|c| c.scope == CompetitionScope::Domestic && c.kind == CompetitionType::League)
    {
        for team_id in &league.participant_ids {
            let squad: Vec<serde_json::Value> = game
                .players
                .iter()
                .filter(|p| p.team_id.as_deref() == Some(team_id.as_str()) && !p.retired)
                .map(|p| {
                    serde_json::json!({
                        "id": p.id,
                        "ovr": p.ovr,
                        "pot": p.potential,
                        "group": group(p),
                        "age": age(p),
                        "senior": p.squad_role == SquadRole::Senior,
                        "loanedIn": p.active_loan.is_some(),
                    })
                })
                .collect();
            let name = game
                .teams
                .iter()
                .find(|t| t.id == *team_id)
                .map(|t| t.name.clone())
                .unwrap_or_default();
            println!(
                "{}",
                serde_json::json!({"league": league.id, "team": team_id, "name": name, "squad": squad})
            );
        }
    }
    Ok(())
}
