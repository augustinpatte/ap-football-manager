//! BALANCE19 C2: why does the delegated assistant never sign a free agent?
//!
//! `delegated_free_agent_signings <club_id> <seed> <days> [checkpoint_every]`: delegates every duty (Full),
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
    // Optional staging: on this day the MANAGER shortlists the best free agent the club would
    // start (his own, ordinary action; the assistant then looks into him like any shortlisted
    // player, and the rest is the real engine).
    let stage_day: Option<u32> = args.get(4).and_then(|v| v.parse().ok());
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game: Game = build_fm24_career(&path, &club, seed)?;
    game.delegation.apply_mode(DelegationMode::Full);
    funnel(&game, &club, 0);
    let options = RunOptions::seasons(1);
    for day in 1..=days {
        play_day(&mut game, options, 2026, day, &mut Quiet).map_err(|e| e.to_string())?;
        if Some(day) == stage_day && args.get(6).is_some() {
            // STAGING (documented): the club's scout had already reported on the N best free agents
            // the club would start. A report is exactly what a scout's visit leaves in the
            // dossier (an ability range around the true rating, as a 70-judging scout gives);
            // everything after it is the real delegated engine.
            let n: usize = args[6].parse().unwrap_or(3);
            let mut seniors: Vec<u8> = game
                .players
                .iter()
                .filter(|p| {
                    p.team_id.as_deref() == Some(club.as_str()) && p.squad_role == SquadRole::Senior
                })
                .map(|p| p.ovr)
                .collect();
            seniors.sort_unstable_by(|a, b| b.cmp(a));
            let bar = seniors.get(10).copied().unwrap_or(0);
            let today = game.clock.current_date.format("%Y-%m-%d").to_string();
            let mut fits: Vec<(String, String, u8, i32)> = game
                .players
                .iter()
                .filter(|p| p.is_on_free_market() && p.ovr >= bar)
                .map(|p| {
                    (
                        p.id.clone(),
                        p.match_name.clone(),
                        p.ovr,
                        domain::age::age_on_or_unknown(
                            game.clock.current_date.date_naive(),
                            &p.date_of_birth,
                        ),
                    )
                })
                .collect();
            fits.sort_by_key(|(id, _, ovr, _)| (std::cmp::Reverse(*ovr), id.clone()));
            let skip: usize = args.get(7).and_then(|v| v.parse().ok()).unwrap_or(0);
            for (id, name, ovr, age) in fits.into_iter().skip(skip).take(n) {
                // The second half of what a visit leaves: the attribute snapshot knowledge reads.
                let attributes = game
                    .players
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.attributes.clone());
                if let Some(attributes) = attributes {
                    game.scouted_players.retain(|s| s.player_id != id);
                    game.scouted_players.push(ofm_core::game::ScoutedPlayer {
                        player_id: id.clone(),
                        scouted_on: today.clone(),
                        attributes,
                    });
                }
                game.scouting_dossier
                    .reports
                    .push(ofm_core::scouting_dossier::ScoutReport {
                        player_id: id,
                        scout_id: "staged".into(),
                        scout_name: "Staged".into(),
                        scouted_on: today.clone(),
                        judging_ability: 70,
                        judging_potential: 70,
                        reports: 1,
                        ability: ofm_core::scouting_dossier::Range {
                            low: ovr.saturating_sub(4),
                            high: ovr.saturating_add(4).min(99),
                        },
                        potential: None,
                        age,
                        strengths: vec![],
                        weaknesses: vec![],
                    });
                println!("B19F|staged-report|day={day}|{name} ovr={ovr} age={age} (bar11={bar})");
            }
        } else if Some(day) == stage_day {
            let mut seniors: Vec<u8> = game
                .players
                .iter()
                .filter(|p| {
                    p.team_id.as_deref() == Some(club.as_str()) && p.squad_role == SquadRole::Senior
                })
                .map(|p| p.ovr)
                .collect();
            seniors.sort_unstable_by(|a, b| b.cmp(a));
            let bar = seniors.get(10).copied().unwrap_or(0);
            let rank: usize = args.get(5).and_then(|v| v.parse().ok()).unwrap_or(0);
            let mut candidates: Vec<&Player> = game
                .players
                .iter()
                .filter(|p| p.is_on_free_market() && p.ovr >= bar)
                .collect();
            candidates.sort_by_key(|p| (std::cmp::Reverse(p.ovr), p.id.clone()));
            let pick = candidates
                .get(rank)
                .map(|p| (p.id.clone(), p.match_name.clone(), p.ovr));
            match pick {
                Some((id, name, ovr)) => {
                    let added = ofm_core::scouting_dossier::shortlist_add(&mut game, &id);
                    println!(
                        "B19F|staged|day={day}|manager shortlists free agent {name} ovr={ovr} bar11={bar} -> {added:?}"
                    );
                }
                None => println!("B19F|staged|day={day}|no free agent reaches bar11={bar}"),
            }
        }
        if day % every == 0 {
            funnel(&game, &club, day);
        }
    }
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    if let Some(team) = game.teams.iter().find(|t| t.id == club) {
        println!(
            "B19F|books|wage_bill={}|wage_budget={}|transfer_budget={}",
            ofm_core::finances::calc_wages(&game, &club),
            team.wage_budget,
            team.transfer_budget
        );
    }
    for p in game.players.iter().filter(|p| {
        p.is_on_free_market() && game.scouted_players.iter().any(|s| s.player_id == p.id)
    }) {
        let probe = OfferTerms {
            weekly_wage: p.wage().max(1),
            contract_years: 0,
            signing_bonus: 0,
            promise_stepping_stone: false,
        };
        let i = assess_free_agent_interest(&game, &p.id, probe);
        println!(
            "B19F|knownFree|{} ovr={} wants={:?} seniorPlacesHeld={}",
            p.match_name,
            p.ovr,
            i.map(|i| (i.verdict, i.expected_wage, i.expected_years)),
            game.players
                .iter()
                .filter(|q| q.team_id.as_deref() == Some(club.as_str())
                    && q.squad_role == SquadRole::Senior)
                .count()
        );
    }
    for entry in &game.scouting_dossier.shortlist {
        let Some(p) = game.players.iter().find(|p| p.id == entry.player_id) else {
            continue;
        };
        let probe = OfferTerms {
            weekly_wage: p.wage().max(1),
            contract_years: 0,
            signing_bonus: 0,
            promise_stepping_stone: false,
        };
        let interest = assess_free_agent_interest(&game, &p.id, probe).map(|i| {
            format!(
                "{:?} wants {}/wk x{}y",
                i.verdict, i.expected_wage, i.expected_years
            )
        });
        println!(
            "B19F|shortlisted|{}|ovr={}|team={:?}|free={}|report={}|shelved={}|active={}|talks={}|interest={:?}",
            p.match_name,
            p.ovr,
            p.team_id,
            p.is_on_free_market(),
            game.scouting_dossier.report_on(&p.id).is_some(),
            game.delegation.recruitment.is_shelved(&p.id, &today),
            game.delegation.recruitment.is_active(&p.id),
            p.morale_core.free_agent_talks.len(),
            interest
        );
    }
    let scouts = game
        .staff
        .iter()
        .filter(|s| {
            s.team_id.as_deref() == Some(club.as_str()) && ofm_core::scouting::is_field_scout(s)
        })
        .count();
    println!(
        "B19F|scouting|fieldScouts={scouts}|assignmentsNow={}|reportsInDossier={}|shortlist={}",
        game.scouting_assignments.len(),
        game.scouting_dossier.reports.len(),
        game.scouting_dossier.shortlist.len()
    );
    for p in &game.players {
        for m in &p.movement_history {
            if m.date.as_str() < "2026-06-01" || m.to_team_id.as_deref() != Some(club.as_str()) {
                continue;
            }
            if matches!(m.kind, domain::player::PlayerMovementKind::InitialContract) {
                continue;
            }
            println!(
                "B19F|arrival|{}|{:?}|{}|ovr={}|fee={:?}|from={:?}|squad_role={:?}|team_now={:?}|stats={:?}",
                m.date,
                m.kind,
                p.match_name,
                p.ovr,
                m.fee,
                m.from_team_name,
                p.squad_role,
                p.team_id,
                p.stats
            );
        }
    }
    let log: Vec<String> = game
        .delegation
        .log
        .iter()
        .filter(|e| {
            e.title_key.contains("ecruit")
                || e.title_key.contains("free")
                || e.title_key.contains("Free")
                || e.title_key.contains("signed")
                || e.title_key.contains("bid")
        })
        .map(|e| format!("{} {} {:?}", e.date, e.title_key, e.params))
        .collect();
    println!("B19F|freeAgentLog|{}", log.join(" ; "));
    Ok(())
}
