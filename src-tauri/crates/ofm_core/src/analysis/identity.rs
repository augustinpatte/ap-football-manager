//! Which competition a recorded match line belongs to.
//!
//! A line written since schema v078 names it. An older one does not, and it is established only from
//! an exact record of the same fixture: the live competitions and the archived editions of its
//! season, matched by fixture id and by both clubs. Nothing is inferred from a club's division, its
//! current membership or a competition's name; a line no record names stays unidentified.

use std::collections::HashMap;

use domain::league::Fixture;

use crate::game::Game;

/// A fixture as a record names it; `None` for the competition once two records disagree.
struct Named {
    home: String,
    away: String,
    competition_id: Option<String>,
}

/// The fixtures of one season that the game still holds a record of.
#[derive(Default)]
pub struct CompetitionIndex {
    season: u32,
    fixtures: HashMap<String, Named>,
}

/// What a line says about its own match.
#[derive(Clone, Copy)]
pub struct LineKey<'a> {
    pub recorded: &'a str,
    pub season: u32,
    pub fixture_id: &'a str,
    pub home: &'a str,
    pub away: &'a str,
}

impl CompetitionIndex {
    /// The index of `season`, from the competitions in play and the archived editions.
    pub fn of_season(game: &Game, season: u32) -> Self {
        let mut index = Self {
            season,
            fixtures: HashMap::new(),
        };
        for competition in game
            .competitions_in_play()
            .iter()
            .filter(|c| c.season == season)
        {
            index.add(&competition.id, &competition.fixtures);
        }
        for edition in game.edition_archive.iter().filter(|e| e.season == season) {
            index.add(&edition.competition_id, &edition.fixtures);
        }
        index
    }

    fn add(&mut self, competition_id: &str, fixtures: &[Fixture]) {
        for fixture in fixtures.iter().filter(|f| f.is_competitive()) {
            let named = self
                .fixtures
                .entry(fixture.id.clone())
                .or_insert_with(|| Named {
                    home: fixture.home_team_id.clone(),
                    away: fixture.away_team_id.clone(),
                    competition_id: Some(competition_id.to_string()),
                });
            if named.competition_id.as_deref() != Some(competition_id)
                || named.home != fixture.home_team_id
                || named.away != fixture.away_team_id
            {
                named.competition_id = None;
            }
        }
    }

    /// The competition of a line, when something recorded it.
    pub fn resolve<'a>(&'a self, line: LineKey<'a>) -> Option<&'a str> {
        if !line.recorded.is_empty() {
            return Some(line.recorded);
        }
        if line.season != self.season {
            return None;
        }
        let named = self.fixtures.get(line.fixture_id)?;
        (named.home == line.home && named.away == line.away)
            .then_some(named.competition_id.as_deref())
            .flatten()
    }
}

#[cfg(test)]
mod tests;
