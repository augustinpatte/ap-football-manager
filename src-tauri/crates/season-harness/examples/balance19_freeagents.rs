//! BALANCE19 C2: why does the delegated assistant never sign a free agent?
//!
//! `balance19_freeagents <club_id> <seed> <days> [checkpoint_every]`: delegates every duty (Full),
//! plays `days` days from 1 June and, at each checkpoint, prints the funnel of the free agents the
//! club could sign: all of them, those the club legitimately knows (the assistant never looks at
//! anyone else), those who would make its best eighteen, and how those would answer an offer at
//! the wage they expect. Lines start with `B19F|`. The assistant's own free-agent log lines close
//! the run, so the funnel can be read against what it actually did.
use domain::delegation::DelegationMode;
use domain::player::{Player, SquadRole};
use ofm_core::contracts::{InterestLevel, OfferTerms, assess_free_agent_interest};
use ofm_core::game::Game;
use ofm_core::player_knowledge::{PlayerKnowledge, player_knowledge};
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::fm24::{build_fm24_career, world_path_from_env};

struct Quiet;
impl SeasonObserver for Quiet {}

fn funnel(game: &Game, club: &str, day: u32) {
    let mut seniors: Vec<&Player> = game
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(club) && p.squad_role == SquadRole::Senior)
        .collect();
    seniors.sort_by_key(|p| std::cmp::Reverse(p.ovr));
    let at = |n: usize| seniors.get(n).map_or(0, |p| p.ovr);
    let (eleventh, eighteenth) = (at(10), at(17));
    let free: Vec<&Player> = game
        .players
        .iter()
        .filter(|p| p.is_on_free_market())
        .collect();
    let mut known = (0, 0, 0, 0); // own, known, scouted, unknown
    for p in &free {
        match player_knowledge(game, p) {
            PlayerKnowledge::Own => known.0 += 1,
            PlayerKnowledge::Known => known.1 += 1,
            PlayerKnowledge::Scouted { .. } => known.2 += 1,
            PlayerKnowledge::Unknown => known.3 += 1,
        }
    }
    let usable = |p: &&Player| p.ovr > eighteenth;
    let starters = |p: &&Player| p.ovr >= eleventh;
    let useful: Vec<&Player> = free.iter().copied().filter(usable).collect();
    let (mut keen, mut hesitant, mut unlikely, mut errors) = (0, 0, 0, 0);
    let mut why = std::collections::BTreeMap::<String, usize>::new();
    let mut useful_known = 0;
    for p in &useful {
        let probe = OfferTerms {
            weekly_wage: p.wage().max(1),
            contract_years: 0,
            signing_bonus: 0,
            promise_stepping_stone: false,
        };
        let known_to_club = matches!(
            player_knowledge(game, p),
            PlayerKnowledge::Known | PlayerKnowledge::Scouted { .. }
        );
        useful_known += usize::from(known_to_club);
        match assess_free_agent_interest(game, &p.id, probe).and_then(|first| {
            assess_free_agent_interest(
                game,
                &p.id,
                OfferTerms {
                    weekly_wage: first.expected_wage,
                    contract_years: first.expected_years,
                    ..probe
                },
            )
        }) {
            Ok(i) => match i.verdict {
                InterestLevel::Keen => keen += 1,
                InterestLevel::Hesitant => hesitant += 1,
                InterestLevel::Unlikely => unlikely += 1,
            },
            Err(e) => {
                errors += 1;
                *why.entry(e).or_default() += 1;
            }
        }
    }
    // Where was each free agent last seen? The club he left (the latest movement out of one), else
    // the club of his latest recorded season.
    let division = ofm_core::end_of_season::club_league_table(game, club).map(|l| l.id.clone());
    let last_club = |p: &Player| -> Option<String> {
        p.movement_history
            .iter()
            .rev()
            .find_map(|m| m.from_team_id.clone())
            .or_else(|| {
                p.career
                    .iter()
                    .rev()
                    .find(|c| !c.synthetic)
                    .map(|c| c.team_id.clone())
            })
    };
    let (mut with_last, mut in_division, mut useful_in_division, mut best_in_division) =
        (0, 0, 0, 0u8);
    for p in &free {
        let Some(last) = last_club(p) else { continue };
        with_last += 1;
        let same = division.is_some()
            && ofm_core::end_of_season::club_league_table(game, &last).map(|l| l.id.clone())
                == division;
        if same {
            in_division += 1;
            best_in_division = best_in_division.max(p.ovr);
            if p.ovr > eighteenth {
                useful_in_division += 1;
            }
        }
    }
    println!(
        "B19F|day={day}|club={club}|lastClubKnown={with_last}|lastClubInMyDivision={in_division}|ofThoseMakeBest18={useful_in_division}|bestOfThem={best_in_division}"
    );
    let best = free.iter().map(|p| p.ovr).max().unwrap_or(0);
    println!(
        "B19F|day={day}|club={club}|bar11={eleventh}|bar18={eighteenth}|freeAgents={}|bestFree={best}|knowledge own/known/scouted/unknown={}/{}/{}/{}|makeBest18={}|asStarter={}|makeBest18AndKnown={useful_known}|interest keen/hesitant/unlikely/err={keen}/{hesitant}/{unlikely}/{errors}",
        free.len(),
        known.0,
        known.1,
        known.2,
        known.3,
        useful.len(),
        free.iter().copied().filter(starters).count(),
    );
    if !why.is_empty() {
        println!("B19F|day={day}|club={club}|assessmentErrors|{why:?}");
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let club = args.first().ok_or("club")?.clone();
    let seed: u64 = args.get(1).ok_or("seed")?.parse().map_err(|_| "seed")?;
    let days: u32 = args.get(2).ok_or("days")?.parse().map_err(|_| "days")?;
    let every: u32 = args.get(3).map_or(30, |v| v.parse().unwrap_or(30));
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game: Game = build_fm24_career(&path, &club, seed)?;
    game.delegation.apply_mode(DelegationMode::Full);
    funnel(&game, &club, 0);
    let options = RunOptions::seasons(1);
    for day in 1..=days {
        play_day(&mut game, options, 2026, day, &mut Quiet).map_err(|e| e.to_string())?;
        if day % every == 0 {
            funnel(&game, &club, day);
        }
    }
    let log: Vec<String> = game
        .delegation
        .log
        .iter()
        .filter(|e| e.title_key.contains("free") || e.title_key.contains("Free"))
        .map(|e| format!("{} {}", e.date, e.title_key))
        .collect();
    println!("B19F|freeAgentLog|{}", log.join(" ; "));
    Ok(())
}
