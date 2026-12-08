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

    /// Given the shared contract file the frontend policy is also tested against
    /// When every origin of the enum is asked whether it presents as fact
    /// Then the answer is the contract's, so the Rust rule and the TypeScript mirror cannot drift
    ///      apart silently, and a new origin must be classified in the contract.
    #[test]
    fn the_rule_matches_the_contract_the_frontend_policy_is_tested_against() {
        let contract: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../src/lib/historyProvenance.contract.json"
        ))
        .unwrap();
        let names = |key: &str| -> Vec<String> {
            contract[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect()
        };
        let (shown, hidden) = (names("presentedAsFact"), names("notPresentedAsFact"));
        // An exhaustive match, no wildcard: a fifth origin is a compile error here until it is
        // listed below and classified in the contract.
        fn every_origin(probe: RecordOrigin) -> [RecordOrigin; 4] {
            match probe {
                RecordOrigin::Unverified
                | RecordOrigin::Recorded
                | RecordOrigin::Generated
                | RecordOrigin::Invented => [
                    RecordOrigin::Unverified,
                    RecordOrigin::Recorded,
                    RecordOrigin::Generated,
                    RecordOrigin::Invented,
                ],
            }
        }
        for origin in every_origin(RecordOrigin::default()) {
            let name = format!("{origin:?}");
            let listed = [shown.contains(&name), hidden.contains(&name)];
            assert_eq!(
                listed.iter().filter(|l| **l).count(),
                1,
                "{name} is classified once"
            );
            assert_eq!(origin.presents_as_fact(), listed[0], "{name}");
        }
        assert_eq!(
            shown.len() + hidden.len(),
            4,
            "the contract lists exactly the enum's origins"
        );
    }

    /// Given a record serialised before origins existed,
    /// When it is read,
    /// Then its origin is Unverified, never silently Recorded.
    #[test]
    fn a_legacy_record_without_an_origin_is_unverified() {
        assert_eq!(RecordOrigin::default(), RecordOrigin::Unverified);
    }
}
