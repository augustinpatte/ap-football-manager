//! What the manager's negotiation policy means in figures. A stance changes the prices the
//! assistant asks, offers and walks away at; it grants no authority and lifts no financial, consent
//! or registration rule, all of which are the transfer engine's and apply to every step.

use domain::delegation::ASSISTANT_LISTING_CAPACITY;
use domain::negotiation_policy::{BuyingStance, SellingStance};

use crate::ai_squad_sales::Reason;

/// How the assistant sells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct SellTerms {
    /// Share of the club's own price (per cent) at which an offer is taken at once.
    pub accept_pct: f64,
    /// What the assistant asks for instead of a lower one.
    pub counter_pct: f64,
    /// Share he settles for once his counters are spent.
    pub settle_pct: f64,
    /// Added to the premium he wants for a first choice.
    pub starter_premium_add: f64,
    /// Counter-offers on one offer before he settles or leaves it: his patience.
    pub max_counters: u8,
    /// An offer at this share is exceptional: no premium is asked for a first choice whose sale
    /// funds the side. It never waives the replacement the manager asks for.
    pub exceptional_pct: f64,
}

pub(super) fn sell_terms(stance: SellingStance) -> SellTerms {
    let terms = |accept, counter, settle, premium, counters, exceptional| SellTerms {
        accept_pct: accept,
        counter_pct: counter,
        settle_pct: settle,
        starter_premium_add: premium,
        max_counters: counters,
        exceptional_pct: exceptional,
    };
    match stance {
        SellingStance::Flexible => terms(90.0, 95.0, 80.0, -10.0, 1, 115.0),
        SellingStance::Balanced => terms(100.0, 100.0, 90.0, 0.0, 2, 125.0),
        SellingStance::Firm => terms(112.0, 116.0, 105.0, 15.0, 2, 140.0),
        // What a buyer who valued the player a little above the club's price can still meet: a
        // buyer answers a counter up to 120 % of the larger of that price and his own bid, so a
        // counter at 130 % (REALISM18: 15 careers) was met by nobody and nothing was sold, while
        // 124 % is met by the buyers who bid about 3.4 % or more over the price (1.2 x 103.4 %) and by none
        // that bid under it.
        SellingStance::VeryFirm => terms(120.0, 124.0, 112.0, 35.0, 3, 160.0),
    }
}

/// How readily the assistant puts a player up for sale before anyone has asked for him.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ListingTerms {
    /// Players he may have listed at once.
    pub capacity: usize,
    /// Whether he lists a player the side merely has no use for. The reasons that are not mere
    /// surplus (the books, a player leaving anyway, a sale that funds the side) are always listed,
    /// so no stance freezes a squad.
    pub lists_mere_surplus: bool,
}

impl ListingTerms {
    /// Whether a player listed for this reason is one this seller puts on the list.
    pub(super) fn lists(self, reason: Reason) -> bool {
        self.lists_mere_surplus || reason != Reason::Surplus
    }
}

/// A flexible seller keeps one more spare on the list than the balanced default, and a very firm
/// one, who will not hawk a player nobody has asked about, lists a spare only for a reason
/// beyond surplus and never more than one at once.
pub(super) fn listing_terms(stance: SellingStance) -> ListingTerms {
    let (capacity, lists_mere_surplus) = match stance {
        SellingStance::Flexible => (ASSISTANT_LISTING_CAPACITY + 1, true),
        SellingStance::Balanced | SellingStance::Firm => (ASSISTANT_LISTING_CAPACITY, true),
        SellingStance::VeryFirm => (1, false),
    };
    ListingTerms {
        capacity,
        lists_mere_surplus,
    }
}

/// How much the target matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Urgency {
    /// A group badly short.
    Urgent,
    /// A group under its target.
    Depth,
    /// A better player where the squad is sound in numbers.
    Quality,
}

/// How the assistant buys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BuyTerms {
    /// His opening bid, per cent of the price he reads the selling club to ask. It has to clear
    /// the seller's counter-offer floor (88 %).
    pub opening_pct: u64,
    /// The most he goes to without the manager, per cent of the same.
    pub ceiling_pct: u64,
    /// A club asking more than this per cent of the player's value is not worth the chase.
    pub overpriced_pct: u64,
    /// The most of the money for transfers one signing may take.
    pub budget_share_pct: i64,
    /// Rounds of one negotiation before he gives it up.
    pub max_rounds: u8,
}

/// With three or more places to fill, no single signing may take as much of the money.
const MANY_GAPS: usize = 3;
const MANY_GAPS_SHARE_PCT: i64 = 70;

pub(super) fn buy_terms(stance: BuyingStance, urgency: Urgency, gaps: usize) -> BuyTerms {
    let (opening_pct, ceiling_pct, overpriced_pct, budget_share_pct, max_rounds) = match stance {
        BuyingStance::Economical => (90, 100, 125, 45, 4),
        // The figures every career negotiated with before there was a policy.
        BuyingStance::Balanced => (95, 110, 150, 60, 5),
        BuyingStance::Ambitious => (100, 125, 180, 75, 6),
    };
    // A premium is paid where it is justified: a hole in the side, or a player who improves it.
    // Cover for a group that is merely under its target is not worth one, and an economical
    // buyer pays none for anything.
    let premium: u64 = match (stance, urgency) {
        (BuyingStance::Economical, _) | (_, Urgency::Quality) => 0,
        (_, Urgency::Urgent) => 15,
        (_, Urgency::Depth) => 0,
    };
    let depth_discount: u64 = match urgency {
        Urgency::Depth => 10,
        Urgency::Urgent | Urgency::Quality => 0,
    };
    let share = if gaps >= MANY_GAPS && urgency != Urgency::Quality {
        budget_share_pct * MANY_GAPS_SHARE_PCT / 100
    } else {
        budget_share_pct
    };
    BuyTerms {
        opening_pct,
        ceiling_pct,
        overpriced_pct: overpriced_pct + premium - depth_discount,
        budget_share_pct: share,
        max_rounds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given the four selling stances
    /// When their figures are compared
    /// Then each more demanding one asks at least as much at every step.
    #[test]
    fn a_more_demanding_seller_asks_more_at_every_step() {
        let all = [
            SellingStance::Flexible,
            SellingStance::Balanced,
            SellingStance::Firm,
            SellingStance::VeryFirm,
        ]
        .map(sell_terms);
        for pair in all.windows(2) {
            assert!(pair[0].accept_pct < pair[1].accept_pct);
            assert!(pair[0].counter_pct < pair[1].counter_pct);
            assert!(pair[0].settle_pct < pair[1].settle_pct);
            assert!(pair[0].starter_premium_add < pair[1].starter_premium_add);
            assert!(pair[0].exceptional_pct < pair[1].exceptional_pct);
            assert!(pair[0].max_counters <= pair[1].max_counters);
        }
    }

    /// Given the firmest seller and a buyer who valued the player a little above the club's price
    /// (5 % over, as a keen bid is)
    /// When the seller counters
    /// Then the buyer can pay what he asks: a stance that asks more than any buyer will ever pay
    ///   does not sell cautiously, it sells nothing (very firm sold nothing in a summer of offers
    ///   when it countered at 130 %).
    #[test]
    fn the_firmest_seller_asks_what_a_keen_buyer_can_pay() {
        let keen_bid_share = 105.0;
        let ceiling = keen_bid_share * crate::transfers::BUYER_COUNTER_CEILING_RATIO;
        for stance in [SellingStance::Firm, SellingStance::VeryFirm] {
            let terms = sell_terms(stance);
            assert!(
                terms.counter_pct <= ceiling,
                "{stance:?} counters at {} against a keen buyer's {ceiling}",
                terms.counter_pct
            );
            assert!(terms.settle_pct <= terms.counter_pct);
        }
    }

    /// Given the three buying stances at the same urgency
    /// When their figures are compared
    /// Then a more ambitious buyer opens higher, goes further and pays a bigger premium.
    #[test]
    fn a_more_ambitious_buyer_goes_further() {
        let all = [
            BuyingStance::Economical,
            BuyingStance::Balanced,
            BuyingStance::Ambitious,
        ]
        .map(|stance| buy_terms(stance, Urgency::Quality, 0));
        for pair in all.windows(2) {
            assert!(pair[0].opening_pct < pair[1].opening_pct);
            assert!(pair[0].ceiling_pct < pair[1].ceiling_pct);
            assert!(pair[0].overpriced_pct < pair[1].overpriced_pct);
            assert!(pair[0].budget_share_pct < pair[1].budget_share_pct);
        }
        assert!(all[0].opening_pct >= 88, "below the seller's counter floor");
    }

    /// Given a career that never chose a buying stance
    /// When it prices an upgrade
    /// Then it uses the figures delegated recruitment always used.
    #[test]
    fn balanced_buying_keeps_the_figures_careers_already_played_with() {
        let terms = buy_terms(BuyingStance::default(), Urgency::Quality, 0);
        assert_eq!(
            terms,
            BuyTerms {
                opening_pct: 95,
                ceiling_pct: 110,
                overpriced_pct: 150,
                budget_share_pct: 60,
                max_rounds: 5,
            }
        );
    }

    /// Given an urgent need and mere cover
    /// When a balanced buyer prices them
    /// Then only the urgent one earns a premium, and several gaps cap each signing's share.
    #[test]
    fn urgency_earns_a_premium_and_many_gaps_share_the_money() {
        let urgent = buy_terms(BuyingStance::Balanced, Urgency::Urgent, 1);
        let depth = buy_terms(BuyingStance::Balanced, Urgency::Depth, 1);
        assert!(urgent.overpriced_pct > depth.overpriced_pct);
        let many = buy_terms(BuyingStance::Balanced, Urgency::Urgent, 5);
        assert!(many.budget_share_pct < urgent.budget_share_pct);
        let thrifty = |u| buy_terms(BuyingStance::Economical, u, 0).overpriced_pct;
        assert_eq!(thrifty(Urgency::Urgent), thrifty(Urgency::Quality));
    }
}
