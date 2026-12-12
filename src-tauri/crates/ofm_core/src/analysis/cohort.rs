//! Who a club or a player is compared with. The default is the competition itself, the division and
//! edition whose lines name it; the whole world's matches of a kind is a separate choice, labelled as
//! such; and when the records cannot say which competition a match belonged to, there is no
//! comparison rather than a mixed one.

use std::collections::BTreeSet;

use domain::league::FixtureCompetition;
use serde::{Deserialize, Serialize};

use super::CompetitionScope;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Benchmark {
    /// The clubs of the same competition and edition.
    #[default]
    Competition,
    /// Every recorded match of the same kind of competition, in every country.
    Worldwide,
}

/// Why no comparison is given, as a key the screen words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NoStanding {
    /// Competitions of different kinds are not comparable (choose one).
    ScopeMixed,
    /// A window of the latest matches is not a period every club shares.
    WindowIsPartial,
    /// A home or away split is not what the other clubs were measured on.
    VenueSplit,
    /// The team has too few matches in the scope.
    TooFewMatches,
    /// The records do not say which competition some of the matches belonged to.
    CompetitionUnknown,
    /// The matches are of more than one competition of this kind (choose one).
    SeveralCompetitions,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cohort {
    pub worldwide: bool,
    pub kind: CompetitionScope,
    /// The competition compared within; `None` for the worldwide benchmark.
    pub competition_id: Option<String>,
}

impl Cohort {
    pub fn admits(&self, kind: &FixtureCompetition, competition_id: Option<&str>) -> bool {
        if !self.kind.admits(kind) {
            return false;
        }
        self.worldwide || competition_id == self.competition_id.as_deref()
    }
}

/// The cohort for a subject whose own matches in the scope are `own`: their kind and, where the
/// records say it, their competition.
pub fn choose(
    own: &[(&FixtureCompetition, Option<&str>)],
    scope: CompetitionScope,
    competition_id: Option<&str>,
    benchmark: Benchmark,
) -> Result<Cohort, NoStanding> {
    let chosen = |id: &str| own.iter().find(|(_, c)| *c == Some(id));
    let kind = match competition_id {
        Some(id) => CompetitionScope::of(chosen(id).ok_or(NoStanding::TooFewMatches)?.0),
        None => scope,
    };
    if kind == CompetitionScope::Competitive {
        return Err(NoStanding::ScopeMixed);
    }
    let competition_id = match (benchmark, competition_id) {
        (Benchmark::Worldwide, _) => None,
        (Benchmark::Competition, Some(id)) => Some(id.to_string()),
        (Benchmark::Competition, None) => Some(the_only_one(own, kind)?),
    };
    Ok(Cohort {
        worldwide: benchmark == Benchmark::Worldwide,
        kind,
        competition_id,
    })
}

fn the_only_one(
    own: &[(&FixtureCompetition, Option<&str>)],
    kind: CompetitionScope,
) -> Result<String, NoStanding> {
    let mut found = BTreeSet::new();
    for (_, competition) in own.iter().filter(|(of, _)| kind.admits(of)) {
        found.insert(competition.ok_or(NoStanding::CompetitionUnknown)?);
    }
    let mut ids = found.into_iter();
    match (ids.next(), ids.next()) {
        (Some(id), None) => Ok(id.to_string()),
        (None, _) => Err(NoStanding::TooFewMatches),
        _ => Err(NoStanding::SeveralCompetitions),
    }
}
