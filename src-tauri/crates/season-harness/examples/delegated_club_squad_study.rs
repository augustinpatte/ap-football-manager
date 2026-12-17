//! PLAYTEST16: what a delegated club does with its squad, measured from public game state.
//!
//! `delegated_club_squad_study run <club_id> <seed> <days> <out_dir> [--manual] [--prudent]
//!             [--selling flexible|balanced|firm|veryFirm]
//!             [--buying economical|balanced|ambitious] [--squad-size N] [--no-replace-first]`
//! `delegated_club_squad_study continue <saves_dir> <save_id> <days> <out_dir> [flags]`
//! `delegated_club_squad_study offers <club_id> <seed> <out_dir>`
//! `delegated_club_squad_study inspect <saves_dir> <save_id>`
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
    /// Writes one `P24|funnel` line a week: the recruitment status as the screens read it, the
    /// open talks and the proposals waiting.
    funnel: bool,
    /// Answers every waiting recruitment proposal with a yes each day, as an attentive owner would.
    approve: bool,
}

fn options(flags: &[String]) -> Options {
    let mut mode = DelegationMode::Full;
    let mut policy = serde_json::Map::new();
    let (mut funnel, mut approve) = (false, false);
    let mut iter = flags.iter();
    while let Some(flag) = iter.next() {
        match flag.as_str() {
            "--manual" => mode = DelegationMode::Manual,
            "--prudent" => mode = DelegationMode::Approval,
            "--funnel" => funnel = true,
            "--approve" => approve = true,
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
    Options {
        mode,
        policy,
        funnel,
        approve,
    }
}

fn delegate(game: &mut Game, options: &Options) {
    game.delegation.apply_mode(options.mode);
    if !options.policy.is_empty() {
        write_policy(game, options);
    }
}

fn write_policy(game: &mut Game, options: &Options) {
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
    observe(game, club, &format!("{club}-s{seed}"), days, out, &options);
}

/// A copy of a save, played on with the delegation it holds (plus any policy flags).
fn carry_on(saves_dir: &str, save_id: &str, days: u32, out: &str, flags: &[String]) {
    let mut game = load(saves_dir, save_id);
    let club = game
        .manager
        .team_id
        .clone()
        .expect("the manager has a club");
    let options = options(flags);
    if !options.policy.is_empty() {
        write_policy(&mut game, &options);
    }
    observe(game, &club, &format!("save-{club}"), days, out, &options);
}

/// Plays `days` days from `game` as it stands, writing what happens to the club.
fn observe(mut game: Game, club: &str, label: &str, days: u32, out: &str, flags: &Options) {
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
    let mut last_quality = {
        let (xi, best18, _) = quality(&game, club);
        (xi, best18)
    };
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
        if flags.approve {
            approve_recruitment(&mut game);
        }
        play_day(&mut game, options_run, season, day_of_season, &mut Quiet).expect("the day");
        if flags.funnel && day % 7 == 0 {
            emit(vec![funnel_line(&game, day)]);
        }
        let move_lines = moves.new_lines(&game, club);
        let moved = !move_lines.is_empty();
        emit(move_lines);
        // GAMEPLAY28.1: the club's quality on the day it changes, in true ratings, with the stage
        // of any exchange in hand, so a transaction's net effect is read where it happens.
        let (xi_now, best18_now, _) = quality(&game, club);
        if moved
            || (xi_now - last_quality.0).abs() > 0.004
            || (best18_now - last_quality.1).abs() > 0.004
        {
            let all: HashSet<String> = game.teams.iter().map(|t| t.id.clone()).collect();
            let registered = commitments_by_club(&game.players, &all)
                .get(club)
                .map_or(0, |c| c.registered);
            let plan = game
                .delegation
                .recruitment
                .replacement
                .as_ref()
                .map(|p| format!("{:?}:{}->{}", p.stage, p.outgoing_id, p.target_id))
                .unwrap_or_default();
            emit(vec![format!(
                "P28|qual|{}|xi={:.2}->{:.2}|best18={:.2}->{:.2}|registered={}|moved={}|plan={}",
                today(&game),
                last_quality.0,
                xi_now,
                last_quality.1,
                best18_now,
                registered,
                moved,
                plan
            )]);
        }
        last_quality = (xi_now, best18_now);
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

/// Says yes to every waiting proposal about a player: signing, borrowing, registering, giving up a
/// return place. Staff and training proposals are left alone.
fn approve_recruitment(game: &mut Game) {
    let waiting: Vec<String> = game
        .delegation
        .proposals
        .iter()
        .filter(|p| p.duty == domain::delegation::Duty::PlayerRecruitment)
        .map(|p| p.id.clone())
        .collect();
    for id in waiting {
        let _ = ofm_core::staff_system::delegation::resolve_proposal(game, &id, true);
    }
}

/// The week's funnel: what the recruitment screen would say, and what is waiting on the manager.
fn funnel_line(game: &Game, day: u32) -> String {
    let status = ofm_core::staff_system::delegation_status::recruitment_status(game);
    let mut waiting: BTreeMap<String, usize> = BTreeMap::new();
    for proposal in &game.delegation.proposals {
        *waiting
            .entry(format!("{:?}:{}", proposal.duty, proposal.title_key))
            .or_default() += 1;
    }
    format!(
        "P24|funnel|{}|day={day}|window={:?}|waiting={waiting:?}|status={}",
        today(game),
        game.season_context.transfer_window.status,
        serde_json::to_string(&status).unwrap_or_default(),
    )
}

fn load(saves_dir: &str, save_id: &str) -> Game {
    let mut saves = SaveManager::init(std::path::Path::new(saves_dir)).expect("the save folder");
    saves.load_game(save_id).expect("the save loads")
}

/// The same offers, from the same buyer, for each registered senior of the club in turn, answered
/// by an assistant under each selling stance. Only the selling duty is delegated, and every offer
/// is judged on its own copy of the same day, so nothing but the stance differs.
fn offers(club: &str, seed: u64, out: &str) {
    let path = world_path_from_env().expect("APFM_WORLD_JSON names the world file");
    let mut game = build_fm24_career(&path, club, seed).expect("the career starts");
    let options_run = RunOptions::seasons(1);
    let mut day = 0;
    while format!("{:?}", game.season_context.transfer_window.status) == "Closed" {
        day += 1;
        play_day(&mut game, options_run, 1, day, &mut Quiet).expect("the day");
    }
    let buyer = game
        .teams
        .iter()
        .filter(|t| t.id != club)
        .max_by_key(|t| t.transfer_budget.min(t.finance))
        .map(|t| t.id.clone())
        .expect("a buyer");
    // The buyer can always take the player: a free list, deep pockets. Only the seller's answer
    // is under test.
    for p in game
        .players
        .iter_mut()
        .filter(|p| p.team_id.as_deref() == Some(buyer.as_str()))
        .skip(18)
    {
        p.squad_role = SquadRole::Youth;
    }
    if let Some(team) = game.teams.iter_mut().find(|t| t.id == buyer) {
        team.finance = 10_000_000_000;
        team.transfer_budget = 10_000_000_000;
        team.wage_budget = 1_000_000_000;
    }
    let squad: Vec<(String, u64)> = seniors(&game, club)
        .iter()
        .filter(|p| p.active_loan.is_none())
        .map(|p| (p.id.clone(), p.market_value))
        .collect();
    std::fs::create_dir_all(out).expect("the output directory");
    let mut file =
        std::fs::File::create(format!("{out}/offers-{club}-s{seed}.log")).expect("the log file");
    for stance in ["flexible", "balanced", "firm", "veryFirm"] {
        for share in [85u64, 95, 105, 120, 140, 180] {
            let (mut sold, mut proceeds, mut waiting) = (0usize, 0u64, 0usize);
            let mut answers: BTreeMap<String, usize> = BTreeMap::new();
            for (player_id, value) in &squad {
                let mut copy = game.clone();
                copy.delegation.apply_mode(DelegationMode::Full);
                let mut state = serde_json::to_value(&copy.delegation).expect("serializes");
                state["negotiation"] = serde_json::json!({ "selling": stance });
                copy.delegation = serde_json::from_value(state).expect("deserializes");
                for duty in domain::delegation::Duty::ALL {
                    copy.delegation
                        .set(duty, duty == domain::delegation::Duty::Offers, false);
                }
                let fee = value * share / 100;
                let offer = serde_json::from_value(serde_json::json!({
                    "id": "p16", "from_team_id": buyer, "fee": fee, "wage_offered": 0,
                    "last_manager_fee": null, "negotiation_round": 1,
                    "suggested_counter_fee": null, "status": "Pending",
                    "date": today(&copy)
                }))
                .expect("an offer");
                if let Some(p) = copy.players.iter_mut().find(|p| &p.id == player_id) {
                    p.transfer_listed = false;
                    p.transfer_offers = vec![offer];
                }
                ofm_core::staff_system::delegation::run_after_day(&mut copy);
                for entry in &copy.delegation.log {
                    if entry.date == today(&game)
                        && entry.title_key.starts_with("delegation.log.offer")
                    {
                        *answers
                            .entry(entry.title_key.replace("delegation.log.", ""))
                            .or_default() += 1;
                    }
                }
                let Some(p) = copy.players.iter().find(|p| &p.id == player_id) else {
                    continue;
                };
                let agreed = p.transfer_offers.iter().find(|o| {
                    o.id == "p16"
                        && matches!(
                            o.status,
                            TransferOfferStatus::Accepted
                                | TransferOfferStatus::PendingRegistration
                        )
                });
                if let Some(o) = agreed {
                    sold += 1;
                    proceeds += o.fee * 100 / value.max(&1);
                } else if p
                    .transfer_offers
                    .iter()
                    .any(|o| o.id == "p16" && o.status == TransferOfferStatus::Pending)
                {
                    waiting += 1;
                }
            }
            writeln!(
                file,
                "P16|offers|{club}|stance={stance} share={share} players={} sold={sold} meanSharePaid={} stillOpen={waiting} answers={answers:?}",
                squad.len(),
                if sold == 0 { 0 } else { proceeds / sold as u64 },
            )
            .expect("the log is written");
            file.flush().expect("flushed");
        }
    }
}

fn inspect(saves_dir: &str, save_id: &str) {
    let game = load(saves_dir, save_id);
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
        Some("continue") if args.len() >= 5 => carry_on(
            &args[1],
            &args[2],
            args[3].parse().expect("a day count"),
            &args[4],
            &args[5..],
        ),
        Some("offers") if args.len() >= 4 => {
            offers(&args[1], args[2].parse().expect("a seed"), &args[3]);
        }
        Some("inspect") if args.len() >= 3 => inspect(&args[1], &args[2]),
        _ => eprintln!(
            "usage: delegated_club_squad_study run <club> <seed> <days> <out> [flags] | inspect <dir> <id>"
        ),
    }
}
