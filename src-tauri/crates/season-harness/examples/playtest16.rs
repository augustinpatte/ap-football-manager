//! PLAYTEST16: what a delegated club does with its squad, measured from public game state.
//!
//! `playtest16 run <club_id> <seed> <days> <out_dir> [--manual] [--prudent]
//!             [--selling flexible|balanced|firm|veryFirm]
//!             [--buying economical|balanced|ambitious] [--squad-size N] [--no-replace-first]`
//! `playtest16 inspect <saves_dir> <save_id>`
//!
//! `run` builds a career at `club_id` of the world named by `APFM_WORLD_JSON`, hands every duty to
//! the assistant under Total authority (the owner's own configuration), plays `days` days through
//! the real daily turn (rolling a completed season over), and writes one `P16|...` line per
//! measure. `inspect` loads a **copy** of a save (loading may rewrite it) and prints the same
//! snapshot. The policy flags are written into the delegation state through serde, so one source
//! file builds against a game that does not know them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;

use db::save_manager::SaveManager;
use domain::delegation::{DelegationMode, DelegationState};
use domain::player::{LoanOfferStatus, Player, PlayerMovementKind, SquadRole, TransferOfferStatus};
use ofm_core::end_of_season::is_season_complete;
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, play_day, roll_season_over};
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::registration_oracle::commitments_by_club;

struct Quiet;
impl SeasonObserver for Quiet {}

fn today(game: &Game) -> String {
    game.clock.current_date.format("%Y-%m-%d").to_string()
}

fn group(player: &Player) -> usize {
    ofm_core::squad_floor::group_index(&player.natural_position)
}

const GROUPS: [&str; 4] = ["GK", "DEF", "MID", "FWD"];

/// The registered, non-retired seniors playing for the club (loanees in included).
fn seniors<'a>(game: &'a Game, club: &str) -> Vec<&'a Player> {
    game.players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some(club) && !p.retired && p.squad_role == SquadRole::Senior
        })
        .collect()
}

fn mean(values: &[u8]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().map(|v| f64::from(*v)).sum::<f64>() / values.len() as f64
}

/// The best 1-4-3-3 by rating, and the best eighteen.
fn quality(game: &Game, club: &str) -> (f64, f64, [(usize, f64); 4]) {
    let mut by_group: [Vec<u8>; 4] = Default::default();
    let mut all = Vec::new();
    for player in seniors(game, club) {
        by_group[group(player)].push(player.ovr);
        all.push(player.ovr);
    }
    for list in &mut by_group {
        list.sort_unstable_by(|a, b| b.cmp(a));
    }
    all.sort_unstable_by(|a, b| b.cmp(a));
    let mut eleven: Vec<u8> = Vec::new();
    for (index, starters) in [1usize, 4, 3, 3].into_iter().enumerate() {
        eleven.extend(by_group[index].iter().take(starters).copied());
    }
    // A hole in a group counts as an empty shirt, not as a smaller side.
    let xi = eleven.iter().map(|v| f64::from(*v)).sum::<f64>() / 11.0;
    let best18 = mean(&all[..all.len().min(18)]);
    let depth = std::array::from_fn(|index| {
        let list = &by_group[index];
        let cap = [2usize, 8, 6, 5][index];
        (list.len(), mean(&list[..list.len().min(cap)]))
    });
    (xi, best18, depth)
}

fn pending_for(game: &Game, club: &str) -> (usize, usize, u64) {
    let mut purchases = 0;
    let mut loans = 0;
    let mut fees = 0;
    for player in &game.players {
        for offer in &player.transfer_offers {
            if offer.from_team_id == club
                && offer.status == TransferOfferStatus::PendingRegistration
            {
                purchases += 1;
                fees += offer.fee;
            }
        }
        loans += player
            .loan_offers
            .iter()
            .filter(|o| o.from_team_id == club && o.status == LoanOfferStatus::PendingRegistration)
            .count();
    }
    (purchases, loans, fees)
}

fn snapshot(game: &Game, club: &str, tag: &str) -> Vec<String> {
    let ids: HashSet<String> = game.teams.iter().map(|t| t.id.clone()).collect();
    let all = commitments_by_club(&game.players, &ids);
    let c = all.get(club).copied().unwrap_or_default();
    let team = game.teams.iter().find(|t| t.id == club);
    let (xi, best18, depth) = quality(game, club);
    let (purchases, loans, fees) = pending_for(game, club);
    let bill = ofm_core::finances::calc_wages(game, club);
    let over = all.values().filter(|c| c.is_over_by_registration()).count();
    let over_commit = all.values().filter(|c| c.is_over_by_commitments()).count();
    let mut lines = vec![format!(
        "P16|snapshot|{tag}|{}|registered={} held={} pendingBuy={} pendingLoan={} loanedIn={} youth={} unregistered={} loanedOutNoPlace={} owned={} usable={} xi={xi:.2} best18={best18:.2} cash={} tbudget={} wbudget={} wbill={bill} pendingFees={fees} clubsOver30={over} clubsOverCommit={over_commit}",
        today(game),
        c.registered,
        c.loaned_out_seniors,
        purchases,
        loans,
        c.loaned_in,
        c.academy,
        c.unregistered,
        c.loaned_out_others,
        c.contracted,
        c.recruitment_capacity(),
        team.map_or(0, |t| t.finance),
        team.map_or(0, |t| t.transfer_budget),
        team.map_or(0, |t| t.wage_budget),
    )];
    lines.push(format!(
        "P16|depth|{tag}|{}",
        depth
            .iter()
            .enumerate()
            .map(|(i, (n, m))| format!("{}={n}@{m:.1}", GROUPS[i]))
            .collect::<Vec<_>>()
            .join(" ")
    ));
    lines
}

fn held_places(game: &Game, club: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for p in &game.players {
        if p.retired || p.team_id.as_deref() == Some(club) || p.squad_role != SquadRole::Senior {
            continue;
        }
        let Some(loan) = p.active_loan.as_ref() else {
            continue;
        };
        if loan.parent_team_id != club {
            continue;
        }
        lines.push(format!(
            "P16|loanOut|{}|ovr={} age={} to={}({}) ends={} placeHeld={}",
            p.match_name,
            p.ovr,
            domain::age::age_on_or_unknown(game.clock.current_date.date_naive(), &p.date_of_birth),
            game.team_name_or_id(&loan.loan_team_id),
            loan.loan_team_id,
            loan.end_date,
            loan.return_place_held,
        ));
    }
    lines
}

fn squad_list(game: &Game, club: &str) -> Vec<String> {
    let mut players: Vec<&Player> = game
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(club) && !p.retired)
        .filter(|p| p.squad_role != SquadRole::Youth)
        .collect();
    players.sort_by(|a, b| group(a).cmp(&group(b)).then(b.ovr.cmp(&a.ovr)));
    players
        .iter()
        .map(|p| {
            format!(
                "P16|player|{}|{}|ovr={} pot={} age={} role={:?} wage={} value={} listed={} loanedIn={}",
                p.match_name,
                GROUPS[group(p)],
                p.ovr,
                p.potential,
                domain::age::age_on_or_unknown(
                    game.clock.current_date.date_naive(),
                    &p.date_of_birth
                ),
                p.squad_role,
                p.wage(),
                p.market_value,
                p.transfer_listed,
                p.active_loan.is_some(),
            )
        })
        .collect()
}

fn delegation_summary(game: &Game) -> Vec<String> {
    let d = &game.delegation;
    let mut lines = vec![format!(
        "P16|delegation|mode={:?} limits={:?} proposals={} active={} approaches={} shelved={}",
        d.mode(),
        d.limits,
        d.proposals.len(),
        d.recruitment.active.len(),
        d.recruitment.approaches.len(),
        d.recruitment.shelved.len(),
    )];
    for proposal in &d.proposals {
        lines.push(format!(
            "P16|proposal|{}|{:?}|{}|{:?}",
            proposal.created, proposal.duty, proposal.title_key, proposal.params
        ));
    }
    lines
}

/// Every movement the ledger gained since the last look that names the club.
struct Moves {
    seen: HashMap<String, usize>,
}

impl Moves {
    fn new(game: &Game) -> Self {
        Self {
            seen: game
                .players
                .iter()
                .map(|p| (p.id.clone(), p.movement_history.len()))
                .collect(),
        }
    }

    fn new_lines(&mut self, game: &Game, club: &str) -> Vec<String> {
        let mut lines = Vec::new();
        for p in &game.players {
            let from = self.seen.get(&p.id).copied().unwrap_or(0);
            if p.movement_history.len() == from {
                continue;
            }
            for entry in p.movement_history.iter().skip(from) {
                let out = entry.from_team_id.as_deref() == Some(club);
                let into = entry.to_team_id.as_deref() == Some(club);
                if !(out || into) || entry.kind == PlayerMovementKind::Renewal {
                    continue;
                }
                let direction = if out && into {
                    "same"
                } else if into {
                    "in"
                } else {
                    "out"
                };
                lines.push(format!(
                    "P16|move|{}|{direction}|{:?}|{}|{}|ovr={} age={} role={:?}|{}",
                    entry.date,
                    entry.kind,
                    p.match_name,
                    GROUPS[group(p)],
                    p.ovr,
                    domain::age::age_on_or_unknown(
                        game.clock.current_date.date_naive(),
                        &p.date_of_birth
                    ),
                    p.squad_role,
                    serde_json::to_string(entry).unwrap_or_default(),
                ));
            }
            self.seen.insert(p.id.clone(), p.movement_history.len());
        }
        lines
    }
}

/// Who is registered at the club, to see promotions and departures the ledger does not name.
fn roles(game: &Game, club: &str) -> BTreeMap<String, SquadRole> {
    game.players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(club) && !p.retired)
        .map(|p| (p.id.clone(), p.squad_role))
        .collect()
}

struct Options {
    mode: DelegationMode,
    policy: serde_json::Map<String, serde_json::Value>,
}

fn options(flags: &[String]) -> Options {
    let mut mode = DelegationMode::Full;
    let mut policy = serde_json::Map::new();
    let mut iter = flags.iter();
    while let Some(flag) = iter.next() {
        match flag.as_str() {
            "--manual" => mode = DelegationMode::Manual,
            "--prudent" => mode = DelegationMode::Approval,
            "--selling" => {
                policy.insert("selling".into(), iter.next().cloned().into());
            }
            "--buying" => {
                policy.insert("buying".into(), iter.next().cloned().into());
            }
            "--squad-size" => {
                let size: u64 = iter.next().and_then(|v| v.parse().ok()).unwrap_or(25);
                policy.insert("preferred_squad_size".into(), size.into());
            }
            "--no-replace-first" => {
                policy.insert("secure_replacements".into(), false.into());
            }
            other => eprintln!("unknown flag {other}"),
        }
    }
    Options { mode, policy }
}

fn delegate(game: &mut Game, options: &Options) {
    game.delegation.apply_mode(options.mode);
    if options.policy.is_empty() {
        return;
    }
    let mut value = serde_json::to_value(&game.delegation).expect("the delegation serializes");
    value["negotiation"] = serde_json::Value::Object(options.policy.clone());
    game.delegation =
        serde_json::from_value::<DelegationState>(value).expect("the delegation deserializes");
}

fn run(club: &str, seed: u64, days: u32, out: &str, flags: &[String]) {
    let path = world_path_from_env().expect("APFM_WORLD_JSON names the world file");
    let mut game = build_fm24_career(&path, club, seed).expect("the career starts");
    let options = options(flags);
    delegate(&mut game, &options);
    let label = format!("{club}-s{seed}");
    std::fs::create_dir_all(out).expect("the output directory");
    let mut file = std::fs::File::create(format!("{out}/{label}.log")).expect("the log file");
    let mut emit = |lines: Vec<String>| {
        for line in lines {
            writeln!(file, "{line}").expect("the log is written");
        }
        file.flush().expect("the log is flushed");
    };
    let mut moves = Moves::new(&game);
    let mut seen_log: HashSet<String> = HashSet::new();
    let mut held_roles = roles(&game, club);
    let mut offers_seen: HashSet<String> = HashSet::new();
    emit(snapshot(&game, club, "open"));
    emit(held_places(&game, club));
    emit(squad_list(&game, club));
    emit(delegation_summary(&game));
    let mut window_open = false;
    let mut season = 1;
    let mut day_of_season = 0;
    let options_run = RunOptions::seasons(1);
    for day in 1..=days {
        if is_season_complete(&game) {
            emit(snapshot(&game, club, &format!("seasonEnd{season}")));
            emit(squad_list(&game, club));
            roll_season_over(&mut game, options_run, season, &mut Quiet).expect("the rollover");
            emit(snapshot(&game, club, &format!("afterRollover{season}")));
            season += 1;
            day_of_season = 0;
        }
        day_of_season += 1;
        play_day(&mut game, options_run, season, day_of_season, &mut Quiet).expect("the day");
        emit(moves.new_lines(&game, club));
        // The delegation history is capped, so it is read as it grows.
        let fresh: Vec<String> = game
            .delegation
            .log
            .iter()
            .map(|e| {
                format!(
                    "P16|log|{}|{:?}|{}|{:?}|{:?}",
                    e.date, e.duty, e.title_key, e.outcome, e.params
                )
            })
            .filter(|line| seen_log.insert(line.clone()))
            .filter(|line| !line.contains("|Scouting|") && !line.contains("|Training|"))
            .collect();
        emit(fresh);
        // Promotions from the academy and moves between lists.
        let now = roles(&game, club);
        let changed: Vec<String> = now
            .iter()
            .filter_map(|(id, role)| {
                let before = held_roles.get(id)?;
                (before != role).then(|| {
                    let p = game.players.iter().find(|p| &p.id == id)?;
                    Some(format!(
                        "P16|role|{}|{}|{before:?}->{role:?}|ovr={}",
                        today(&game),
                        p.match_name,
                        p.ovr
                    ))
                })?
            })
            .collect();
        held_roles = now;
        emit(changed);
        let incoming: Vec<String> = game
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(club))
            .flat_map(|p| p.transfer_offers.iter().map(move |o| (p, o)))
            .filter(|(_, o)| offers_seen.insert(o.id.clone()))
            .map(|(p, o)| {
                format!(
                    "P16|offer|{}|{}|from={} fee={} value={} ovr={}",
                    today(&game),
                    p.match_name,
                    o.from_team_id,
                    o.fee,
                    p.market_value,
                    p.ovr
                )
            })
            .collect();
        emit(incoming);
        let open = format!("{:?}", game.season_context.transfer_window.status) != "Closed";
        if window_open && !open {
            emit(snapshot(&game, club, &format!("windowClosed{season}")));
            emit(squad_list(&game, club));
        }
        window_open = open;
        if day % 30 == 0 || day == 183 || day == days {
            emit(snapshot(&game, club, &format!("day{day}")));
            emit(delegation_summary(&game));
        }
        if day == 183 || day == days {
            emit(held_places(&game, club));
            emit(squad_list(&game, club));
        }
    }
    println!("P16 done {label}");
}

fn inspect(saves_dir: &str, save_id: &str) {
    let mut saves = SaveManager::init(std::path::Path::new(saves_dir)).expect("the save folder");
    let game = saves.load_game(save_id).expect("the save loads");
    let club = game
        .manager
        .team_id
        .clone()
        .expect("the manager has a club");
    println!(
        "P16|save|club={club} name={} date={} window={:?}",
        game.team_name_or_id(&club),
        today(&game),
        game.season_context.transfer_window,
    );
    for lines in [
        snapshot(&game, &club, "save"),
        held_places(&game, &club),
        squad_list(&game, &club),
        delegation_summary(&game),
    ] {
        for line in lines {
            println!("{line}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("run") if args.len() >= 5 => run(
            &args[1],
            args[2].parse().expect("a seed"),
            args[3].parse().expect("a day count"),
            &args[4],
            &args[5..],
        ),
        Some("inspect") if args.len() >= 3 => inspect(&args[1], &args[2]),
        _ => eprintln!(
            "usage: playtest16 run <club> <seed> <days> <out> [flags] | inspect <dir> <id>"
        ),
    }
}
