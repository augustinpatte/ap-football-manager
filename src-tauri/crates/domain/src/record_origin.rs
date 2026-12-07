use serde::{Deserialize, Serialize};

/// Where a record of the past came from, so a screen can tell a played season from one the world
/// generator made up. Presentation reads it; no rule of the simulation does.
///
/// A save written before origins were kept loads as [`RecordOrigin::Unverified`]: nothing about
/// such a record is assumed, and `ofm_core::record_origins` classifies it from facts it can prove.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecordOrigin {
    /// Provenance not established. Never shown as history that happened.
    #[default]
    Unverified,
    /// Played in this career, or recorded by the world file the career started from.
    Recorded,
    /// Made up at career creation for a world whose clubs and people are themselves fictional, so
    /// it is the world's own past.
    Generated,
    /// Made up at career creation for a real club or person: it never happened, and presenting it
    /// as a result would be a falsehood. The simulation still reads it as an initial condition.
    Invented,
}

impl RecordOrigin {
    /// Whether a screen may present the record as something that happened in its world.
    pub fn presents_as_fact(self) -> bool {
        matches!(self, Self::Recorded | Self::Generated)
    }
}

#[cfg(test)]
mod tests {
    use super::RecordOrigin;

    /// Given a record's origin,
    /// When a screen asks whether it may present it as fact,
    /// Then only a played or a fictional-world record may be shown; an unknown or invented one not.
    #[test]
    fn only_recorded_and_generated_records_are_presented_as_fact() {
        assert!(RecordOrigin::Recorded.presents_as_fact());
        assert!(RecordOrigin::Generated.presents_as_fact());
        assert!(!RecordOrigin::Invented.presents_as_fact());
        assert!(!RecordOrigin::Unverified.presents_as_fact());
    }

    /// Given a record serialised before origins existed,
    /// When it is read,
    /// Then its origin is Unverified, never silently Recorded.
    #[test]
    fn a_legacy_record_without_an_origin_is_unverified() {
        assert_eq!(RecordOrigin::default(), RecordOrigin::Unverified);
    }
}
