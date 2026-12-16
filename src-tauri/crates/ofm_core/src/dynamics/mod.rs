//! The dressing room: what shapes a side's state of mind, and what the manager can see of his own.
//!
//! * [`mindset`] is the one psychology model the match engines are given.
//! * [`familiarity`] records how long and how much players have played for their club.
//! * [`match_day`] reads a side's mindsets for one match.
//!
//! Morale (a player's short-term state), trust (in the manager), familiarity (working together),
//! influence (standing in the room) and partnerships (recorded starts together) are different
//! things; nothing here invents a relationship that no match or record shows.

pub mod familiarity;
pub mod match_day;
pub mod mindset;
pub(crate) mod record;
