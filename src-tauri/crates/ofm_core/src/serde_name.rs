//! The name a unit enum variant serializes under, for the places that carry a variant as text.

use serde::Serialize;

/// The variant's serialized name (`goalLandmark`, `transfer_fee_out`), or empty for a value that
/// does not serialize as a string. One place, so a kind carried as text is named the way the save
/// and the screens name it.
pub(crate) fn serde_name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::serde_name;
    use domain::career_memory::MilestoneKind;
    use domain::finance::CashKind;

    /// Given variants of two enums with different casing rules
    /// Then each is named as its own serde attribute says.
    #[test]
    fn a_variant_is_named_as_it_is_serialized() {
        assert_eq!(serde_name(&MilestoneKind::GoalLandmark), "goalLandmark");
        assert_eq!(serde_name(&CashKind::TransferFeeOut), "transfer_fee_out");
    }
}
