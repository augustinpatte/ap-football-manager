//! The smallest change to the ranked pots that the association rules can be drawn from.
//!
//! The pots are the ranking, nine strongest clubs to a pot. The draw then forbids a club meeting
//! its own association and caps how many clubs of one other association it may meet. Those two
//! rules put a hard limit on how many clubs of one association a pot can hold, and a ranking that
//! exceeds it has no draw however long it is searched.
//!
//! **The limit.** Take an association `A` with `n` clubs, and a pot `q` that holds `a` of them. Each
//! of `A`'s clubs meets `opponents_per_pot` clubs of pot `q`, none of them from `A`, so `n x
//! opponents_per_pot` matches land on the `pot_size - a` clubs of `q` outside `A`. Each of those
//! may meet at most `cap` clubs of `A` in all. So `n x opponents_per_pot <= cap x (pot_size - a)`.
//! The same-pot case adds `2a <= pot_size` (a club of `A` in `q` needs its own opponents from the
//! non-`A` clubs of `q`, which the other clubs of `A` in `q` need too).
//!
//! **The layout.** Choosing which clubs move so every association is within its limit in every pot,
//! with the least total departure from the ranking, is a min-cost flow: a club goes to one pot, an
//! association's clubs share a capacity in each pot, a pot holds `pot_size` clubs, and a club's cost
//! in a pot is how many rank places it sits from that pot's ranks. The optimum is exact and
//! deterministic, and it depends on ranks and associations only: no club is favoured by name.

use std::collections::BTreeMap;

/// A flow edge; the graph is small (clubs, association-pots, pots), so plain vectors do.
struct Edge {
    to: usize,
    capacity: i32,
    cost: i64,
}

struct Network {
    edges: Vec<Edge>,
    from: Vec<Vec<usize>>,
}

impl Network {
    fn new(nodes: usize) -> Self {
        Self {
            edges: Vec::new(),
            from: vec![Vec::new(); nodes],
        }
    }

    /// Adds the edge and its zero-capacity reverse, kept at the next index so `edge ^ 1` is it.
    fn add(&mut self, a: usize, b: usize, capacity: i32, cost: i64) -> usize {
        let index = self.edges.len();
        self.edges.push(Edge {
            to: b,
            capacity,
            cost,
        });
        self.edges.push(Edge {
            to: a,
            capacity: 0,
            cost: -cost,
        });
        self.from[a].push(index);
        self.from[b].push(index + 1);
        index
    }

    /// Pushes `amount` units from `source` to `sink` along cheapest paths (Bellman-Ford: costs are
    /// small integers and the graph has a few hundred edges). Returns the units and their cost.
    fn min_cost_flow(&mut self, source: usize, sink: usize, amount: i32) -> (i32, i64) {
        let (mut pushed, mut total) = (0, 0);
        while pushed < amount {
            let mut distance = vec![i64::MAX; self.from.len()];
            let mut via = vec![usize::MAX; self.from.len()];
            distance[source] = 0;
            let mut changed = true;
            while changed {
                changed = false;
                for node in 0..self.from.len() {
                    if distance[node] == i64::MAX {
                        continue;
                    }
                    for &edge in &self.from[node] {
                        let e = &self.edges[edge];
                        if e.capacity > 0 && distance[node] + e.cost < distance[e.to] {
                            distance[e.to] = distance[node] + e.cost;
                            via[e.to] = edge;
                            changed = true;
                        }
                    }
                }
            }
            if distance[sink] == i64::MAX {
                break;
            }
            let mut node = sink;
            while node != source {
                let edge = via[node];
                self.edges[edge].capacity -= 1;
                self.edges[edge ^ 1].capacity += 1;
                node = self.edges[edge ^ 1].to;
            }
            pushed += 1;
            total += distance[sink];
        }
        (pushed, total)
    }
}

/// Rank places a club at `rank` sits from the ranks of `pot` (zero inside it).
pub(super) fn rank_distance(rank: usize, pot: usize, pot_size: usize) -> usize {
    let (low, high) = (pot * pot_size, (pot + 1) * pot_size - 1);
    low.saturating_sub(rank).max(rank.saturating_sub(high))
}

/// The most clubs of an association of `size` clubs a pot may hold, or `None` when no pot can hold
/// it at all (the association is too large for the field under these rules).
pub(super) fn pot_limit(
    size: usize,
    pot_size: usize,
    opponents_per_pot: usize,
    cap: usize,
) -> Option<usize> {
    // ceil(size x opponents / cap): the non-association clubs a pot must keep free.
    let need_outside = (size * opponents_per_pot).div_ceil(cap.max(1));
    let by_load = pot_size.checked_sub(need_outside)?;
    Some(by_load.min(pot_size / 2))
}

/// How a layout stands against the limits: the clubs above the limit, summed over associations
/// and pots. Zero means every pot is within the limit for every association.
pub(super) fn excess(
    pot_of: &[usize],
    association_of: &[usize],
    limits: &BTreeMap<usize, usize>,
    pot_count: usize,
) -> usize {
    let mut held: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (club, pot) in pot_of.iter().enumerate() {
        *held.entry((association_of[club], *pot)).or_default() += 1;
    }
    held.iter()
        .map(|(&(association, pot), &count)| {
            debug_assert!(pot < pot_count);
            count.saturating_sub(limits.get(&association).copied().unwrap_or(usize::MAX))
        })
        .sum()
}

/// Where each club should sit: the pot of every club (by its position in the ranking) that keeps
/// every association within `limit_of`, moving the fewest rank places in all. `None` when no
/// layout satisfies the limits.
pub(super) fn cheapest_layout(
    association_of: &[usize],
    limit_of: &BTreeMap<usize, usize>,
    pot_size: usize,
    pot_count: usize,
) -> Option<(Vec<usize>, i64)> {
    let clubs = association_of.len();
    let associations: Vec<usize> = limit_of.keys().copied().collect();
    let group = |association: usize, pot: usize| {
        let index = associations
            .iter()
            .position(|a| *a == association)
            .unwrap_or(0);
        1 + clubs + index * pot_count + pot
    };
    let pot_node = |pot: usize| 1 + clubs + associations.len() * pot_count + pot;
    let sink = pot_node(pot_count);
    let mut network = Network::new(sink + 1);
    let mut club_edges: Vec<Vec<usize>> = vec![Vec::new(); clubs];
    for club in 0..clubs {
        network.add(0, 1 + club, 1, 0);
        for pot in 0..pot_count {
            let distance = rank_distance(club, pot, pot_size);
            // Rank places moved, with a tiny rise per club so equal moves resolve the same way on
            // every machine without naming a club.
            let cost = distance as i64 * 1_000 + (club % 7) as i64;
            club_edges[club].push(network.add(
                1 + club,
                group(association_of[club], pot),
                1,
                if distance == 0 { 0 } else { cost },
            ));
        }
    }
    for &association in &associations {
        for pot in 0..pot_count {
            let limit = limit_of[&association];
            network.add(group(association, pot), pot_node(pot), limit as i32, 0);
        }
    }
    for pot in 0..pot_count {
        network.add(pot_node(pot), sink, pot_size as i32, 0);
    }
    let (pushed, cost) = network.min_cost_flow(0, sink, clubs as i32);
    if pushed < clubs as i32 {
        return None;
    }
    let layout = (0..clubs)
        .map(|club| {
            club_edges[club]
                .iter()
                .position(|edge| network.edges[*edge].capacity == 0)
                .unwrap_or(0)
        })
        .collect();
    Some((layout, cost))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every assignment of `clubs` clubs to `pots` pots of `pot_size`, by plain enumeration: the
    /// least total rank distance among those that keep each association within its limit, or `None`.
    fn cheapest_by_enumeration(
        association_of: &[usize],
        limit_of: &BTreeMap<usize, usize>,
        pot_size: usize,
        pots: usize,
    ) -> Option<i64> {
        fn go(
            club: usize,
            pot_of: &mut Vec<usize>,
            fill: &mut [usize],
            (association_of, limit_of): (&[usize], &BTreeMap<usize, usize>),
            (pot_size, pots): (usize, usize),
        ) -> Option<i64> {
            if club == association_of.len() {
                let mut held: BTreeMap<(usize, usize), usize> = BTreeMap::new();
                for (c, p) in pot_of.iter().enumerate() {
                    *held.entry((association_of[c], *p)).or_default() += 1;
                }
                let ok = held.iter().all(|((a, _), n)| *n <= limit_of[a]);
                return ok.then(|| {
                    pot_of
                        .iter()
                        .enumerate()
                        .map(|(c, p)| rank_distance(c, *p, pot_size) as i64)
                        .sum()
                });
            }
            let mut best: Option<i64> = None;
            for pot in 0..pots {
                if fill[pot] == pot_size {
                    continue;
                }
                fill[pot] += 1;
                pot_of.push(pot);
                let found = go(
                    club + 1,
                    pot_of,
                    fill,
                    (association_of, limit_of),
                    (pot_size, pots),
                );
                best = match (best, found) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                pot_of.pop();
                fill[pot] -= 1;
            }
            best
        }
        go(
            0,
            &mut Vec::new(),
            &mut vec![0; pots],
            (association_of, limit_of),
            (pot_size, pots),
        )
    }

    /// Given 200 small fields (three pots of three clubs) with random association labellings and
    ///       random per-association limits
    /// When the flow's cheapest layout is compared with a plain enumeration of every assignment
    /// Then it finds a layout exactly when one exists, the layout respects every limit and fills
    ///      every pot, and its total movement in rank equals the enumerated minimum.
    #[test]
    fn the_cheapest_layout_equals_plain_enumeration_on_small_fields() {
        use rand::{RngExt, SeedableRng};
        let mut rng = rand::rngs::StdRng::seed_from_u64(31);
        let (mut solved, mut none) = (0, 0);
        for case in 0..200 {
            let association_of: Vec<usize> = (0..9)
                .map(|_| rng.random_range(0..[2, 3, 5][case % 3]))
                .collect();
            let limit_of: BTreeMap<usize, usize> = association_of
                .iter()
                .map(|a| (*a, rng.random_range(1..=3)))
                .collect();
            let flow = cheapest_layout(&association_of, &limit_of, 3, 3);
            let truth = cheapest_by_enumeration(&association_of, &limit_of, 3, 3);
            match (flow, truth) {
                (Some((layout, cost)), Some(least)) => {
                    let moved: i64 = layout
                        .iter()
                        .enumerate()
                        .map(|(c, p)| rank_distance(c, *p, 3) as i64)
                        .sum();
                    // The flow adds a tiny per-club rise to its costs; the rank movement is the part
                    // the claim is about.
                    assert_eq!(moved, least, "case {case} {association_of:?} {limit_of:?}");
                    assert!(cost >= 0);
                    assert!((0..3).all(|p| layout.iter().filter(|x| **x == p).count() == 3));
                    assert_eq!(excess(&layout, &association_of, &limit_of, 3), 0);
                    solved += 1;
                }
                (None, None) => none += 1,
                (flow, truth) => panic!("case {case}: flow {flow:?} but enumeration {truth:?}"),
            }
        }
        assert!(
            solved > 40 && none > 10,
            "{solved} laid out, {none} impossible"
        );
    }
}
