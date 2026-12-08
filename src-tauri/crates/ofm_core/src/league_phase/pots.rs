//! The one relaxation the draw allows itself: moving clubs across pot boundaries.
//!
//! UEFA ranks the pots by club coefficient and then forbids two clubs of one association from
//! meeting. The two collide when the ranking puts too many clubs of one association into one pot:
//! the association's clubs would need more opponents from the pot's other clubs than the
//! per-association limit lets those clubs meet, so no draw exists however long it is searched (see
//! [`layout`] for the exact limit). Regulation 16.03 lets UEFA adapt the draw conditions for such a
//! case; this module is the game's smallest version of that.
//!
//! The pots are left exactly as ranked whenever no association exceeds its limit. Only when one
//! does, the layout that respects every limit with the least total movement in rank is taken (a
//! min-cost flow, so it is the true minimum, not a greedy one), and every club that moved is
//! returned as a recorded exchange. No pairing restriction is ever relaxed, no club is added or
//! dropped, and no club is favoured: only ranks and associations decide. A field no layout can
//! satisfy is left to the draw to refuse with a proof.

mod layout;

use layout::rank_distance;

use domain::league_phase::{LeaguePhaseRules, PotAdjustment, PotAdjustmentReason};
use std::collections::BTreeMap;

/// Where each club of the ranking is, as pot and association indices.
struct Layout {
    association_of: Vec<usize>,
    pot_of: Vec<usize>,
    limits: BTreeMap<usize, usize>,
}

/// Reads the ranking as indices and the limit each association's size puts on a pot. `None` when
/// some association is too large for any pot to hold even one of its clubs.
fn layout_of(
    seeding: &[String],
    associations: &BTreeMap<String, String>,
    rules: &LeaguePhaseRules,
) -> Option<Layout> {
    let pot_size = rules.pot_size();
    let mut ids: BTreeMap<&str, usize> = BTreeMap::new();
    let mut association_of = Vec::with_capacity(seeding.len());
    for club in seeding {
        let name = associations.get(club).map_or("", String::as_str);
        let next = ids.len();
        association_of.push(*ids.entry(name).or_insert(next));
    }
    let mut sizes: BTreeMap<usize, usize> = BTreeMap::new();
    for association in &association_of {
        *sizes.entry(*association).or_default() += 1;
    }
    let mut limits = BTreeMap::new();
    for (association, size) in sizes {
        limits.insert(
            association,
            layout::pot_limit(
                size,
                pot_size,
                usize::from(rules.opponents_per_pot),
                usize::from(rules.max_opponents_per_association),
            )?,
        );
    }
    let pot_of = (0..seeding.len()).map(|rank| rank / pot_size).collect();
    Some(Layout {
        association_of,
        pot_of,
        limits,
    })
}

/// The seeding and the trades that make its pots drawable, or the seeding untouched with no
/// trades when it already is or when no layout can be.
///
/// Pots as ranked are kept whenever no association exceeds the limit its size puts on a pot (see
/// [`layout`]). Otherwise the layout that removes every excess with the least total movement in
/// rank is taken, and the moves are returned as exchanges of two clubs between two pots, in order,
/// so each can be recorded and shown. Within a pot the clubs keep their ranking order.
pub fn relax(
    seeding: &[String],
    associations: &BTreeMap<String, String>,
    rules: &LeaguePhaseRules,
) -> (Vec<String>, Vec<PotAdjustment>) {
    if rules.allow_same_association || seeding.len() != rules.field_size() {
        return (seeding.to_vec(), Vec::new());
    }
    let pot_size = rules.pot_size();
    let pot_count = usize::from(rules.pot_count);
    let Some(ranked) = layout_of(seeding, associations, rules) else {
        return (seeding.to_vec(), Vec::new());
    };
    if layout::excess(
        &ranked.pot_of,
        &ranked.association_of,
        &ranked.limits,
        pot_count,
    ) == 0
    {
        return (seeding.to_vec(), Vec::new());
    }
    let Some((target, _)) =
        layout::cheapest_layout(&ranked.association_of, &ranked.limits, pot_size, pot_count)
    else {
        return (seeding.to_vec(), Vec::new());
    };
    apply_layout(
        seeding,
        &ranked.pot_of,
        &target,
        pot_size,
        PotAdjustmentReason::AssociationLoad,
    )
}

/// The seeding after every club moves from its pot in `from` to its pot in `to`, and the moves as
/// exchanges between two pots, in an order that replays to `to`.
fn apply_layout(
    seeding: &[String],
    from: &[usize],
    to: &[usize],
    pot_size: usize,
    reason: PotAdjustmentReason,
) -> (Vec<String>, Vec<PotAdjustment>) {
    let pot_count = to.iter().max().map_or(0, |last| last + 1);
    let mut pots: Vec<Vec<usize>> = vec![Vec::new(); pot_count];
    for (rank, pot) in to.iter().enumerate() {
        pots[*pot].push(rank);
    }
    let arranged = pots
        .iter()
        .flatten()
        .map(|rank| seeding[*rank].clone())
        .collect();
    // Moves by (from, to), nearest the destination first, so exchanges pair the clubs that
    // travel least.
    let mut pending: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (rank, (a, b)) in from.iter().zip(to).enumerate() {
        if a != b {
            pending.entry((*a, *b)).or_default().push(rank);
        }
    }
    for (&(_, destination), ranks) in &mut pending {
        ranks.sort_by_key(|rank| (rank_distance(*rank, destination, pot_size), *rank));
    }
    let mut adjustments = Vec::new();
    while let Some((a, b, moved)) = pending
        .iter()
        .find(|(_, ranks)| !ranks.is_empty())
        .map(|(&(a, b), ranks)| (a, b, ranks[0]))
    {
        // Prefer the club travelling the other way; failing that, any club leaving `b`, which then
        // waits at `a` for its own turn (a longer cycle of pots resolves one exchange at a time).
        let partner_key = if pending.get(&(b, a)).is_some_and(|r| !r.is_empty()) {
            Some((b, a))
        } else {
            pending
                .iter()
                .find(|((leaving, _), r)| *leaving == b && !r.is_empty())
                .map(|(key, _)| *key)
        };
        // Pots are all the same size and the layout fills each exactly, so every club leaving `a`
        // for `b` is matched by one leaving `b` (directly or through a third pot).
        let Some(key) = partner_key else {
            debug_assert!(false, "a balanced layout always has a partner");
            break;
        };
        let exchanged = pending.get_mut(&key).map_or(moved, |r| r.remove(0));
        if let Some(list) = pending.get_mut(&(a, b)) {
            list.remove(0);
        }
        adjustments.push(PotAdjustment {
            moved_club_id: seeding[moved].clone(),
            exchanged_club_id: seeding[exchanged].clone(),
            from_pot: a as u8,
            to_pot: b as u8,
            rank_displacement: (rank_distance(moved, b, pot_size)
                + rank_distance(exchanged, a, pot_size)) as u16,
            reason,
        });
        // A club that went somewhere other than its own destination still has a way to go.
        if key.1 != a {
            pending.entry((a, key.1)).or_default().push(exchanged);
        }
    }
    (arranged, adjustments)
}

/// Every exchange one edition's pots may carry in all. An exchange moves two clubs, so no layout of
/// the field needs more than half its clubs exchanged.
#[cfg(test)]
pub(super) const MAX_TRADES_IN_TOTAL: usize = 18;

#[cfg(test)]
mod tests {
    use super::*;

    fn field(layout: &[&str]) -> (Vec<String>, BTreeMap<String, String>) {
        let clubs: Vec<String> = (0..layout.len()).map(|i| format!("c{i:02}")).collect();
        let associations = clubs
            .iter()
            .zip(layout)
            .map(|(club, association)| (club.clone(), (*association).to_string()))
            .collect();
        (clubs, associations)
    }

    fn four_pots() -> LeaguePhaseRules {
        LeaguePhaseRules::four_pots_of_nine()
    }

    /// 36 slots: `crowded` clubs of association "E" in the first pot, the rest all different.
    fn crowded_first_pot(crowded: usize) -> Vec<String> {
        let mut layout: Vec<String> = (0..36).map(|i| format!("u{i}")).collect();
        for slot in layout.iter_mut().take(crowded) {
            *slot = "E".to_string();
        }
        layout
    }

    /// Given pots in which five clubs of one association share the top pot
    /// When the pots are relaxed
    /// Then exactly one club moves to the next pot, in exchange for the nearest-ranked other
    ///      association's club, and no pot holds more than four of them.
    #[test]
    fn five_of_one_association_in_a_pot_costs_one_trade() {
        let layout = crowded_first_pot(5);
        let refs: Vec<&str> = layout.iter().map(String::as_str).collect();
        let (seeding, associations) = field(&refs);

        let (relaxed, trades) = relax(&seeding, &associations, &four_pots());

        assert_eq!(trades.len(), 1, "{trades:?}");
        // The lowest-ranked English club (index 4) trades with the highest-ranked of pot two.
        assert_eq!(trades[0].moved_club_id, "c04");
        assert_eq!(trades[0].exchanged_club_id, "c09");
        assert_eq!((trades[0].from_pot, trades[0].to_pot), (0, 1));
        assert_eq!(trades[0].reason, PotAdjustmentReason::AssociationLoad);
        // c04 sits 5 ranks from pot two's first place, c09 one rank from pot one's last.
        assert_eq!(trades[0].rank_displacement, 6);
        assert!(relaxed[..9].contains(&"c09".to_string()));
        assert!(relaxed[9..18].contains(&"c04".to_string()));
        for pot in relaxed.chunks(9) {
            let held = pot.iter().filter(|c| associations[*c] == "E").count();
            assert!(held <= 4);
        }
    }

    /// Given an association of seven clubs, which nine-club pots can hold only two each (its clubs
    ///       need fourteen opponents from the pot's others, two of its clubs at most per club)
    ///       ranked so that four of them share the top pot
    /// When the pots are relaxed
    /// Then no pot holds more than two of them, every club of the field is still in exactly one pot,
    ///      and replaying the recorded exchanges in order from the ranking gives the same pots.
    #[test]
    fn a_large_association_is_spread_to_the_limit_its_size_sets_and_the_trades_replay() {
        let mut layout: Vec<String> = (0..36).map(|i| format!("u{i}")).collect();
        for slot in [0, 1, 2, 3, 10, 11, 12] {
            layout[slot] = "E".to_string();
        }
        let refs: Vec<&str> = layout.iter().map(String::as_str).collect();
        let (seeding, associations) = field(&refs);

        let (relaxed, trades) = relax(&seeding, &associations, &four_pots());

        for pot in relaxed.chunks(9) {
            let held = pot.iter().filter(|c| associations[*c] == "E").count();
            assert!(held <= 2, "{pot:?}");
        }
        let mut sorted = relaxed.clone();
        sorted.sort();
        let mut original = seeding.clone();
        original.sort();
        assert_eq!(sorted, original, "no club dropped or added");
        // Replay: each exchange swaps the two clubs' places in the running order.
        let mut replay = seeding.clone();
        for trade in &trades {
            let moved = replay
                .iter()
                .position(|c| *c == trade.moved_club_id)
                .unwrap();
            let exchanged = replay
                .iter()
                .position(|c| *c == trade.exchanged_club_id)
                .unwrap();
            assert_eq!(moved / 9, usize::from(trade.from_pot), "{trade:?}");
            assert_eq!(exchanged / 9, usize::from(trade.to_pot), "{trade:?}");
            replay.swap(moved, exchanged);
        }
        let as_pots = |order: &[String]| -> Vec<std::collections::BTreeSet<String>> {
            order
                .chunks(9)
                .map(|p| p.iter().cloned().collect())
                .collect()
        };
        assert_eq!(as_pots(&replay), as_pots(&relaxed));
        assert!(trades.len() <= MAX_TRADES_IN_TOTAL);
    }

    /// Given pots that already admit a draw
    /// When they are relaxed
    /// Then nothing moves and nothing is recorded.
    #[test]
    fn pots_that_admit_a_draw_are_left_exactly_as_ranked() {
        let layout = crowded_first_pot(4);
        let refs: Vec<&str> = layout.iter().map(String::as_str).collect();
        let (seeding, associations) = field(&refs);

        let (relaxed, trades) = relax(&seeding, &associations, &four_pots());

        assert!(trades.is_empty());
        assert_eq!(relaxed, seeding);
    }

    /// Given an association that no trade can repair (more clubs than the others can absorb)
    /// When the pots are relaxed
    /// Then the seeding is returned untouched, for the draw to refuse.
    #[test]
    fn an_unrepairable_field_is_returned_untouched() {
        let layout = crowded_first_pot(20);
        let refs: Vec<&str> = layout.iter().map(String::as_str).collect();
        let (seeding, associations) = field(&refs);

        let (relaxed, trades) = relax(&seeding, &associations, &four_pots());

        assert!(trades.is_empty());
        assert_eq!(relaxed, seeding);
    }

    /// Given the explicit same-association relaxation is on
    /// When the pots are relaxed
    /// Then they are left alone: one relaxation at a time.
    #[test]
    fn the_authored_same_association_relaxation_makes_trading_unnecessary() {
        let layout = crowded_first_pot(6);
        let refs: Vec<&str> = layout.iter().map(String::as_str).collect();
        let (seeding, associations) = field(&refs);
        let mut rules = four_pots();
        rules.allow_same_association = true;

        let (relaxed, trades) = relax(&seeding, &associations, &rules);

        assert!(trades.is_empty());
        assert_eq!(relaxed, seeding);
    }
}
