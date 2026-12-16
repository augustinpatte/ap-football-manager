//! The one definition of a percentile over recorded match figures.
//!
//! Every screen that says "better than N % of his peers" reads it here, so the profile card and
//! the Data Hub cannot disagree about the same player in the same competition.
//!
//! * The peers are the players of one broad position group with at least [`MIN_MINUTES`] minutes
//!   (measured minutes, for a detailed figure) in one competition edition, the player himself
//!   included. Fewer than [`MIN_PEERS`] and there is no percentile.
//! * Ties take the middle rank: half of those level with him count below him, so a figure everybody
//!   shares reads as the 50th, never the 100th.
//! * A figure where less is better (fouls) is mirrored, so a high percentile always means he does
//!   well.

/// Minutes before a player is ranked, and before he counts as a peer.
pub const MIN_MINUTES: u32 = 450;
/// Peers, the player included, before a percentile is given.
pub const MIN_PEERS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    HigherIsBetter,
    LowerIsBetter,
}

/// Where `value` stands among `peers`, which include the player himself, as 0 to 100. `None` with
/// fewer than [`MIN_PEERS`] of them.
pub fn midrank(peers: &[f32], value: f32, direction: Direction) -> Option<u8> {
    if peers.len() < MIN_PEERS {
        return None;
    }
    let worse = peers
        .iter()
        .filter(|peer| match direction {
            Direction::HigherIsBetter => **peer < value,
            Direction::LowerIsBetter => **peer > value,
        })
        .count() as f32;
    let level = peers.iter().filter(|peer| **peer == value).count() as f32;
    Some(((worse + level / 2.0) * 100.0 / peers.len() as f32).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ten() -> Vec<f32> {
        (1..=10).map(|v| v as f32).collect()
    }

    /// Given fewer peers than the minimum, the player included
    /// Then there is no percentile at all.
    #[test]
    fn too_few_peers_give_no_percentile() {
        let nine: Vec<f32> = (1..=9).map(|v| v as f32).collect();
        assert_eq!(midrank(&nine, 9.0, Direction::HigherIsBetter), None);
        assert!(midrank(&ten(), 9.0, Direction::HigherIsBetter).is_some());
    }

    /// Given the best and the worst of ten distinct figures
    /// Then each takes the middle of his own rank: 95th and 5th, never 100th or 0th.
    #[test]
    fn the_extremes_take_the_middle_of_their_rank() {
        assert_eq!(midrank(&ten(), 10.0, Direction::HigherIsBetter), Some(95));
        assert_eq!(midrank(&ten(), 1.0, Direction::HigherIsBetter), Some(5));
    }

    /// Given a figure everybody shares
    /// Then each reads as the 50th.
    #[test]
    fn a_tie_across_everybody_is_the_middle() {
        assert_eq!(
            midrank(&[0.0; 12], 0.0, Direction::HigherIsBetter),
            Some(50)
        );
    }

    /// Given a figure where less is better
    /// Then the fewest is ranked high and the most low.
    #[test]
    fn less_is_better_mirrors_the_rank() {
        assert_eq!(midrank(&ten(), 1.0, Direction::LowerIsBetter), Some(95));
        assert_eq!(midrank(&ten(), 10.0, Direction::LowerIsBetter), Some(5));
    }
}
