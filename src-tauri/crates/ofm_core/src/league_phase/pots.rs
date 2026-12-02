//! The one relaxation the draw allows itself: trading two clubs across a pot boundary.
//!
//! UEFA ranks the pots by club coefficient and then forbids two clubs of one association from
//! meeting. The two collide when the ranking puts too many clubs of one association into one pot:
//! with nine clubs a pot, five of one association need ten opponents from the four others, so no
//! draw exists (a pot-level Hall condition). Regulation 16.03 lets UEFA adapt the draw conditions
//! for such a case; this module is the game's smallest version of that.
//!
//! The pots are left as ranked whenever a draw exists. Only when one does not, two clubs of
//! different associations in neighbouring pots exchange places, one exchange at a time (the one that
//! leaves the fewest pot-block violations, the smallest displacement in rank breaking ties), until
//! the draw is possible. No pairing restriction is ever relaxed, and every trade is
//! returned so it can be recorded and shown. A field no sequence of trades can repair is left to
//! the draw to refuse.

use domain::league_phase::{LeaguePhaseRules, PotAdjustment};
use std::collections::BTreeMap;

/// Trades tried before the field is given back to the draw as it stands. A field whose ranking
/// clusters several associations into the same pots (a real coefficient order does, the strongest
/// associations being the strongest clubs) can need a trade for every crowded pot; the bound keeps
/// the clubs near the ranking they earned, and a field that needs more is genuinely unfit.
const MAX_TRADES: usize = 12;

/// Pot-block violations: for each association, each pair of pots `(from, to)`, how many clubs it
/// has in `from` beyond the room the other clubs of `to` leave it. The same condition
/// `draw::check_pot_blocks` states, counted instead of named so trades can be compared.
fn violations(
    seeding: &[String],
    pot_size: usize,
    associations: &BTreeMap<String, String>,
) -> usize {
    let pot_count = seeding.len() / pot_size;
    let mut members: BTreeMap<(&str, usize), usize> = BTreeMap::new();
    for (index, club) in seeding.iter().enumerate() {
        let association = associations.get(club).map_or("", String::as_str);
        *members.entry((association, index / pot_size)).or_default() += 1;
    }
    let mut total = 0;
    for (&(association, _), &count) in &members {
        for to in 0..pot_count {
            let theirs = members.get(&(association, to)).copied().unwrap_or(0);
            if count > pot_size - theirs {
                total += count - (pot_size - theirs);
            }
        }
    }
    total
}

/// The seeding after a single trade that moves the crowded association's club out of `pot` toward
/// `neighbour`, or `None` when there is nobody to trade with.
fn trade(
    seeding: &[String],
    pot_size: usize,
    associations: &BTreeMap<String, String>,
    association: &str,
    pot: usize,
    neighbour: usize,
) -> Option<(Vec<String>, PotAdjustment)> {
    let of = |club: &String| associations.get(club).map_or("", String::as_str);
    let range = |p: usize| p * pot_size..(p + 1) * pot_size;
    let downward = neighbour > pot;
    // Nearest to the boundary on both sides keeps the displacement in ranks smallest.
    let moved_index = if downward {
        range(pot).rev().find(|i| of(&seeding[*i]) == association)?
    } else {
        range(pot).find(|i| of(&seeding[*i]) == association)?
    };
    let exchanged_index = if downward {
        range(neighbour).find(|i| of(&seeding[*i]) != association)?
    } else {
        range(neighbour)
            .rev()
            .find(|i| of(&seeding[*i]) != association)?
    };
    let mut traded = seeding.to_vec();
    traded.swap(moved_index, exchanged_index);
    let adjustment = PotAdjustment {
        moved_club_id: seeding[moved_index].clone(),
        exchanged_club_id: seeding[exchanged_index].clone(),
        from_pot: pot as u8,
        to_pot: neighbour as u8,
    };
    Some((traded, adjustment))
}

/// The seeding and the trades that make its pots drawable, or the seeding untouched with no
/// trades when it already is or when no trade helps.
pub fn relax(
    seeding: &[String],
    associations: &BTreeMap<String, String>,
    rules: &LeaguePhaseRules,
) -> (Vec<String>, Vec<PotAdjustment>) {
    let pot_size = rules.pot_size();
    if rules.allow_same_association || seeding.len() != rules.field_size() {
        return (seeding.to_vec(), Vec::new());
    }
    let pot_count = usize::from(rules.pot_count);
    let mut current = seeding.to_vec();
    let mut trades = Vec::new();
    while trades.len() < MAX_TRADES {
        let before = violations(&current, pot_size, associations);
        if before == 0 {
            return (current, trades);
        }
        // Every exchange of two clubs of different associations between neighbouring pots: the
        // one that leaves the fewest violations wins, the smallest displacement in rank breaking
        // ties. Not only the clubs nearest a boundary: a pot crowded by one association may only
        // be relieved by a club that is further from the boundary but sits among a neighbour's
        // gaps, and the nearest-club rule left such fields undrawable.
        let mut best: Option<(usize, usize, Vec<String>, PotAdjustment)> = None;
        let of = |club: &String| associations.get(club).map_or("", String::as_str);
        for pot in 0..pot_count.saturating_sub(1) {
            for upper in pot * pot_size..(pot + 1) * pot_size {
                for lower in (pot + 1) * pot_size..(pot + 2) * pot_size {
                    if of(&current[upper]) == of(&current[lower]) {
                        continue;
                    }
                    let mut traded = current.clone();
                    traded.swap(upper, lower);
                    let after = violations(&traded, pot_size, associations);
                    if after >= before {
                        continue;
                    }
                    // Reading from the boundary: the displacement is how far both clubs travel.
                    let displacement = (lower - upper) * 2;
                    let key = (after, displacement);
                    if best
                        .as_ref()
                        .is_none_or(|(held, moved, ..)| key < (*held, *moved))
                    {
                        // The higher-pot club of the exchange is recorded as the one that moved down.
                        let adjustment = PotAdjustment {
                            moved_club_id: current[upper].clone(),
                            exchanged_club_id: current[lower].clone(),
                            from_pot: pot as u8,
                            to_pot: (pot + 1) as u8,
                        };
                        best = Some((after, displacement, traded, adjustment));
                    }
                }
            }
        }
        let Some((_, _, traded, adjustment)) = best else {
            return (seeding.to_vec(), Vec::new());
        };
        current = traded;
        trades.push(adjustment);
    }
    if violations(&current, pot_size, associations) == 0 {
        (current, trades)
    } else {
        (seeding.to_vec(), Vec::new())
    }
}

/// Trades tried after a refused draw, on top of the ones [`relax`] made.
pub(super) const MAX_ESCALATING_TRADES: usize = 4;

/// Every trade one edition's pots may carry in all: the relaxation's and the escalation's.
#[cfg(test)]
pub(super) const MAX_TRADES_IN_TOTAL: usize = MAX_TRADES + MAX_ESCALATING_TRADES;

/// One more trade for pots that [`relax`] left alone because they pass the pot-level counts, when the
/// draw was refused all the same (`searchExhausted`: no draw was found from any of its restarts). The
/// counts are necessary, not sufficient: a pot with four clubs of one association among nine leaves
/// them only five others to meet, which the counts allow and the search cannot satisfy. The trade
/// moves the club of the most crowded association-in-a-pot that is nearest the boundary with the
/// neighbouring pot holding fewer of its association (the nearest club of another association comes
/// the other way, exactly as [`relax`]'s trades go), so the displacement in rank is the smallest the
/// crowding allows. It is recorded like every other trade. `None` when no pot holds more than two clubs of one association: nothing is
/// crowded, and the refusal stands.
pub fn crowded_trade(
    seeding: &[String],
    associations: &BTreeMap<String, String>,
    rules: &LeaguePhaseRules,
) -> Option<(Vec<String>, PotAdjustment)> {
    let pot_size = rules.pot_size();
    let pot_count = usize::from(rules.pot_count);
    if rules.allow_same_association || seeding.len() != rules.field_size() {
        return None;
    }
    let of = |club: &String| associations.get(club).map_or("", String::as_str);
    let mut members: BTreeMap<(&str, usize), usize> = BTreeMap::new();
    for (index, club) in seeding.iter().enumerate() {
        *members.entry((of(club), index / pot_size)).or_default() += 1;
    }
    // The most crowded association in a pot; the stronger pot and the association's name break ties,
    // so the choice is the same on every machine.
    let (&(association, pot), &count) = members.iter().max_by(|(a, ca), (b, cb)| {
        ca.cmp(cb)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| b.0.cmp(a.0))
    })?;
    if count <= 2 {
        return None;
    }
    let in_pot =
        |association: &str, pot: usize| members.get(&(association, pot)).copied().unwrap_or(0);
    let neighbour = [pot.checked_sub(1), (pot + 1 < pot_count).then_some(pot + 1)]
        .into_iter()
        .flatten()
        .min_by_key(|&candidate| {
            (
                in_pot(association, candidate),
                candidate.abs_diff(pot_count / 2),
            )
        })?;
    trade(seeding, pot_size, associations, association, pot, neighbour)
}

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
        assert_eq!(relaxed[4], "c09");
        assert_eq!(relaxed[9], "c04");
        for pot in relaxed.chunks(9) {
            let held = pot.iter().filter(|c| associations[*c] == "E").count();
            assert!(held <= 4);
        }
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

    /// Given pots that pass the counts but hold four clubs of one association in a single pot
    /// When a refused draw asks for one more trade
    /// Then the one nearest the pot boundary (the highest-ranked, as the pot trades upward) trades
    ///      with the nearest club of another association in the neighbouring pot, as `relax`
    ///      trades, and a field with nothing
    ///      crowded (no pot holds three of one association) gets none.
    #[test]
    fn a_pot_with_four_of_one_association_sheds_one_when_the_draw_is_refused() {
        let mut layout: Vec<String> = (0..36).map(|i| format!("u{i}")).collect();
        for slot in [27, 28, 29, 30] {
            layout[slot] = "E".to_string();
        }
        let refs: Vec<&str> = layout.iter().map(String::as_str).collect();
        let (seeding, associations) = field(&refs);

        let (traded, adjustment) = crowded_trade(&seeding, &associations, &four_pots())
            .expect("four of one association in a pot is crowded");

        assert_eq!(adjustment.moved_club_id, "c27");
        assert_eq!((adjustment.from_pot, adjustment.to_pot), (3, 2));
        assert_eq!(adjustment.exchanged_club_id, "c26");
        assert_eq!(traded[27], "c26");
        assert_eq!(traded[26], "c27");

        let calm: Vec<String> = (0..36).map(|i| format!("u{}", i / 2)).collect();
        let refs: Vec<&str> = calm.iter().map(String::as_str).collect();
        let (seeding, associations) = field(&refs);
        assert!(crowded_trade(&seeding, &associations, &four_pots()).is_none());
    }
}
