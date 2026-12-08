//! The exact fallback of the league-phase draw: a complete constraint search.
//!
//! The fast path in the parent module repairs a starting graph by local search. It is cheap and it
//! usually works, but a local search can sit in a minimum its swaps cannot leave, and then it
//! reports only that it ran out of budget. That is not a statement about the field: a draw may
//! well exist. This module answers the question the local search cannot, by searching the space
//! of pairings systematically instead of repairing one.
//!
//! The model is the draw's own: every club needs `opponents_per_pot` opponents from every pot, no
//! two clubs meet twice, none meets a club of its own association, and none meets more than
//! `max_opponents_per_association` clubs of one other association. The search takes the club-and-pot
//! pairing with the fewest ways left to be satisfied (most-constrained first), and either includes
//! one candidate opponent or bans the pairing. That include/ban branching visits every draw exactly
//! once, so a search that closes without a draw is a proof that none exists, and a search that
//! runs out of its node budget is only an unsolved field, never a verdict.
//!
//! Forward checking prunes a branch as soon as any club-and-pot has fewer candidates left than
//! opponents still owed, or a club's per-association limits can no longer carry what it still owes.
//! A pairing with exactly as many candidates as it owes is forced and taken without branching.
//!
//! Everything is deterministic for a seed: the budget counts search nodes, not time, and the only
//! randomness is the seeded order in which equal candidates are tried.

use super::{DrawnEdge, Field};
use domain::league_phase::LeaguePhaseRules;
use rand::Rng;
use rand::seq::SliceRandom;

/// Search nodes of the first restart; each later restart doubles it. A restart that closes its tree
/// within its budget has proved the field undrawable, so the budget is a limit on effort only.
const FIRST_RESTART_NODES: u64 = 5_000;
/// Restarts, with budgets doubling from [`FIRST_RESTART_NODES`] (5k to 160k, 315k nodes in all).
const RESTARTS: u32 = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Exact {
    /// A draw satisfying every rule, as undirected pairings by club index.
    Drawn { edges: Vec<DrawnEdge>, nodes: u64 },
    /// The whole search space was searched and holds no draw: a proof, not a timeout.
    Impossible { nodes: u64 },
    /// The node budget ran out first. The field may or may not be drawable.
    Unsolved { nodes: u64 },
}

/// How one search ended, inside a restart.
enum Flow {
    Solved,
    /// Every branch below this node failed.
    Closed,
    BudgetSpent,
}

/// What the most constrained club-and-pot asks the search to do next.
enum Next {
    Done,
    DeadEnd,
    /// The club owes as many opponents as it has candidates: all are forced.
    Forced(usize, Vec<usize>),
    /// Include or ban `opponent` for `club`.
    Branch(usize, usize),
}

struct Search<'a, R: Rng> {
    field: &'a Field,
    pots: usize,
    cap: u8,
    same_ok: bool,
    /// Opponents each club still needs from each pot.
    owed: Vec<Vec<u8>>,
    adjacent: Vec<Vec<bool>>,
    banned: Vec<Vec<bool>>,
    /// Opponents each club already has from each other association.
    from_association: Vec<Vec<u8>>,
    edges: Vec<DrawnEdge>,
    nodes: u64,
    budget: u64,
    rng: &'a mut R,
}

impl<R: Rng> Search<'_, R> {
    fn can_pair(&self, club: usize, other: usize) -> bool {
        if club == other
            || self.adjacent[club][other]
            || self.banned[club][other]
            || self.owed[club][self.field.pot_of[other]] == 0
            || self.owed[other][self.field.pot_of[club]] == 0
        {
            return false;
        }
        if self.field.assoc_of[club] == self.field.assoc_of[other] {
            return self.same_ok;
        }
        self.from_association[club][self.field.assoc_of[other]] < self.cap
            && self.from_association[other][self.field.assoc_of[club]] < self.cap
    }

    fn candidates(&self, club: usize, pot: usize) -> Vec<usize> {
        self.field.members[pot]
            .iter()
            .copied()
            .filter(|other| self.can_pair(club, *other))
            .collect()
    }

    fn add(&mut self, club: usize, other: usize) {
        self.adjacent[club][other] = true;
        self.adjacent[other][club] = true;
        self.owed[club][self.field.pot_of[other]] -= 1;
        self.owed[other][self.field.pot_of[club]] -= 1;
        if self.field.assoc_of[club] != self.field.assoc_of[other] {
            self.from_association[club][self.field.assoc_of[other]] += 1;
            self.from_association[other][self.field.assoc_of[club]] += 1;
        }
        self.edges.push((club, other));
    }

    fn remove_last(&mut self) {
        let Some((club, other)) = self.edges.pop() else {
            return;
        };
        self.adjacent[club][other] = false;
        self.adjacent[other][club] = false;
        self.owed[club][self.field.pot_of[other]] += 1;
        self.owed[other][self.field.pot_of[club]] += 1;
        if self.field.assoc_of[club] != self.field.assoc_of[other] {
            self.from_association[club][self.field.assoc_of[other]] -= 1;
            self.from_association[other][self.field.assoc_of[club]] -= 1;
        }
    }

    /// Whether `club`'s per-association limits can still carry every opponent it owes: the clubs it
    /// can still meet, counted at most `cap` per association, must reach the total owed.
    fn association_limits_carry(&self, club: usize) -> bool {
        let owed: usize = self.owed[club].iter().map(|n| usize::from(*n)).sum();
        if owed == 0 {
            return true;
        }
        let mut reachable_by_association: std::collections::BTreeMap<usize, usize> =
            std::collections::BTreeMap::new();
        for pot in 0..self.pots {
            if self.owed[club][pot] == 0 {
                continue;
            }
            for other in self.candidates(club, pot) {
                *reachable_by_association
                    .entry(self.field.assoc_of[other])
                    .or_default() += 1;
            }
        }
        let own = self.field.assoc_of[club];
        let reachable: usize = reachable_by_association
            .iter()
            .map(|(association, count)| {
                if *association == own {
                    *count
                } else {
                    let room = usize::from(self.cap - self.from_association[club][*association]);
                    (*count).min(room)
                }
            })
            .sum();
        reachable >= owed
    }

    fn next(&mut self) -> Next {
        // (slack, candidates, club, pot): the smallest slack is the most constrained.
        let mut tightest: Option<(usize, usize, usize, usize)> = None;
        for club in 0..self.field.pot_of.len() {
            if !self.association_limits_carry(club) {
                return Next::DeadEnd;
            }
            for pot in 0..self.pots {
                let owed = usize::from(self.owed[club][pot]);
                if owed == 0 {
                    continue;
                }
                let available = self.candidates(club, pot).len();
                if available < owed {
                    return Next::DeadEnd;
                }
                let key = (available - owed, available, club, pot);
                if tightest.is_none_or(|held| key < held) {
                    tightest = Some(key);
                }
            }
        }
        let Some((slack, _, club, pot)) = tightest else {
            return Next::Done;
        };
        let mut options = self.candidates(club, pot);
        if slack == 0 {
            return Next::Forced(club, options);
        }
        // The partner that is itself the most constrained goes first: it is the one that would
        // run out of ways to be satisfied, so deciding it early fails early.
        options.shuffle(self.rng);
        options.sort_by_key(|other| {
            let theirs = self.candidates(*other, self.field.pot_of[club]).len();
            theirs.saturating_sub(usize::from(self.owed[*other][self.field.pot_of[club]]))
        });
        Next::Branch(club, options[0])
    }

    fn dfs(&mut self) -> Flow {
        self.nodes += 1;
        if self.nodes > self.budget {
            return Flow::BudgetSpent;
        }
        match self.next() {
            Next::Done => Flow::Solved,
            Next::DeadEnd => Flow::Closed,
            Next::Forced(club, options) => {
                let wanted = options.len();
                let mut taken = 0;
                for other in options {
                    // An earlier forced pairing may have used up what this one needed.
                    if !self.can_pair(club, other) {
                        break;
                    }
                    self.add(club, other);
                    taken += 1;
                }
                // A forced set that cannot be taken whole is a dead end, not a partial move.
                let flow = if taken == wanted {
                    self.dfs()
                } else {
                    Flow::Closed
                };
                if !matches!(flow, Flow::Solved) {
                    for _ in 0..taken {
                        self.remove_last();
                    }
                }
                flow
            }
            Next::Branch(club, other) => {
                self.add(club, other);
                let flow = self.dfs();
                if !matches!(flow, Flow::Closed) {
                    return flow;
                }
                self.remove_last();
                self.banned[club][other] = true;
                self.banned[other][club] = true;
                let flow = self.dfs();
                self.banned[club][other] = false;
                self.banned[other][club] = false;
                flow
            }
        }
    }
}

/// Searches for a draw of `field` under `rules`. `stream` names the seeded order candidates are
/// tried in, so a retry of the same field can try another.
pub(super) fn solve(
    field: &Field,
    rules: &LeaguePhaseRules,
    seed: u64,
    tag: &str,
    stream: &str,
) -> Exact {
    let count = field.pot_of.len();
    let pots = usize::from(rules.pot_count);
    let mut total = 0;
    for restart in 0..RESTARTS {
        let mut rng = crate::seed::rng_for_seed(seed, tag, &format!("exact/{stream}/{restart}"));
        let mut search = Search {
            field,
            pots,
            cap: rules.max_opponents_per_association,
            same_ok: rules.allow_same_association,
            owed: vec![vec![rules.opponents_per_pot; pots]; count],
            adjacent: vec![vec![false; count]; count],
            banned: vec![vec![false; count]; count],
            from_association: vec![vec![0; count]; count],
            edges: Vec::new(),
            nodes: 0,
            budget: FIRST_RESTART_NODES << restart,
            rng: &mut rng,
        };
        let flow = search.dfs();
        total += search.nodes.min(search.budget);
        match flow {
            Flow::Solved => {
                return Exact::Drawn {
                    edges: search.edges,
                    nodes: total,
                };
            }
            Flow::Closed => return Exact::Impossible { nodes: total },
            Flow::BudgetSpent => {}
        }
    }
    Exact::Unsolved { nodes: total }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::league_phase::draw::{DrawInput, DrawMethod, field_of, finish, verify};
    use rand::RngExt;
    use std::collections::BTreeMap;

    /// Pots of nine clubs whose associations are given club by club, strongest first.
    fn pots_of(layout: &[usize]) -> (Vec<Vec<String>>, BTreeMap<String, String>) {
        assert_eq!(layout.len(), 36);
        let clubs: Vec<String> = (0..36).map(|i| format!("club-{i:02}")).collect();
        let associations = clubs
            .iter()
            .zip(layout)
            .map(|(club, association)| (club.clone(), format!("assoc-{association}")))
            .collect();
        (
            clubs.chunks(9).map(<[String]>::to_vec).collect(),
            associations,
        )
    }

    fn exact_draw(layout: &[usize], seed: u64) -> (Exact, Option<Result<(), String>>) {
        let rules = LeaguePhaseRules::four_pots_of_nine();
        let (pots, associations) = pots_of(layout);
        let input = DrawInput {
            pots: &pots,
            associations: &associations,
            rules: &rules,
            seed,
            tag: "exact-test",
            attempt: 0,
        };
        let field = field_of(&input).expect("a well-formed field");
        let outcome = solve(&field, &rules, seed, "exact-test", "0");
        let verdict = match &outcome {
            Exact::Drawn { edges, nodes } => {
                let graph = finish(
                    edges.clone(),
                    &field,
                    &input,
                    (0, *nodes),
                    DrawMethod::ExactSearch,
                )
                .expect("an exact draw is a verified draw");
                Some(verify(&graph, &input))
            }
            Exact::Impossible { .. } | Exact::Unsolved { .. } => None,
        };
        (outcome, verdict)
    }

    /// Given a field with a realistic mix of associations spread across the pots
    /// When the exact search alone draws it
    /// Then it returns a graph the independent verifier accepts.
    #[test]
    fn the_exact_search_alone_draws_a_realistic_field() {
        let layout: Vec<usize> = (0..36).map(|i| i % 14).collect();

        let (outcome, verdict) = exact_draw(&layout, 7);

        assert!(matches!(outcome, Exact::Drawn { .. }), "{outcome:?}");
        assert_eq!(verdict, Some(Ok(())));
    }

    /// Given the same field and seed
    /// When the exact search runs twice
    /// Then it returns the identical draw.
    #[test]
    fn the_exact_search_is_deterministic_for_a_seed() {
        let layout: Vec<usize> = (0..36).map(|i| i % 14).collect();

        assert_eq!(exact_draw(&layout, 11).0, exact_draw(&layout, 11).0);
    }

    /// Given an association of 30 clubs, far more than the other six clubs can supply opponents for
    ///       under the cap
    /// When the exact search runs on it
    /// Then it proves that no draw exists instead of reporting a timeout.
    #[test]
    fn a_field_with_no_draw_is_proved_impossible_not_timed_out() {
        let mut layout: Vec<usize> = vec![0; 30];
        layout.extend(1..=6);

        let (outcome, _) = exact_draw(&layout, 3);

        assert!(matches!(outcome, Exact::Impossible { .. }), "{outcome:?}");
    }

    /// Every way to give each of 8 clubs (two pots of four) one opponent from each pot, as lists of
    /// pairs, by plain enumeration with only the per-pot degree as pruning: no association logic,
    /// nothing shared with the search under test.
    fn some_valid_graph_exists(assoc_of: &[usize], cap: u8, same_ok: bool, opp: u8) -> bool {
        let pairs: Vec<(usize, usize)> = (0..8)
            .flat_map(|a| (a + 1..8).map(move |b| (a, b)))
            .collect();
        fn go(
            pairs: &[(usize, usize)],
            index: usize,
            degree: &mut [[u8; 2]; 8],
            chosen: &mut Vec<(usize, usize)>,
            assoc_of: &[usize],
            (cap, same_ok, opp): (u8, bool, u8),
        ) -> bool {
            if index == pairs.len() {
                if degree.iter().any(|d| *d != [opp, opp]) {
                    return false;
                }
                let mut seen = [[0u8; 8]; 8];
                for &(a, b) in chosen.iter() {
                    if assoc_of[a] == assoc_of[b] {
                        if !same_ok {
                            return false;
                        }
                        continue;
                    }
                    seen[a][assoc_of[b]] += 1;
                    seen[b][assoc_of[a]] += 1;
                }
                return seen.iter().flatten().all(|n| *n <= cap);
            }
            let (a, b) = pairs[index];
            let (pot_a, pot_b) = (a / 4, b / 4);
            if degree[a][pot_b] < opp && degree[b][pot_a] < opp {
                degree[a][pot_b] += 1;
                degree[b][pot_a] += 1;
                chosen.push((a, b));
                if go(
                    pairs,
                    index + 1,
                    degree,
                    chosen,
                    assoc_of,
                    (cap, same_ok, opp),
                ) {
                    return true;
                }
                chosen.pop();
                degree[a][pot_b] -= 1;
                degree[b][pot_a] -= 1;
            }
            go(
                pairs,
                index + 1,
                degree,
                chosen,
                assoc_of,
                (cap, same_ok, opp),
            )
        }
        go(
            &pairs,
            0,
            &mut [[0; 2]; 8],
            &mut Vec::new(),
            assoc_of,
            (cap, same_ok, opp),
        )
    }

    /// Runs the exact search and the plain enumeration on `cases` small fields (two pots of four
    /// clubs, `opponents` per pot, association labellings from all-different to heavily shared,
    /// caps of one and two) and asserts they agree on every one.
    fn assert_agrees_with_enumeration(opponents: u8, cases: usize, seed: u64) {
        let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(seed);
        let (mut drawable, mut impossible) = (0, 0);
        for case in 0..cases {
            let associations = [2usize, 3, 4, 8][case % 4];
            let cap = [1u8, 2][(case / 4) % 2];
            let assoc_of: Vec<usize> = (0..8).map(|_| rng.random_range(0..associations)).collect();
            let field = Field {
                pot_of: (0..8).map(|c| c / 4).collect(),
                assoc_of: assoc_of.clone(),
                members: vec![(0..4).collect(), (4..8).collect()],
            };
            let rules = LeaguePhaseRules {
                pot_count: 2,
                opponents_per_pot: opponents,
                max_opponents_per_association: cap,
                ..LeaguePhaseRules::four_pots_of_nine()
            };
            let outcome = solve(&field, &rules, case as u64, "oracle", "0");
            let exists = some_valid_graph_exists(&assoc_of, cap, false, opponents);
            match outcome {
                Exact::Drawn { .. } => {
                    assert!(
                        exists,
                        "case {case} {assoc_of:?} cap {cap}: drew a field with no draw"
                    );
                    drawable += 1;
                }
                Exact::Impossible { .. } => {
                    assert!(
                        !exists,
                        "case {case} {assoc_of:?} cap {cap}: refused a drawable field"
                    );
                    impossible += 1;
                }
                Exact::Unsolved { .. } => {
                    panic!("case {case}: a field this small is always decided")
                }
            }
        }
        assert!(
            drawable > 10 && impossible > 10,
            "{drawable} drawable, {impossible} impossible"
        );
    }

    /// Given 300 small fields with one opponent per pot (the Conference League shape)
    /// When the exact search and a plain enumeration of every degree-correct pairing (no association
    ///      logic, nothing shared with the search) are asked the same question
    /// Then they agree every time: it draws exactly the fields that have a draw and proves impossible
    ///      exactly those that have none, and is never merely "unsolved". This is what lets an
    ///      `Impossible` verdict be trusted.
    #[test]
    fn the_exact_search_agrees_with_plain_enumeration_with_one_opponent_per_pot() {
        assert_agrees_with_enumeration(1, 300, 99);
    }

    /// Given 200 small fields with two opponents per pot (the Champions League and Europa League
    ///       shape, where the search's pruning and forced pairings matter most)
    /// When the exact search and the plain enumeration are asked the same question
    /// Then they agree every time.
    #[test]
    fn the_exact_search_agrees_with_plain_enumeration_with_two_opponents_per_pot() {
        assert_agrees_with_enumeration(2, 200, 7);
    }
}
