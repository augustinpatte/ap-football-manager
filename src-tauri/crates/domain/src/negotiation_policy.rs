//! How the manager wants his staff to negotiate, and how big a squad they should keep.
//!
//! Separate from what the staff is *allowed* to do (the duties and the spending limits in
//! [`crate::delegation`]): a policy shapes the prices asked and offered, never who may act or what
//! the club can pay. Pure data; the rules that read it live in `ofm_core::staff_system`.

use serde::{Deserialize, Serialize};

/// Smallest senior squad the manager may ask for.
pub const MIN_PREFERRED_SQUAD: u8 = 20;
/// Largest: the senior list itself.
pub const MAX_PREFERRED_SQUAD: u8 = 30;
/// What a career that never chose has.
pub const DEFAULT_PREFERRED_SQUAD: u8 = 25;

/// How hard the staff holds out when a club offers for one of the manager's players.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SellingStance {
    Flexible,
    #[default]
    Balanced,
    Firm,
    VeryFirm,
}

/// How much the staff is ready to pay for a player the squad needs.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BuyingStance {
    Economical,
    #[default]
    Balanced,
    Ambitious,
}

/// The manager's standing instructions on the market. A career saved before they existed reads as
/// the default.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct NegotiationPolicy {
    pub selling: SellingStance,
    pub buying: BuyingStance,
    /// Senior players the manager wants on the list.
    pub preferred_squad_size: u8,
    /// A first choice or important deputy is not let go before somebody comparable is in.
    pub secure_replacements: bool,
}

impl Default for NegotiationPolicy {
    fn default() -> Self {
        Self {
            selling: SellingStance::default(),
            buying: BuyingStance::default(),
            preferred_squad_size: DEFAULT_PREFERRED_SQUAD,
            secure_replacements: true,
        }
    }
}

impl NegotiationPolicy {
    /// Whether every figure is one the manager may choose.
    pub fn is_valid(&self) -> bool {
        (MIN_PREFERRED_SQUAD..=MAX_PREFERRED_SQUAD).contains(&self.preferred_squad_size)
    }

    /// The size the staff plans for, held inside the allowed range whatever a file says.
    pub fn squad_size(&self) -> usize {
        usize::from(
            self.preferred_squad_size
                .clamp(MIN_PREFERRED_SQUAD, MAX_PREFERRED_SQUAD),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given a delegation file written before policies existed
    /// When it is read
    /// Then the policy is the balanced one, at twenty-five players, replacements secured first.
    #[test]
    fn a_missing_policy_reads_as_balanced() {
        let policy: NegotiationPolicy = serde_json::from_str("{}").unwrap();
        assert_eq!(policy, NegotiationPolicy::default());
        assert_eq!(policy.selling, SellingStance::Balanced);
        assert_eq!(policy.buying, BuyingStance::Balanced);
        assert_eq!(policy.preferred_squad_size, 25);
        assert!(policy.secure_replacements);
    }

    /// Given sizes either side of the allowed range
    /// When they are checked and planned for
    /// Then only 20 to 30 are valid and planning stays inside it.
    #[test]
    fn the_preferred_size_is_held_to_twenty_through_thirty() {
        let at = |preferred_squad_size| NegotiationPolicy {
            preferred_squad_size,
            ..NegotiationPolicy::default()
        };
        assert!(!at(19).is_valid() && !at(31).is_valid());
        assert!(at(20).is_valid() && at(30).is_valid());
        assert_eq!((at(5).squad_size(), at(99).squad_size()), (20, 30));
    }
}
