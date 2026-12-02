//! Draw-level stress tests: the recovery of a field the plain search cannot draw, measured over
//! many generated fields instead of one recorded one. A whole season is not needed to know whether
//! a field draws, so none is played here.

use super::*;
use rand::{Rng, RngExt, SeedableRng};
use std::time::Instant;

const CL_2026_27: [usize; 16] = [5, 5, 4, 4, 3, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1];

/// Clubs ranked by `strength(association) + noise`, so a strong association's clubs cluster in the
/// upper pots the way a real coefficient order clusters them. `noise` 0 is a fully clustered
/// ranking (every association contiguous), a large `noise` an independent one.
fn clustered_field(sizes: &[usize], noise: f64, seed: u64) -> Field {
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    let mut scored: Vec<(f64, usize)> = Vec::new();
    for (association, size) in sizes.iter().enumerate() {
        let strength = (sizes.len() - association) as f64 * 3.0;
        for _ in 0..*size {
            scored.push((strength + rng.random_range(-noise..=noise), association));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let seeding: Vec<String> = (0..scored.len()).map(|i| format!("club-{i:02}")).collect();
    let associations = seeding
        .iter()
        .zip(&scored)
        .map(|(club, (_, association))| (club.clone(), format!("assoc-{association}")))
        .collect();
    Field {
        seeding,
        associations,
        coefficients: BTreeMap::new(),
        salt: seed,
    }
}

/// A random split of 36 clubs into associations, none above `largest`.
fn random_sizes(seed: u64, largest: usize) -> Vec<usize> {
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed ^ 0x5eed);
    let mut sizes: Vec<usize> = Vec::new();
    let mut left = 36;
    while left > 0 {
        let size = rng.random_range(1..=largest.min(left));
        sizes.push(size);
        left -= size;
    }
    sizes.sort_by(|a, b| b.cmp(a));
    sizes
}

fn champions_league_rules() -> domain::league_phase::LeaguePhaseRules {
    let mut rules = profiles::champions_league_2026();
    rules.max_clubs_per_association = 0;
    rules
}

/// What the edition builder does with `field`: the pot relaxation, then the draw with its
/// recovery. Returns the pots it drew from, the graph and the trades it recorded.
fn attempt(
    field: &Field,
    attempt: u32,
) -> Result<
    (
        Vec<Vec<String>>,
        draw::LeagueGraph,
        Vec<domain::league_phase::PotAdjustment>,
    ),
    draw::DrawError,
> {
    let rules = champions_league_rules();
    let (mut seeding, mut adjustments) = pots::relax(&field.seeding, &field.associations, &rules);
    draw_relieving_crowded_pots(
        &mut seeding,
        &mut adjustments,
        field,
        &rules,
        ("stress", attempt),
    )
    .map(|(pots, graph)| (pots, graph, adjustments))
}

/// Everything a recovered draw must still satisfy, derived from the rules and not from the code
/// that made it: independent verification, every qualified club kept exactly once, and only
/// recorded trades between neighbouring pots separating the pots from the ranking.
fn assert_sound(
    field: &Field,
    drawn: &(
        Vec<Vec<String>>,
        draw::LeagueGraph,
        Vec<domain::league_phase::PotAdjustment>,
    ),
    label: &str,
) {
    let (drawn_pots, graph, trades) = drawn;
    let rules = champions_league_rules();
    let input = draw::DrawInput {
        pots: drawn_pots,
        associations: &field.associations,
        rules: &rules,
        seed: field.salt,
        tag: "stress",
        attempt: 0,
    };
    // `verify` re-reads the rules, not the search: no same-association pair, at most two opponents
    // from one association, two per pot, eight in all.
    assert_eq!(draw::verify(graph, &input), Ok(()), "{label}");
    let mut kept: Vec<&String> = drawn_pots.iter().flatten().collect();
    kept.sort();
    let mut qualified: Vec<&String> = field.seeding.iter().collect();
    qualified.sort();
    assert_eq!(
        kept, qualified,
        "{label}: a qualified club was dropped or added"
    );
    for trade in trades {
        assert_eq!(
            trade.from_pot.abs_diff(trade.to_pot),
            1,
            "{label}: a trade must cross exactly one pot boundary"
        );
    }
    assert!(
        trades.len() <= pots::MAX_TRADES_IN_TOTAL,
        "{label}: {} trades",
        trades.len()
    );
}

/// Given realistic qualification fields (no association has more than five clubs, as in every
///       edition UEFA has staged) ranked from fully independent to fully clustered by association
/// When each is built
/// Then every one is drawn, soundly, within a second, with its trades recorded and bounded.
#[test]
fn every_realistic_field_is_drawn_whatever_the_ranking() {
    let mut tradeful = 0;
    for noise in [0.5f64, 2.5, 6.0, 100.0] {
        for seed in 0..60u64 {
            let sizes = if seed % 3 == 0 {
                CL_2026_27.to_vec()
            } else {
                random_sizes(seed, 5)
            };
            let field = clustered_field(&sizes, noise, seed);
            let label = format!("noise {noise} seed {seed} sizes {sizes:?}");
            let started = Instant::now();
            let drawn = attempt(&field, 0).unwrap_or_else(|error| panic!("{label}: {error:?}"));
            assert!(started.elapsed().as_secs() < 1, "{label}: too slow");
            tradeful += usize::from(!drawn.2.is_empty());
            assert_sound(&field, &drawn, &label);
        }
    }
    assert!(
        tradeful > 0,
        "the clustered rankings must have exercised the trades"
    );
}

/// Given the real 2026/27 Champions League composition ranked by a coefficient order that clusters
///       clubs of one association (the strongest associations hold the strongest clubs)
/// When it is built under 100 rankings
/// Then every ranking draws soundly: the competition is never lost to its own seeding.
#[test]
fn the_real_champions_league_composition_draws_under_clustered_rankings() {
    for seed in 0..100u64 {
        let noise = [0.5, 1.5, 3.0, 5.0][(seed % 4) as usize];
        let field = clustered_field(&CL_2026_27, noise, seed);
        let drawn = attempt(&field, 0).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
        assert_sound(&field, &drawn, &format!("CL seed {seed}"));
    }
}

/// Given a field no rule-abiding draw can satisfy (one association holding thirteen of the
///       thirty-six clubs: its clubs cannot meet each other and the cap leaves too few opponents)
/// When it is built
/// Then it is refused with a typed, recoverable error in well under a second, nothing is fabricated
///      and no club is traded away to make it easier.
#[test]
fn a_truly_infeasible_field_is_refused_quickly_with_a_typed_error() {
    let mut sizes = vec![13usize];
    sizes.extend(std::iter::repeat_n(1, 23));
    let field = clustered_field(&sizes, 100.0, 7);
    let started = Instant::now();
    let refused = attempt(&field, 0).expect_err("an impossible field must not be drawn");
    assert!(started.elapsed().as_millis() < 1000);
    assert!(
        matches!(refused, draw::DrawError::Infeasible { .. }),
        "{refused:?}"
    );
}

/// Given adversarial fields (an association of six to eight clubs), some of which no draw can satisfy
/// When each is built
/// Then it either draws soundly or is refused with a typed error, and the whole run is bounded:
///      the search never runs away, however crowded the pots.
#[test]
fn adversarial_fields_are_drawn_or_refused_within_a_bound() {
    let started = Instant::now();
    let mut drawn = 0;
    for largest in [6usize, 7] {
        for seed in 0..6u64 {
            let sizes = random_sizes(seed, largest);
            let field = clustered_field(&sizes, 2.5, seed);
            match attempt(&field, 0) {
                Ok(done) => {
                    assert_sound(&field, &done, &format!("{sizes:?} seed {seed}"));
                    drawn += 1;
                }
                Err(error) => assert!(
                    matches!(
                        error,
                        draw::DrawError::Infeasible { .. }
                            | draw::DrawError::SearchExhausted { .. }
                    ),
                    "{error:?}"
                ),
            }
        }
    }
    assert!(drawn > 0, "some adversarial fields are drawable");
    assert!(started.elapsed().as_secs() < 90, "{:?}", started.elapsed());
}
