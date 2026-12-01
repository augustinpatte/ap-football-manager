//! DATA8 §A1/A3/A4: the opening registration of the FM24 world, measured by an independent oracle.
//!
//! Read-only, `#[ignore]`d, release mode. Builds the FM24 career in memory from the scratch JSON
//! named by `APFM_WORLD_JSON` (never `world.db`, never an installed career) and prints, per seed,
//! what every club of `game.teams` has committed to its senior list, by concept
//! (`season_harness::registration_oracle`), and who the players carrying a team id that is no club
//! of the world are.
//!
//! `APFM_WORLD_JSON=… APFM_SEEDS=1,2,3 cargo test --release -p season-harness --test
//! data8_opening_registration -- --ignored --nocapture`

use std::collections::{BTreeMap, HashSet};

use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::registration_oracle::{
    SENIOR_LIMIT, buckets, clubs_over_by_commitments, commitments_by_club, external_players,
};

const LENS: &str = "fm-c-501";

fn seeds() -> Vec<u64> {
    std::env::var("APFM_SEEDS")
        .unwrap_or_else(|_| "1".to_string())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect()
}

#[test]
#[ignore = "DATA8 measurement; needs APFM_WORLD_JSON"]
fn measure_the_opening_registration() {
    let Some(path) = world_path_from_env() else {
        eprintln!("SKIPPED: APFM_WORLD_JSON not set");
        return;
    };
    for seed in seeds() {
        let game = build_fm24_career(&path, LENS, seed).expect("career");
        let clubs: HashSet<String> = game.teams.iter().map(|t| t.id.clone()).collect();
        let held = commitments_by_club(&game.players, &clubs);
        println!(
            "OPENING seed {seed}: {} clubs, {} players",
            clubs.len(),
            game.players.len()
        );
        println!(
            "OPENING registered seniors per club: {:?}",
            buckets(held.values().map(|h| h.registered))
        );
        println!(
            "OPENING full commitments per club: {:?}",
            buckets(held.values().map(|h| h.full_registration_commitments()))
        );
        let over_reg = held
            .values()
            .filter(|h| h.is_over_by_registration())
            .count();
        let over_commit = held.values().filter(|h| h.is_over_by_commitments()).count();
        let capacity: usize = held.values().map(|h| h.recruitment_capacity()).sum();
        let with_capacity = held
            .values()
            .filter(|h| h.recruitment_capacity() > 0)
            .count();
        println!(
            "OPENING over {SENIOR_LIMIT} by registration {over_reg}; by commitments {over_commit}; clubs with recruitment capacity {with_capacity} (total places {capacity})"
        );
        println!(
            "OPENING totals: contracted {} registered {} academy {} unregistered {} loaned_in {} loaned_out_seniors {} loaned_out_others {} pending_purchases {} pending_loans {}",
            held.values().map(|h| h.contracted).sum::<usize>(),
            held.values().map(|h| h.registered).sum::<usize>(),
            held.values().map(|h| h.academy).sum::<usize>(),
            held.values().map(|h| h.unregistered).sum::<usize>(),
            held.values().map(|h| h.loaned_in).sum::<usize>(),
            held.values().map(|h| h.loaned_out_seniors).sum::<usize>(),
            held.values().map(|h| h.loaned_out_others).sum::<usize>(),
            held.values().map(|h| h.pending_purchases).sum::<usize>(),
            held.values().map(|h| h.pending_loans).sum::<usize>(),
        );
        // Clubs that cannot fit even with none of their own players: the loans alone.
        let fixed_over: Vec<_> = held
            .iter()
            .filter(|(_, h)| {
                h.loaned_in + h.loaned_out_seniors + h.pending_purchases + h.pending_loans
                    > SENIOR_LIMIT
            })
            .map(|(club, h)| (club.clone(), h.loaned_in, h.loaned_out_seniors))
            .collect();
        println!("OPENING clubs whose loans alone exceed the limit: {fixed_over:?}");
        let mut by_excess: BTreeMap<usize, usize> = BTreeMap::new();
        for (_, _, commit) in clubs_over_by_commitments(&held) {
            *by_excess.entry(commit - SENIOR_LIMIT).or_default() += 1;
        }
        println!("OPENING excess over the limit by commitments -> clubs: {by_excess:?}");
        // What the opening floor restoration did: a club left short of its floor signs or promotes.
        println!(
            "OPENING squad-floor top-ups on the opening day: {} (unfilled {}); examples {:?}",
            game.squad_floor_top_ups.len(),
            game.squad_floor_top_ups
                .iter()
                .filter(|t| !t.unfilled.is_empty())
                .count(),
            game.squad_floor_top_ups
                .iter()
                .take(5)
                .map(|t| (&t.team_id, &t.short))
                .collect::<Vec<_>>()
        );
        for top_up in &game.squad_floor_top_ups {
            println!(
                "OPENING top-up club {}: {:?} commitments {:?}",
                top_up.team_id,
                top_up.short,
                held.get(&top_up.team_id)
            );
        }
        // Nobody lost, invented, duplicated or moved: the career's players against the world file's.
        let source = ofm_core::generator::load_world_from_path(&path).expect("the world file");
        let key = |p: &domain::player::Player| {
            (
                p.team_id.clone(),
                p.wage(),
                p.contract_end().map(str::to_string),
                p.market_value,
                // Movements other than the opening contract the career writes for every contracted
                // player: a transfer, loan, reassignment or release invented by the opening is one.
                p.movement_history
                    .iter()
                    .filter(|entry| {
                        entry.kind != domain::player::PlayerMovementKind::InitialContract
                    })
                    .count(),
                p.active_loan
                    .as_ref()
                    .map(|l| (l.parent_team_id.clone(), l.loan_team_id.clone())),
            )
        };
        let in_file: std::collections::HashMap<&str, _> = source
            .players
            .iter()
            .map(|p| (p.id.as_str(), key(p)))
            .collect();
        let mut seen = HashSet::new();
        let duplicated = game
            .players
            .iter()
            .filter(|p| !seen.insert(p.id.as_str()))
            .count();
        let lost = in_file
            .keys()
            .filter(|id| !game.players.iter().any(|p| p.id == **id))
            .count();
        let added = game
            .players
            .iter()
            .filter(|p| !in_file.contains_key(p.id.as_str()))
            .count();
        let changed = game
            .players
            .iter()
            .filter(|p| {
                in_file
                    .get(p.id.as_str())
                    .is_some_and(|before| *before != key(p))
            })
            .count();
        println!(
            "INTEGRITY seed {seed}: players in the file {}, in the career {}; lost {lost}; added {added}; duplicated ids {duplicated}; whose club, wage, contract, value, movements or loan differs from the file {changed}",
            source.players.len(),
            game.players.len()
        );
        // Nobody of senior age was made an academy player: the academy holds the same adults as in
        // the world file (the importer lets a few through, and the opening registration adds none).
        let adults_in_the_academy = |players: &[domain::player::Player]| {
            let today = game.clock.current_date.date_naive();
            players
                .iter()
                .filter(|p| format!("{:?}", p.squad_role) == "Youth")
                .filter(|p| domain::age::age_on_or_unknown(today, &p.date_of_birth) > 21)
                .count()
        };
        println!(
            "ACADEMY seed {seed}: academy players older than 21 in the file {}, in the career {}",
            adults_in_the_academy(&source.players),
            adults_in_the_academy(&game.players)
        );
        let external = external_players(&game.players, &clubs);
        println!("EXTERNAL seed {seed}: {external:?}");
    }
}
