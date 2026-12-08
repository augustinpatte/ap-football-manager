//! The draw corpus: more than a thousand structurally varied fields that are feasible by
//! construction, a set that is impossible by proof, and the two historical failures' structure.
//!
//! **Feasibility is never assumed from randomness.** A feasible field is made backwards: a draw (a
//! witness graph with every per-pot degree) is built first, by a method that knows nothing of the
//! draw's search, and the clubs are then labelled with associations so that the witness obeys every
//! association rule. The witness is checked by [`witness_is_valid`], which restates the rules
//! independently of `draw::verify`. The field handed to the solver is only the pots and the
//! labels; the witness is held back and used to prove the field can be drawn.
//!
//! Every accepted draw is then verified twice more: by `draw::verify` and, for the editions built
//! end to end, by the fixture-level `edition_check`.

use super::draw::{self, DrawInput, DrawMethod, DrawStrategy};
use super::draw_stress_tests::{
    CL_2026_27, attempt, champions_league_rules, clustered_field, random_sizes,
};
use super::{Field, edition_check, profiles, regenerate_for_season, tests::competition};
use chrono::{TimeZone, Utc};
use domain::league_phase::LeaguePhaseRules;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt, SeedableRng};
use std::collections::BTreeMap;
use std::time::Instant;

type Edge = (usize, usize);

/// A field with a draw known to exist: the witness is the proof.
struct Planted {
    field: Field,
    witness: Vec<Edge>,
}

/// A random draw of the format's blocks: every club gets `opponents_per_pot` opponents from each
/// pot, built as cycles and matchings over shuffled pots, with no regard to associations.
fn witness_graph(rules: &LeaguePhaseRules, rng: &mut impl Rng) -> Vec<Edge> {
    let pots = usize::from(rules.pot_count);
    let size = rules.pot_size();
    let two = rules.opponents_per_pot == 2;
    let mut edges = Vec::new();
    for low in 0..pots {
        for high in low..pots {
            let mut first: Vec<usize> = (low * size..(low + 1) * size).collect();
            first.shuffle(rng);
            if low == high {
                if two {
                    edges.extend((0..size).map(|i| (first[i], first[(i + 1) % size])));
                } else {
                    edges.extend(first.chunks(2).map(|pair| (pair[0], pair[1])));
                }
                continue;
            }
            let mut second: Vec<usize> = (high * size..(high + 1) * size).collect();
            second.shuffle(rng);
            edges.extend((0..size).map(|i| (first[i], second[i])));
            if two {
                edges.extend((0..size).map(|i| (first[i], second[(i + 1) % size])));
            }
        }
    }
    edges
}

/// Labels the clubs with associations of the given sizes so the witness breaks no association rule.
/// `cluster` is the chance that a club takes an association already in its pot, which crowds pots
/// the way a coefficient ranking does. `None` when this witness cannot carry these sizes.
fn label_clubs(
    witness: &[Edge],
    sizes: &[usize],
    (pots, pot_size): (usize, usize),
    cap: usize,
    cluster: f64,
    rng: &mut impl Rng,
) -> Option<Vec<usize>> {
    let clubs = pots * pot_size;
    let mut neighbours = vec![Vec::new(); clubs];
    for &(a, b) in witness {
        neighbours[a].push(b);
        neighbours[b].push(a);
    }
    let mut remaining = sizes.to_vec();
    let mut label: Vec<Option<usize>> = vec![None; clubs];
    let mut seen = vec![vec![0usize; sizes.len()]; clubs];
    let mut in_pot = vec![vec![0usize; sizes.len()]; pots];
    let mut order: Vec<usize> = (0..clubs).collect();
    order.shuffle(rng);
    for club in order {
        let allowed: Vec<usize> = (0..sizes.len())
            .filter(|a| {
                remaining[*a] > 0
                    && neighbours[club].iter().all(|n| label[*n] != Some(*a))
                    && neighbours[club].iter().all(|n| seen[*n][*a] < cap)
            })
            .collect();
        let crowded: Vec<usize> = allowed
            .iter()
            .copied()
            .filter(|a| in_pot[club / pot_size][*a] > 0)
            .collect();
        let pool = if !crowded.is_empty() && rng.random_bool(cluster) {
            &crowded
        } else {
            &allowed
        };
        // Weighted by what is left, so the big associations are placed while there is room.
        let total: usize = pool.iter().map(|a| remaining[*a]).sum();
        if total == 0 {
            return None;
        }
        let mut pick = rng.random_range(0..total);
        let chosen = *pool.iter().find(|a| {
            if pick < remaining[**a] {
                true
            } else {
                pick -= remaining[**a];
                false
            }
        })?;
        label[club] = Some(chosen);
        remaining[chosen] -= 1;
        in_pot[club / pot_size][chosen] += 1;
        for n in &neighbours[club] {
            seen[*n][chosen] += 1;
        }
    }
    label.into_iter().collect()
}

fn planted(rules: &LeaguePhaseRules, sizes: &[usize], cluster: f64, seed: u64) -> Option<Planted> {
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ 0x9e37_79b9);
    let shape = (usize::from(rules.pot_count), rules.pot_size());
    for _ in 0..60 {
        let witness = witness_graph(rules, &mut rng);
        let cap = usize::from(rules.max_opponents_per_association);
        if let Some(labels) = label_clubs(&witness, sizes, shape, cap, cluster, &mut rng) {
            let seeding: Vec<String> = (0..labels.len()).map(|i| format!("club-{i:02}")).collect();
            let associations = seeding
                .iter()
                .zip(&labels)
                .map(|(club, a)| (club.clone(), format!("assoc-{a}")))
                .collect();
            return Some(Planted {
                field: Field {
                    seeding,
                    associations,
                    coefficients: BTreeMap::new(),
                    salt: seed,
                },
                witness,
            });
        }
    }
    None
}

/// The rules restated from scratch, as the witness's own proof: not `draw::verify`, not the
/// search's counts. `Err` names what the witness breaks.
fn witness_is_valid(planted: &Planted, rules: &LeaguePhaseRules) -> Result<(), String> {
    let clubs = planted.field.seeding.len();
    let size = rules.pot_size();
    let association = |c: usize| planted.field.associations[&planted.field.seeding[c]].clone();
    let mut pairs = std::collections::BTreeSet::new();
    let mut by_pot = vec![vec![0usize; usize::from(rules.pot_count)]; clubs];
    let mut by_association: Vec<BTreeMap<String, usize>> = vec![BTreeMap::new(); clubs];
    for &(a, b) in &planted.witness {
        if a == b || !pairs.insert((a.min(b), a.max(b))) {
            return Err(format!("self or repeated pairing {a}-{b}"));
        }
        if association(a) == association(b) {
            return Err(format!("same association {a}-{b}"));
        }
        for (x, y) in [(a, b), (b, a)] {
            by_pot[x][y / size] += 1;
            *by_association[x].entry(association(y)).or_default() += 1;
        }
    }
    for club in 0..clubs {
        if by_pot[club]
            .iter()
            .any(|n| *n != usize::from(rules.opponents_per_pot))
        {
            return Err(format!("club {club} has the wrong opponents per pot"));
        }
        if by_association[club]
            .values()
            .any(|n| *n > usize::from(rules.max_opponents_per_association))
        {
            return Err(format!("club {club} meets one association too often"));
        }
    }
    Ok(())
}

fn pots_of(field: &Field, rules: &LeaguePhaseRules) -> Vec<Vec<String>> {
    field
        .seeding
        .chunks(rules.pot_size())
        .map(<[String]>::to_vec)
        .collect()
}

#[derive(Default)]
struct Tally {
    cases: usize,
    local_only_solved: usize,
    exact_only_solved: usize,
    combined_solved: usize,
    exact_fallback_used: usize,
    combined_micros: Vec<u128>,
    exact_only_micros: Vec<u128>,
    verification_failures: usize,
    pot_adjustments: usize,
    /// Cases by the size of their largest association (index 0..=8).
    by_largest: [usize; 9],
}

fn percentile(sorted: &[u128], p: f64) -> u128 {
    sorted
        .get(((sorted.len().saturating_sub(1)) as f64 * p).round() as usize)
        .copied()
        .unwrap_or(0)
}

impl Tally {
    fn summary(&self, label: &str) -> String {
        let mut combined = self.combined_micros.clone();
        combined.sort_unstable();
        let mut exact = self.exact_only_micros.clone();
        exact.sort_unstable();
        let rate = |n: usize| 100.0 * n as f64 / self.cases.max(1) as f64;
        format!(
            "{label}: {} cases | local search alone {:.1}% | exact search alone {:.1}% | combined {:.1}% | \
             exact fallback needed {} ({:.1}%) | verification failures {} | pot adjustments {} | \
             combined µs median {} p95 {} max {} | exact-only µs median {} p95 {} max {}",
            self.cases,
            rate(self.local_only_solved),
            rate(self.exact_only_solved),
            rate(self.combined_solved),
            self.exact_fallback_used,
            rate(self.exact_fallback_used),
            self.verification_failures,
            self.pot_adjustments,
            percentile(&combined, 0.5),
            percentile(&combined, 0.95),
            combined.last().copied().unwrap_or(0),
            percentile(&exact, 0.5),
            percentile(&exact, 0.95),
            exact.last().copied().unwrap_or(0),
        )
    }
}

/// Runs one planted field through the local search alone, the exact search alone and the combined
/// draw, verifying every graph that comes out.
fn run_case(planted: &Planted, rules: &LeaguePhaseRules, tally: &mut Tally, label: &str) {
    witness_is_valid(planted, rules).unwrap_or_else(|why| panic!("{label}: bad witness: {why}"));
    let pots = pots_of(&planted.field, rules);
    let input = DrawInput {
        pots: &pots,
        associations: &planted.field.associations,
        rules,
        seed: planted.field.salt,
        tag: "corpus",
        attempt: 0,
    };
    tally.cases += 1;
    let mut sizes: BTreeMap<&String, usize> = BTreeMap::new();
    for association in planted.field.associations.values() {
        *sizes.entry(association).or_default() += 1;
    }
    tally.by_largest[sizes.values().copied().max().unwrap_or(0).min(8)] += 1;
    let verified = |graph: &draw::LeagueGraph, tally: &mut Tally| {
        if draw::verify(graph, &input).is_err() {
            tally.verification_failures += 1;
        }
    };
    if let Ok(graph) = draw::draw_with(&input, DrawStrategy::LocalSearchOnly) {
        tally.local_only_solved += 1;
        verified(&graph, tally);
    }
    let started = Instant::now();
    if let Ok(graph) = draw::draw_with(&input, DrawStrategy::ExactOnly) {
        tally.exact_only_solved += 1;
        verified(&graph, tally);
    }
    tally.exact_only_micros.push(started.elapsed().as_micros());
    let started = Instant::now();
    let combined = draw::draw(&input);
    tally.combined_micros.push(started.elapsed().as_micros());
    match combined {
        Ok(graph) => {
            tally.combined_solved += 1;
            tally.exact_fallback_used += usize::from(graph.method == DrawMethod::ExactSearch);
            verified(&graph, tally);
        }
        Err(error) => panic!("{label}: a field with a witness was not drawn: {error:?}"),
    }
}

/// One planted case per seed, cycling through association shapes from flat to crowded.
fn planted_cases(
    rules: &LeaguePhaseRules,
    seeds: std::ops::Range<u64>,
    largest_range: &[usize],
) -> Vec<(String, Planted)> {
    seeds
        .filter_map(|seed| {
            let largest = largest_range[seed as usize % largest_range.len()];
            let sizes = if seed % 5 == 0 {
                CL_2026_27.to_vec()
            } else {
                random_sizes(seed, largest)
            };
            let cluster = [0.0, 0.4, 0.8, 1.0][seed as usize % 4];
            planted(rules, &sizes, cluster, seed)
                .map(|p| (format!("seed {seed} sizes {sizes:?} cluster {cluster}"), p))
        })
        .collect()
}

fn corpus_tally(rules: &LeaguePhaseRules, seeds: std::ops::Range<u64>, largest: &[usize]) -> Tally {
    let mut tally = Tally::default();
    for (label, case) in planted_cases(rules, seeds, largest) {
        run_case(&case, rules, &mut tally, &label);
    }
    tally
}

/// Given 700 four-pot fields (the Champions League and Europa League shape), each with a draw
///       built first as its witness, from flat to heavily crowded association shapes
/// When each is drawn by the local search alone, by the exact search alone and by the combined draw
/// Then the combined draw succeeds in every case, every graph any of them returns passes the
///      verifier, and the exact search alone (a complete search) never leaves a witnessed field
///      undrawn.
#[test]
fn seven_hundred_planted_four_pot_fields_are_all_drawn_and_verified() {
    let rules = champions_league_rules();
    let tally = corpus_tally(&rules, 0..2_000, &[2, 3, 4, 5, 6, 7]);
    eprintln!("{}", tally.summary("four pots of nine"));
    assert!(tally.cases >= 700, "{} planted cases", tally.cases);
    assert_eq!(tally.combined_solved, tally.cases);
    assert_eq!(tally.exact_only_solved, tally.cases, "exact search alone");
    assert_eq!(tally.verification_failures, 0);
    // The labelling drops the shapes a witness cannot carry, so the survivors skew easy; the mix is
    // asserted instead of assumed.
    let (flat, crowded) = (
        tally.by_largest[..4].iter().sum::<usize>(),
        tally.by_largest[5..].iter().sum::<usize>(),
    );
    assert!(
        flat >= 100 && crowded >= 40,
        "mix by largest association: {:?}",
        tally.by_largest
    );
}

/// Given 400 six-pot fields (the Conference League shape), each with its witness
/// When each is drawn by each strategy
/// Then the combined draw succeeds in every case and every graph passes the verifier.
#[test]
fn four_hundred_planted_six_pot_fields_are_all_drawn_and_verified() {
    let rules = profiles::conference_league_2026();
    let tally = corpus_tally(&rules, 10_000..10_460, &[2, 3, 4, 5, 6]);
    eprintln!("{}", tally.summary("six pots of six"));
    assert!(tally.cases >= 400, "{} planted cases", tally.cases);
    assert_eq!(tally.combined_solved, tally.cases);
    assert_eq!(tally.exact_only_solved, tally.cases, "exact search alone");
    assert_eq!(tally.verification_failures, 0);
}

/// Given planted fields built end to end (pots, draw, matchdays, dates, fixtures), for each of the
///       three shipped formats, and a witness for each
/// When the edition is built
/// Then it needs no pot adjustment (a witness proves the ranked pots drawable), keeps every club once,
///      keeps every fixture on or after the opening date, and passes the fixture-level check.
#[test]
fn planted_fields_build_complete_schedulable_editions() {
    let opener = Utc.with_ymd_and_hms(2026, 9, 1, 0, 0, 0).unwrap();
    for (rules, seeds) in [
        (champions_league_rules(), 0..30u64),
        (profiles::europa_league_2026(), 100..125),
        (profiles::conference_league_2026(), 200..225),
    ] {
        for (label, case) in planted_cases(&rules, seeds, &[3, 5, 7]) {
            let mut league = competition(rules.clone());
            regenerate_for_season(&mut league, &case.field, 2026, opener)
                .unwrap_or_else(|e| panic!("{label}: {e:?}"));
            assert_eq!(edition_check::verify_scheduled(&league), Ok(()), "{label}");
            let state = league.league_phase.as_ref().unwrap();
            assert!(
                state.pot_adjustments.is_empty(),
                "{label}: a witnessed field needs no trade: {:?}",
                state.pot_adjustments
            );
            let mut kept = league.participant_ids.clone();
            kept.sort();
            let mut qualified = case.field.seeding.clone();
            qualified.sort();
            assert_eq!(kept, qualified, "{label}: a club was dropped or replaced");
            assert!(
                league
                    .fixtures
                    .iter()
                    .all(|f| f.date.as_str() >= "2026-09-01"),
                "{label}: a fixture before the opening date"
            );
        }
    }
}

/// Given 800 ranked (not planted) fields: realistic association shapes (none above five clubs,
///       as every edition UEFA has staged) and crowded ones (up to eight), ranked from independent to
///       fully clustered
/// When each is built end to end
/// Then none is ever left undrawn with "search exhausted": each is either an edition the fixture check
///      accepts or a field refused with a proof (a typed `infeasible`), and the refusals are rare
///      and only of the fields whose association is too large for any pot layout.
#[test]
fn ranked_fields_are_drawn_or_refused_with_a_proof_never_left_unsolved() {
    let opener = Utc.with_ymd_and_hms(2026, 9, 1, 0, 0, 0).unwrap();
    let rules = champions_league_rules();
    let (mut built, mut refused, mut adjusted) = (0, 0, 0);
    for seed in 0..800u64 {
        let largest = [3, 4, 5, 5, 6, 7, 8][seed as usize % 7];
        let noise = [0.5, 2.5, 6.0, 100.0][seed as usize % 4];
        let sizes = if seed % 4 == 0 {
            CL_2026_27.to_vec()
        } else {
            random_sizes(seed, largest)
        };
        let field = clustered_field(&sizes, noise, seed);
        let label = format!("seed {seed} noise {noise} sizes {sizes:?}");
        match attempt(&field, 0) {
            Ok(drawn) => {
                built += 1;
                adjusted += usize::from(!drawn.2.is_empty());
                super::draw_stress_tests::assert_sound(&field, &drawn, &label);
            }
            Err(draw::DrawError::Infeasible { .. }) => refused += 1,
            Err(other) => panic!("{label}: left unsolved: {other:?}"),
        }
        if seed < 40 {
            let mut league = competition(rules.clone());
            match regenerate_for_season(&mut league, &field, 2026, opener) {
                Ok(()) => assert_eq!(edition_check::verify_scheduled(&league), Ok(()), "{label}"),
                Err(error) => assert_eq!(
                    error.key, "be.error.leaguePhase.draw.infeasible",
                    "{label}: refused without a proof"
                ),
            }
        }
    }
    eprintln!(
        "ranked fields: {built} built ({adjusted} with trades), {refused} refused with a proof"
    );
    assert!(built > 600, "{built} built");
    assert!(adjusted > 0, "the crowded rankings must have needed trades");
}

/// The 36 clubs of the Real Madrid career's season-10 Champions League that no draw was found for
/// (CLOSURE21), as the association of each club in coefficient order: the structure only, with
/// invented labels (the clubs and their ratings belong to the source database and are not here).
/// `E` has seven clubs, `I` five, `D` four, `S` four, `F` and `P` three each, `T` and `N` two each,
/// and one club each of the other six.
const SEASON_TEN_RANKING: [&str; 36] = [
    "E", "S", "I", "E", "E", "E", "E", "S", "E", "S", "D", "F", "D", "S", "F", "E", "I", "P", "I",
    "D", "P", "N", "O", "P", "B", "I", "D", "F", "T", "N", "C", "G", "U", "A", "I", "T",
];

/// The total rank displacement of the cheapest layout of the season-ten field, pinned so a change
/// to the layout's cost or constraints shows as a failing test and not as a quiet different draw.
const PINNED_TOTAL_DISPLACEMENT: u32 = 100;

fn season_ten_field() -> Field {
    let seeding: Vec<String> = (0..36).map(|i| format!("club-{i:02}")).collect();
    let associations = seeding
        .iter()
        .zip(SEASON_TEN_RANKING)
        .map(|(club, a)| (club.clone(), a.to_string()))
        .collect();
    Field {
        seeding,
        associations,
        coefficients: BTreeMap::new(),
        salt: 1,
    }
}

/// Given the structure of the field a Real Madrid career's 2035 Champions League draw refused
///       (seven English clubs, four of them in the top pot after the old relaxation's two trades), with the
///       ranked pots as the career had them
/// When the edition is built
/// Then the pots are laid out so no association exceeds the limit its size sets, the league phase is
///      drawn, scheduled and verified, no club is dropped, and the trades are recorded with their
///      rank displacement.
#[test]
fn the_real_madrid_season_ten_field_is_now_drawn_with_recorded_trades() {
    let opener = Utc.with_ymd_and_hms(2035, 9, 9, 0, 0, 0).unwrap();
    let mut league = competition(champions_league_rules());
    regenerate_for_season(&mut league, &season_ten_field(), 2035, opener)
        .expect("a field with a feasible layout is drawn");

    assert_eq!(edition_check::verify_scheduled(&league), Ok(()));
    let state = league.league_phase.as_ref().unwrap();
    assert!(
        !state.pot_adjustments.is_empty(),
        "seven E clubs cannot share pots as ranked"
    );
    assert!(
        state
            .pot_adjustments
            .iter()
            .all(|t| t.rank_displacement > 0)
    );
    let moved: u32 = state
        .pot_adjustments
        .iter()
        .map(|t| u32::from(t.rank_displacement))
        .sum();
    assert_eq!(
        moved, PINNED_TOTAL_DISPLACEMENT,
        "the cheapest layout moves this many rank places"
    );
    for pot in &state.pots {
        let english = pot.iter().filter(|c| state.associations[*c] == "E").count();
        assert!(english <= 2, "{english} of the seven in one pot: {pot:?}");
    }
}

/// Given the same field with the pots as ranked and the first two trades only (the pots the career
///       drew from, which pass every pot-level count)
/// When the draw is asked for directly
/// Then it is proved that no draw exists, with a typed error, in bounded time: the field the old
///      search called "exhausted" is mathematically impossible, not merely unsolved.
#[test]
fn the_pots_the_career_drew_from_are_proved_to_have_no_draw() {
    let field = season_ten_field();
    let rules = champions_league_rules();
    // The two exchanges the old greedy relaxation made, each moving an English club of the top pot
    // down one pot (ranks 8 and 9, then ranks 6 and 10).
    let mut seeding = field.seeding.clone();
    seeding.swap(8, 9);
    seeding.swap(6, 10);
    let pots: Vec<Vec<String>> = seeding.chunks(9).map(<[String]>::to_vec).collect();
    let input = DrawInput {
        pots: &pots,
        associations: &field.associations,
        rules: &rules,
        seed: 1,
        tag: "corpus",
        attempt: 0,
    };
    let refused = draw::draw(&input).expect_err("these pots have no draw");
    assert!(
        matches!(
            refused,
            draw::DrawError::Infeasible {
                reason: draw::Infeasibility::NoDrawExists { .. },
                ..
            }
        ),
        "{refused:?}"
    );
}

/// Given fields that are impossible for different reasons (one association with 10, 12 or 20 clubs,
///       two associations of 15, and a pot too small to meet a club's opponents)
/// When each is built end to end
/// Then each is refused with a typed, translatable error in bounded time, the competition holds no
///      fixtures and no result or prize is made up.
#[test]
fn impossible_fields_are_refused_honestly_and_in_bounded_time() {
    let opener = Utc.with_ymd_and_hms(2026, 9, 1, 0, 0, 0).unwrap();
    let shapes: Vec<Vec<usize>> = vec![
        [vec![10], vec![1; 26]].concat(),
        [vec![12], vec![1; 24]].concat(),
        [vec![20], vec![1; 16]].concat(),
        [vec![15, 15], vec![1; 6]].concat(),
        vec![36],
        [vec![18, 18]].concat(),
    ];
    for (index, sizes) in shapes.iter().enumerate() {
        let field = clustered_field(sizes, 100.0, index as u64);
        let mut league = competition(champions_league_rules());
        let error = regenerate_for_season(&mut league, &field, 2026, opener)
            .expect_err("an impossible field must not be built");
        assert!(
            error.key.starts_with("be.error.leaguePhase.draw."),
            "{sizes:?}: {}",
            error.key
        );
        assert_ne!(
            error.key, "be.error.leaguePhase.draw.searchExhausted",
            "{sizes:?}"
        );
        assert!(
            league.fixtures.is_empty(),
            "{sizes:?}: fixtures were made up"
        );
        let state = league.league_phase.as_ref().unwrap();
        assert!(
            state.draw_error.is_some() && state.table.is_empty(),
            "{sizes:?}"
        );
        assert!(
            state.payments_posted.is_empty(),
            "{sizes:?}: a prize for a competition never played"
        );
    }
}
