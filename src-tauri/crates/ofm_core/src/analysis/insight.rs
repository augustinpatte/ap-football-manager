//! One thing an analysis says, as a key the screen words and the figures it rests on.

use std::collections::BTreeMap;

use serde::Serialize;

/// What sort of statement it is. The screens keep them apart: an observation is recorded, an
/// interpretation is one reading of it, a suggestion is optional and changes nothing by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum InsightKind {
    Observation,
    Interpretation,
    Suggestion,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Insight {
    pub kind: InsightKind,
    /// The statement; its wording lives in the locales.
    pub key: String,
    pub params: BTreeMap<String, String>,
    /// Matches the figures are over, when the statement rests on more than one.
    pub sample: Option<u32>,
}

impl Insight {
    pub(crate) fn new<V: ToString>(
        kind: InsightKind,
        key: &str,
        params: impl IntoIterator<Item = (&'static str, V)>,
    ) -> Self {
        Self {
            kind,
            key: key.to_string(),
            params: params
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            sample: None,
        }
    }

    pub(crate) fn over(mut self, matches: u32) -> Self {
        self.sample = Some(matches);
        self
    }
}
