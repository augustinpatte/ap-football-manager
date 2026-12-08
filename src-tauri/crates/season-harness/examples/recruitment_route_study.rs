//! REALISM18 D4: which recruitment route a delegated constrained club uses when a position group
//! is suddenly short (long injuries to its defenders and its reserve goalkeeper), staged on the
//! real engine from a real world.
//!
//! `recruitment_route_study <club_id> <seed> <days> <group 0..3> <injured_count> [broke]`: delegates every duty
//! (Full), injures the club's `injured_count` best players of the group for 200 days, plays `days`
//! days and prints every arrival of the club with its route. Lines start with `R18D|`.
use domain::delegation::DelegationMode;
use domain::player::{Injury, PlayerMovementKind};
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::fm24::{build_fm24_career, world_path_from_env};

struct Quiet;
impl SeasonObserver for Quiet {}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let club = args.first().ok_or("club")?.clone();
    let seed: u64 = args.get(1).ok_or("seed")?.parse().map_err(|_| "seed")?;
    let days: u32 = args.get(2).ok_or("days")?.parse().map_err(|_| "days")?;
    let group: usize = args.get(3).ok_or("group")?.parse().map_err(|_| "group")?;
    let injured: usize = args
        .get(4)
        .ok_or("injured")?
        .parse()
        .map_err(|_| "injured")?;
    let broke = args.get(5).is_some_and(|a| a == "broke");
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game: Game = build_fm24_career(&path, &club, seed)?;
    game.delegation.apply_mode(DelegationMode::Full);
    if broke && let Some(team) = game.teams.iter_mut().find(|t| t.id == club) {
        // No money to buy with: the transfer budget is spent, the wage budget barely covers the bill.
        team.transfer_budget = 0;
        println!("R18D|staged: transfer budget 0");
    }
    println!(
        "R18D|market: free agents {} / loan-listed {}",
        game.players
            .iter()
            .filter(|p| p.team_id.is_none() && !p.retired)
            .count(),
        game.players.iter().filter(|p| p.loan_listed).count()
    );
    let mut seniors: Vec<usize> = (0..game.players.len())
        .filter(|&i| {
            let p = &game.players[i];
            p.team_id.as_deref() == Some(club.as_str())
                && p.squad_role == domain::player::SquadRole::Senior
                && ofm_core::squad_floor::group_index(&p.natural_position) == group
        })
        .collect();
    seniors.sort_by_key(|&i| std::cmp::Reverse(game.players[i].ovr));
    println!("R18D|group {group} of {club}: {} seniors", seniors.len());
    for &i in seniors.iter().take(injured) {
        game.players[i].injury = Some(Injury {
            name: "Staged".into(),
            days_remaining: 200,
        });
        println!(
            "R18D|injured|{}|ovr={}",
            game.players[i].match_name, game.players[i].ovr
        );
    }
    let options = RunOptions::seasons(1);
    for day in 1..=days {
        play_day(&mut game, options, 2026, day, &mut Quiet).map_err(|e| e.to_string())?;
    }
    for p in &game.players {
        for m in &p.movement_history {
            if m.date.as_str() < "2026-06-01" || m.to_team_id.as_deref() != Some(club.as_str()) {
                continue;
            }
            if matches!(m.kind, PlayerMovementKind::InitialContract) {
                continue;
            }
            println!(
                "R18D|arrival|{}|{:?}|{}|ovr={}|fee={:?}|from={:?}",
                m.date, m.kind, p.match_name, p.ovr, m.fee, m.from_team_name
            );
        }
    }
    let log: Vec<_> = game
        .delegation
        .log
        .iter()
        .filter(|e| {
            e.title_key.contains("loan")
                || e.title_key.contains("recruit")
                || e.title_key.contains("free")
        })
        .map(|e| format!("{} {}", e.date, e.title_key))
        .collect();
    println!("R18D|log|{}", log.join(" ; "));
    Ok(())
}
