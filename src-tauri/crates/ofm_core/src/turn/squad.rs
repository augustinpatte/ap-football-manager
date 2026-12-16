use crate::game::Game;
use crate::player_rating::{
    effective_rating_for_assignment, formation_slots, positional_fit_for_assignment,
};
use crate::squad_intelligence::assignment;
use crate::stable_hash::{stable_hash, unit_interval};
use domain::player::Position as DomainPosition;
use engine::{
    BreakSpeed, CounterPressDuration, DefensiveLine, DefensiveShape, MarkingStyle, PlayStyle,
    PlayerData, PlayerRole as EnginePlayerRole, Position, PressingIntensity, TacticsBuildUpStyle,
    TacticsConfig, TacticsPitchWidth, TeamData, Tempo,
};
use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------------------
// Domain → Engine conversion with starting XI / bench split
// ---------------------------------------------------------------------------

/// Writes each player's mindset into the engine's copy of a side: the part of the bridge that
/// carries the dressing room ([`crate::dynamics`]) into a match. A player not named is neutral.
pub(crate) fn apply_mindsets(
    side: &mut TeamData,
    bench: &mut [PlayerData],
    mindsets: &std::collections::BTreeMap<String, i8>,
) {
    for player in side.players.iter_mut().chain(bench) {
        player.mindset = mindsets.get(&player.id).copied().unwrap_or(0);
    }
}

pub(crate) fn build_team_with_bench(game: &Game, team_id: &str) -> (TeamData, Vec<PlayerData>) {
    let club = crate::match_day_eligibility::club_players(&game.players, team_id);
    build_team_with_bench_from(game, team_id, &club, None)
}

/// [`build_team_with_bench`] for a caller that already holds the club's players (`club`), so a
/// fixture's kick-off finds them once for the team, the bench and the set-piece takers.
pub(crate) fn build_team_with_bench_from(
    game: &Game,
    team_id: &str,
    club: &[&domain::player::Player],
    lookups: Option<&super::matchday_lookups::MatchdayLookups>,
) -> (TeamData, Vec<PlayerData>) {
    let team = game.teams.iter().find(|t| t.id == team_id);
    let (name, formation, play_style, tactics, saved_xi_ids) = match team {
        Some(t) => (
            t.name.clone(),
            t.formation.clone(),
            match t.play_style {
                domain::team::PlayStyle::Attacking => PlayStyle::Attacking,
                domain::team::PlayStyle::Defensive => PlayStyle::Defensive,
                domain::team::PlayStyle::Possession => PlayStyle::Possession,
                domain::team::PlayStyle::Counter => PlayStyle::Counter,
                domain::team::PlayStyle::HighPress => PlayStyle::HighPress,
                _ => PlayStyle::Balanced,
            },
            domain_to_engine_tactics(&t.tactics_phase),
            t.starting_xi_ids.as_slice(),
        ),
        None => (
            "Unknown".into(),
            "4-4-2".into(),
            PlayStyle::Balanced,
            TacticsConfig::default(),
            &[] as &[String],
        ),
    };

    let eligible = crate::match_day_eligibility::eligible_among(club);
    let available_players: Vec<_> = eligible.iter().copied().filter(|p| p.can_play()).collect();
    let player_roles = team.map(|t| &t.player_roles);
    // `deployed` is the granular slot the player occupies; `None` for the bench,
    // where the player's own position is used instead. The engine's coarse
    // position is derived from this so a player fielded out of position (e.g. a
    // striker at centre-back) is simulated in the position they actually play.
    // A role counts only where the position a player is playing admits it: his
    // slot if he starts, his natural position on the bench — the same rule the
    // player's own role command enforces. Stored roles can outlive it: AI roles
    // are chosen against a coarse bucket (`Forward` admits `WideForward`, a
    // striker's slot does not), and anyone's can go stale when the side changes.
    let convert_player = |p: &domain::player::Player, deployed: Option<&DomainPosition>| {
        let playing_at = deployed.unwrap_or(&p.natural_position);
        let role = player_roles
            .and_then(|roles| roles.get(&p.id))
            .filter(|role| playing_at.admits_role(role))
            .map(domain_to_engine_role)
            .unwrap_or(EnginePlayerRole::Standard);
        to_engine_player(p, role, deployed)
    };

    // The user manages their own XI by hand (saved_xi_ids); AI clubs are managed
    // by a reputation-driven policy that picks a first-choice XI and rotates for
    // load management. Gate on the user team explicitly, NOT on "saved XI empty",
    // so the human's early-career auto-built XI stays reputation-independent.
    let is_user_team = game.manager.team_id.as_deref() == Some(team_id);
    let mut starting_players = if is_user_team {
        select_starting_xi(saved_xi_ids, &available_players, &formation)
    } else {
        let quality = team_management_quality(game, team);
        // The same club must name the same side however often this is called for
        // one fixture, so the manager's misjudgements are seeded from the club and
        // the date rather than rolled fresh. A new matchday is a new judgement.
        let seed = selection_seed(
            team_id,
            &game.clock.current_date.format("%Y-%m-%d").to_string(),
        );
        let load = fixture_load_among(game, team_id, lookups);
        let identity = crate::manager_identity::ManagerIdentity::for_club(game, team);
        ai_select_starting_xi_by(
            &available_players,
            &formation,
            quality,
            seed,
            load,
            identity.rotation,
            identity.youth_trust,
        )
    };
    // Both select_starting_xi and ai_select_starting_xi return a slot-aligned XI
    // (entry i plays formation slot i), so the list index is the deployed slot.
    let slots = formation_slots(&formation);
    fill_from_the_treatment_room(&eligible, &slots, &mut starting_players);
    let used_ids: HashSet<String> = starting_players
        .iter()
        .map(|player| player.id.clone())
        .collect();
    let starting_xi = starting_players
        .into_iter()
        .enumerate()
        .map(|(slot_index, p)| convert_player(p, slots.get(slot_index)))
        .collect();

    let mut bench_domain: Vec<&domain::player::Player> = available_players
        .into_iter()
        .filter(|player| !used_ids.contains(&player.id))
        .collect();
    // Everyone fit and not starting is *available*; the match sheet names a bounded bench.
    crate::matchday_bench::rank_for_bench(&mut bench_domain);
    let bench = crate::matchday_bench::select_matchday_bench(
        &bench_domain,
        crate::matchday_bench::M12_MAX_BENCH,
    )
    .into_iter()
    .map(|p| convert_player(p, None))
    .collect();

    let team_data = TeamData {
        id: team_id.to_string(),
        name,
        formation,
        play_style,
        players: starting_xi,
        tactics,
    };

    (team_data, bench)
}

/// Least management quality the user's assistant picks a side with. Below it, the position-group
/// rotation thresholds are so lax that a tired eleven keeps playing, and the misjudgement of
/// who can deputise grows to a size no manager would put his name to.
const ASSISTANT_QUALITY_FLOOR: f64 = 0.6;

/// The slot-aligned eleven the user's assistant would send out at the next match: the club's best
/// fit side, with tired starters rested the way an AI club's manager would rest them.
///
/// Deterministic for a given game state: the only variation, the assistant's misjudgement of
/// who can deputise, is seeded from the club and the date. Returns nothing when fewer fit
/// players than the formation has slots are available, so a short side is never saved over a
/// manager's own (the kick-off fills it from the treatment room instead).
pub(crate) fn delegated_eleven(game: &Game, team_id: &str, assistant_rating: f64) -> Vec<String> {
    let Some(team) = game.teams.iter().find(|t| t.id == team_id) else {
        return Vec::new();
    };
    let club = crate::match_day_eligibility::club_players(&game.players, team_id);
    let available: Vec<&domain::player::Player> =
        crate::match_day_eligibility::eligible_among(&club)
            .into_iter()
            .filter(|p| p.can_play())
            .collect();
    let quality = management_quality_from_rating(assistant_rating.clamp(0.0, 100.0).round() as u8)
        .max(ASSISTANT_QUALITY_FLOOR);
    let seed = selection_seed(
        team_id,
        &game.clock.current_date.format("%Y-%m-%d").to_string(),
    );
    let load = fixture_load(game, team_id);
    let eleven = ai_select_starting_xi(&available, &team.formation, quality, seed, load);
    if eleven.len() < formation_slots(&team.formation).len().min(11) {
        return Vec::new();
    }
    eleven.into_iter().map(|p| p.id.clone()).collect()
}

/// Replace, in place, only the saved starters the pool policy benches (youth outside the
/// match-day pool, and players the club has left off its senior list). Injured seniors keep their slot: the kick-off side's one-match
/// replacement for them must not become the manager's saved lineup.
pub(crate) fn reconcile_user_starting_xi(game: &mut Game, team_id: &str) {
    if game.manager.team_id.as_deref() != Some(team_id) {
        return;
    }
    let eligible: HashSet<&str> =
        crate::match_day_eligibility::match_day_eligible_players(&game.players, team_id)
            .into_iter()
            .map(|p| p.id.as_str())
            .collect();
    let benched_youth: HashSet<String> = game
        .players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some(team_id)
                && p.squad_role != domain::player::SquadRole::Senior
                && !eligible.contains(p.id.as_str())
        })
        .map(|p| p.id.clone())
        .collect();
    let Some(saved) = game
        .teams
        .iter()
        .find(|t| t.id == team_id)
        .map(|t| t.starting_xi_ids.clone())
        .filter(|ids| ids.iter().any(|id| benched_youth.contains(id)))
    else {
        return;
    };

    let (side, _) = build_team_with_bench(game, team_id);
    let side_ids: Vec<String> = side.players.into_iter().map(|p| p.id).collect();
    let mut lineup = saved.clone();
    for (slot, id) in saved.iter().enumerate() {
        if !benched_youth.contains(id) {
            continue;
        }
        let replacement = side_ids
            .get(slot)
            .filter(|candidate| !lineup.contains(candidate))
            .or_else(|| {
                side_ids
                    .iter()
                    .find(|candidate| !lineup.contains(candidate))
            });
        if let Some(replacement) = replacement {
            lineup[slot] = replacement.clone();
        }
    }
    lineup.retain(|id| !benched_youth.contains(id));
    if let Some(team) = game.teams.iter_mut().find(|t| t.id == team_id) {
        team.starting_xi_ids = lineup;
    }
}

/// Puts a replacement in the slot of a player who is about to leave a club, in that club's saved
/// eleven.
///
/// A saved eleven is slot-aligned: entry `i` plays formation slot `i`. `Team::remove_player_references`
/// removes an id with `retain`, so a leaver in slot 3 used to shorten the eleven *and* move every
/// later starter up a slot: a midfielder inherited the full-back's shirt, and the eleven stayed
/// short until the next lineup run (the delegated assistant's, at best a day before a match).
/// Call this before the references are removed. The replacement is the best fit for the vacated
/// slot among healthy, match-day-eligible players outside the eleven, chosen the way the kick-off
/// fills a slot; with nobody to give it to the slot is left for `remove_player_references` to
/// drop, and the kick-off tops the eleven up from the treatment room as it always has.
pub(crate) fn refill_saved_eleven_slot(game: &mut Game, team_id: &str, leaving_player_id: &str) {
    let Some(replacement) = replacement_for_saved_slot(game, team_id, leaving_player_id) else {
        return;
    };
    if let Some(team) = game.teams.iter_mut().find(|team| team.id == team_id)
        && let Some(slot) = team
            .starting_xi_ids
            .iter()
            .position(|id| id == leaving_player_id)
    {
        team.starting_xi_ids[slot] = replacement;
    }
}

/// [`refill_saved_eleven_slot`] in every club whose saved eleven names a player who is leaving
/// them all: a retirement, a release, a loan out (his loan club's eleven names him too).
pub(crate) fn refill_saved_eleven_slot_of(game: &mut Game, leaving_player_id: &str) {
    let clubs: Vec<String> = game
        .teams
        .iter()
        .filter(|team| {
            team.starting_xi_ids
                .iter()
                .any(|id| id == leaving_player_id)
        })
        .map(|team| team.id.clone())
        .collect();
    for team_id in clubs {
        refill_saved_eleven_slot(game, &team_id, leaving_player_id);
    }
}

fn replacement_for_saved_slot(
    game: &Game,
    team_id: &str,
    leaving_player_id: &str,
) -> Option<String> {
    let team = game.teams.iter().find(|team| team.id == team_id)?;
    let slot_index = team
        .starting_xi_ids
        .iter()
        .position(|id| id == leaving_player_id)?;
    let slot = formation_slots(&team.formation).get(slot_index).cloned()?;
    let club = crate::match_day_eligibility::club_players(&game.players, team_id);
    best_fit_for_slot(
        crate::match_day_eligibility::eligible_among(&club)
            .into_iter()
            .filter(|player| {
                player.can_play()
                    && player.id != leaving_player_id
                    && !team.starting_xi_ids.contains(&player.id)
            }),
        &slot,
    )
    .map(|player| player.id.clone())
}

/// Make a short XI up to the number of slots the formation asks for, drawing on
/// players who are carrying an injury.
///
/// Selection proper only ever considers fit players, so this runs on what it
/// leaves behind: it can add nobody a manager would have picked anyway. It
/// exists because a side has to be put out. Handed a side with nobody in it the
/// engine indexes a player who is not there and brings the whole day down; and
/// handed a short one it never counts the missing men, since an absent position
/// group falls back to a fixed rating and absent roles borrow whoever is left.
/// So neither fielding nobody nor fielding four is a thing the simulation can
/// be trusted to punish. A club that cannot name eleven fit players plays its
/// walking wounded instead, least serious knock first.
///
/// A club with no registered players at all still comes back empty. That is a
/// broken save rather than an injury crisis, and papering over it here would
/// only hide it.
fn fill_from_the_treatment_room<'a>(
    eligible: &[&'a domain::player::Player],
    slots: &[DomainPosition],
    starting_players: &mut Vec<&'a domain::player::Player>,
) {
    let wanted = slots.len().min(11);
    if starting_players.len() >= wanted {
        return;
    }

    let mut used: HashSet<&str> = starting_players.iter().map(|p| p.id.as_str()).collect();
    let already_named = starting_players.len();
    for slot in slots.iter().take(wanted).skip(already_named) {
        let best = eligible
            .iter()
            .copied()
            .filter(|p| p.injury.is_some() && !used.contains(p.id.as_str()))
            .min_by(|left, right| {
                let days = |p: &domain::player::Player| {
                    p.injury.as_ref().map_or(0, |injury| injury.days_remaining)
                };
                days(left).cmp(&days(right)).then_with(|| {
                    effective_rating_for_assignment(right, slot)
                        .partial_cmp(&effective_rating_for_assignment(left, slot))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            });

        let Some(player) = best else {
            break; // The treatment room is empty too — field what we have.
        };
        used.insert(player.id.as_str());
        starting_players.push(player);
    }

    reseat_by_position(slots, starting_players);
}

/// Put a topped-up eleven back into the slots its players actually fit.
///
/// Selection filled the formation from the front with the fit players it had,
/// so the vacancies a top-up fills are whatever slots were left over at the
/// back — in a 4-4-2, up front. Appending there would play an injured keeper at
/// centre-forward with an outfielder in goal in his place. Who plays is already
/// decided; this only decides where, slot by slot, by the same condition-free
/// fit the AI's first-choice eleven is picked on.
fn reseat_by_position(
    slots: &[DomainPosition],
    starting_players: &mut Vec<&domain::player::Player>,
) {
    let mut unseated = std::mem::take(starting_players);
    for slot in slots.iter().take(unseated.len()) {
        let best = unseated
            .iter()
            .enumerate()
            .max_by(|(_, left), (_, right)| {
                compare_goalkeeper_fit(left, right, slot).then_with(|| {
                    positional_fit_for_assignment(left, slot)
                        .partial_cmp(&positional_fit_for_assignment(right, slot))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
            })
            .map(|(index, _)| index);
        if let Some(index) = best {
            starting_players.push(unseated.remove(index));
        }
    }
}

fn select_starting_xi<'a>(
    saved_xi_ids: &[String],
    available_players: &[&'a domain::player::Player],
    formation: &str,
) -> Vec<&'a domain::player::Player> {
    let players_by_id: HashMap<&str, &domain::player::Player> = available_players
        .iter()
        .map(|player| (player.id.as_str(), *player))
        .collect();

    // Count the distinct saved starters that are still available.
    let mut seen_saved = HashSet::new();
    let valid_saved = saved_xi_ids
        .iter()
        .filter(|id| players_by_id.contains_key(id.as_str()) && seen_saved.insert((*id).clone()))
        .count();

    // Too few of the saved XI remain valid — rebuild a fresh, slot-aligned XI.
    if valid_saved < 8 {
        return auto_select_starting_xi(available_players, formation);
    }

    let slots = formation_slots(formation);
    let slot_count = slots.len().min(11);
    let mut chosen: Vec<Option<&domain::player::Player>> = vec![None; slot_count];
    let mut used_ids: HashSet<String> = HashSet::new();

    // Pass 1: keep each available saved starter at the slot it was saved in, so
    // the result is indexed by slot (chosen[i] plays formation slot i).
    for (slot_index, chosen_slot) in chosen.iter_mut().enumerate() {
        if let Some(player) = saved_xi_ids
            .get(slot_index)
            .and_then(|id| players_by_id.get(id.as_str()))
            && used_ids.insert(player.id.clone())
        {
            *chosen_slot = Some(*player);
        }
    }

    // Pass 2: fill any slot vacated by an unavailable saved starter (e.g. an
    // injured goalkeeper) with the best-fit remaining player FOR THAT SLOT, so
    // the lineup never loses a position and stays slot-aligned.
    for (slot_index, chosen_slot) in chosen.iter_mut().enumerate() {
        if chosen_slot.is_some() {
            continue;
        }
        let best = best_fit_for_slot(
            available_players
                .iter()
                .copied()
                .filter(|player| !used_ids.contains(&player.id)),
            &slots[slot_index],
        );
        if let Some(player) = best {
            used_ids.insert(player.id.clone());
            *chosen_slot = Some(player);
        }
    }

    // If a slot could not be filled (fewer available players than slots), fall
    // back to a contiguous slot-aligned selection. flatten()ing a list with a
    // gap would shift later starters into earlier slots and break the caller's
    // index->slot mapping.
    if chosen.iter().any(Option::is_none) {
        return auto_select_starting_xi(available_players, formation);
    }

    chosen.into_iter().map(Option::unwrap).collect()
}

/// The candidate who fits `slot` best: for the goalkeeper slot a natural keeper first, then by
/// rating in the slot. The one ordering the kick-off, the AI's first pick and the refill of a
/// leaver's slot all fill a slot by.
fn best_fit_for_slot<'a>(
    candidates: impl Iterator<Item = &'a domain::player::Player>,
    slot: &DomainPosition,
) -> Option<&'a domain::player::Player> {
    candidates.max_by(|left, right| {
        compare_goalkeeper_fit(left, right, slot).then_with(|| {
            effective_rating_for_assignment(left, slot)
                .partial_cmp(&effective_rating_for_assignment(right, slot))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    })
}

/// A natural keeper covers the goalkeeper slot before outfield rating matters.
/// With no keeper available, retain the emergency outfielder fallback.
fn compare_goalkeeper_fit(
    left: &domain::player::Player,
    right: &domain::player::Player,
    slot: &DomainPosition,
) -> std::cmp::Ordering {
    let is_keeper = |player: &domain::player::Player| {
        *slot == DomainPosition::Goalkeeper && player.natural_position == DomainPosition::Goalkeeper
    };
    is_keeper(left).cmp(&is_keeper(right))
}

pub(crate) fn auto_select_starting_xi<'a>(
    available_players: &[&'a domain::player::Player],
    formation: &str,
) -> Vec<&'a domain::player::Player> {
    let slots = formation_slots(formation);
    let mut used_ids = HashSet::new();
    let mut starting_xi = Vec::with_capacity(11);

    for slot in slots.iter().take(11) {
        let best_player = best_fit_for_slot(
            available_players
                .iter()
                .copied()
                .filter(|player| !used_ids.contains(&player.id)),
            slot,
        );

        let Some(player) = best_player else {
            break;
        };

        used_ids.insert(player.id.clone());
        starting_xi.push(player);
    }

    starting_xi
}

/// Maps a club's reputation to a 0.0–1.0 management-quality score. Generated club
/// reputations span roughly 300 (lower divisions) to 900 (elite). Quality drives
/// how proactively the AI rotates for player freshness.
fn management_quality(reputation: u32) -> f64 {
    (((reputation as f64) - 300.0) / 600.0).clamp(0.0, 1.0)
}

/// Maps a manager's overall rating (≈30–95) to a 0.0–1.0 management-quality score.
fn management_quality_from_rating(rating: u8) -> f64 {
    ((f64::from(rating) - 30.0) / 65.0).clamp(0.0, 1.0)
}

/// Resolves the AI management quality for a team: the linked manager's rating when
/// one is hired (manager-specific skill), otherwise the club's reputation as a
/// proxy. Defaults to a mid value when the team can't be found.
fn team_management_quality(game: &Game, team: Option<&domain::team::Team>) -> f64 {
    let Some(team) = team else {
        return management_quality(500);
    };

    if let Some(manager_id) = &team.manager_id
        && let Some(manager) = game.managers.iter().find(|m| &m.id == manager_id)
    {
        return management_quality_from_rating(manager.rating());
    }

    management_quality(team.reputation)
}

/// Whether this club plays again soon after the match it is picking a side for.
///
/// This is what makes resting a merely tired player worth fielding a weaker one.
/// On a normal week the next match is seven days off and a tired first eleven
/// recovers by then; on a congested run it is three or four, and it does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FixtureLoad {
    Normal,
    Congested,
}

/// A club that plays again within this many days of a match is on a congested
/// run. Midweek to weekend is three or four days; weekend to weekend is seven.
///
/// Deliberately not training's congestion rule ("two fixtures in the coming
/// week"). That is counted the morning *after* a match, when the day's fixture
/// has already been played; asked at kick-off it would count today's match as
/// well, and every ordinary weekend-to-weekend season would read as congested.
const CONGESTED_WITHIN_DAYS: i64 = 4;

/// See [`FixtureLoad`]. Compares ISO dates as strings — they sort and match
/// correctly that way — so nothing is parsed per fixture: this runs twice for
/// every match in the world, and a populated world holds tens of thousands of
/// fixtures.
pub(crate) fn fixture_load(game: &Game, team_id: &str) -> FixtureLoad {
    load_of(
        fixtures_due_soon(game)
            .any(|fixture| fixture.home_team_id == team_id || fixture.away_team_id == team_id),
    )
}

/// [`fixture_load`] for a matchday that has already found the clubs with a match soon
/// (`lookups`); `None` asks the fixtures themselves.
pub(crate) fn fixture_load_among(
    game: &Game,
    team_id: &str,
    lookups: Option<&super::matchday_lookups::MatchdayLookups>,
) -> FixtureLoad {
    match lookups {
        Some(lookups) => load_of(lookups.is_congested(team_id)),
        None => fixture_load(game, team_id),
    }
}

fn load_of(plays_again_soon: bool) -> FixtureLoad {
    if plays_again_soon {
        FixtureLoad::Congested
    } else {
        FixtureLoad::Normal
    }
}

/// Every club that plays again within [`CONGESTED_WITHIN_DAYS`], found in one pass over the
/// world's fixtures. A matchday asks the question of two clubs per match, and a populated world
/// holds tens of thousands of fixtures, so it asks once and reads the answer; it asks again when
/// a match it applied added fixtures (a knockout round's successor).
pub(crate) fn clubs_with_a_match_soon(game: &Game) -> HashSet<String> {
    fixtures_due_soon(game)
        .flat_map(|fixture| [&fixture.home_team_id, &fixture.away_team_id])
        .cloned()
        .collect()
}

/// The scheduled fixtures in the next [`CONGESTED_WITHIN_DAYS`] days, in the competitions being played.
fn fixtures_due_soon(game: &Game) -> impl Iterator<Item = &domain::league::Fixture> {
    use domain::league::FixtureStatus;

    let today = game.clock.current_date;
    let soon: Vec<String> = (1..=CONGESTED_WITHIN_DAYS)
        .map(|days| {
            (today + chrono::Duration::days(days))
                .format("%Y-%m-%d")
                .to_string()
        })
        .collect();
    let (first_day, last_day) = (soon[0].clone(), soon[soon.len() - 1].clone());
    // Both collections, not the usual "competitions, else the legacy slot". A
    // side is picked *during* simulation, and `simulate_competition_day_with_capture`
    // moves the competition being played out of `game.competitions` into
    // `game.league` for the length of it, leaving an empty default behind. Reading
    // `competitions` alone would miss that competition's own next round — a
    // league's midweek fixture — which is the commonest congested run there is.
    // Outside simulation the legacy slot mirrors one of the competitions, and a
    // fixture seen twice cannot change an `any`.
    //
    // Only competitions in the active scope count: a dormant one is resolved by a
    // scoreline-only model that charges nobody any condition, so its next round
    // is no reason to rest a player for this one.
    game.competitions
        .iter()
        .chain(game.league.iter())
        .filter(|competition| game.competition_in_active_scope(competition))
        .flat_map(|competition| competition.fixtures.iter())
        // The window test comes first and costs two string comparisons.
        .filter(move |fixture| fixture.date >= first_day && fixture.date <= last_day)
        .filter(move |fixture| soon.contains(&fixture.date))
        .filter(|fixture| fixture.status == FixtureStatus::Scheduled)
}

/// One club's judgement for one matchday. Derived rather than rolled, so asking
/// for the same fixture's lineup twice gives the same answer — the builder runs
/// on both match paths and must not name a different side each time.
fn selection_seed(team_id: &str, date: &str) -> u64 {
    stable_hash(date.as_bytes(), stable_hash(team_id.as_bytes(), 0))
}

/// How wrong this manager is about this player today, as −1.0 ..= 1.0.
fn judgement_noise(seed: u64, player_id: &str) -> f64 {
    unit_interval(stable_hash(player_id.as_bytes(), seed)) * 2.0 - 1.0
}

/// The eleven a club would pick if nobody were tired: the players who make the side best as a whole
/// (the greatest total positional fit over the formation's slots, a natural keeper in goal),
/// returned in slot order.
///
/// Step one of the AI's team selection, and also what AI training reads to judge how fresh its
/// first eleven is — the two must agree on who that eleven is, or the controller steers on players
/// who never start (a spare keeper, most often). It is also, to within rounding, the side the squad
/// model (`squad_intelligence`) values a signing by: both solve the one assignment
/// ([`crate::squad_intelligence::assignment`]) with the same rule for a keeper in goal. They are
/// not the same function: the model rates a player by his stored `ovr` less the slot's penalty and
/// plans on injuries, this reads the raw positional fit of the players who are fit today, and
/// rotation is applied afterwards. `lineup_gap` measures what is left (0.15-0.33 starters a club).
///
/// This used to walk the slots in order and take the best remaining fit for each, which spends a
/// player on whichever slot is reached first: a striker rated 88 who also fits left back better
/// than the left back does played at left back and left the forward line to a reserve. Across the
/// gate world the walk left about one rating point per slot on the table (P4 audit).
///
/// Ties break on id so the answer does not depend on the order the squad happens to be stored in.
/// A squad too short for the formation is named in slot order, as before: which slots go unfilled
/// is then the kick-off's business, not an optimisation.
pub(crate) fn first_choice_eleven<'a>(
    available_players: &[&'a domain::player::Player],
    formation: &str,
) -> Vec<&'a domain::player::Player> {
    let slots = formation_slots(formation);
    let slots = &slots[..slots.len().min(11)];
    if available_players.len() < slots.len() {
        return slot_walk_eleven(available_players, slots);
    }

    let mut candidates: Vec<&'a domain::player::Player> = available_players.to_vec();
    candidates.sort_by(|left, right| left.id.cmp(&right.id));
    let columns = candidates.len();
    let mut cost = vec![0i64; slots.len() * columns];
    for (row, slot) in slots.iter().enumerate() {
        let in_goal = *slot == DomainPosition::Goalkeeper;
        for (column, player) in candidates.iter().enumerate() {
            let natural_keeper = player.natural_position == DomainPosition::Goalkeeper;
            let fit = positional_fit_for_assignment(player, slot) as f32;
            cost[row * columns + column] = assignment::slot_cost(
                assignment::level_in_slot(fit, natural_keeper, in_goal),
                natural_keeper,
                in_goal,
            );
        }
    }
    let mut solver = assignment::Solver::default();
    solver.solve(&cost, slots.len(), columns);
    solver
        .result
        .iter()
        .map(|&column| candidates[column])
        .collect()
}

/// The slot-order walk: for each slot in turn, the best condition-free fit not already chosen.
/// What a squad with fewer players than slots is named by.
pub(crate) fn slot_walk_eleven<'a>(
    available_players: &[&'a domain::player::Player],
    slots: &[DomainPosition],
) -> Vec<&'a domain::player::Player> {
    let mut chosen: Vec<&'a domain::player::Player> = Vec::with_capacity(11);
    for slot in slots {
        let best = available_players
            .iter()
            .copied()
            .filter(|player| !chosen.iter().any(|picked| picked.id == player.id))
            .max_by(|left, right| {
                compare_goalkeeper_fit(left, right, slot).then_with(|| {
                    positional_fit_for_assignment(left, slot)
                        .partial_cmp(&positional_fit_for_assignment(right, slot))
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| right.id.cmp(&left.id))
                })
            });
        let Some(player) = best else {
            break;
        };
        chosen.push(player);
    }
    chosen
}

/// Reputation-aware AI lineup selection.
///
/// Step 1 picks the first-choice XI purely on condition-free positional fit, so a
/// club always fields its best players when fresh. Step 2 rests the tired ones.
///
/// What management quality buys is **judgement, not willingness**. A weak manager
/// notices fatigue later (`rest_threshold`) and is a worse judge of who can
/// deputise (`misjudgement`) — but every manager wants to win, so none of them
/// deliberately sends out a player who cannot run. Two rules keep that honest:
///
/// - The quality drop a manager will accept in order to rest someone is bounded
///   below. It used to be `12 × quality`, which handed the worst manager a
///   tolerance of exactly zero: since step 1 has already taken the best player
///   for the slot, no remaining deputy can match them, so rotation was
///   arithmetically impossible however exhausted the XI became. That was not a
///   gradient, it was self-harm.
/// - Below `EXHAUSTED` there is no gradient at all. A player that spent is
///   visibly unfit to start and comes out for anyone adequate.
///
/// Where judgement does bite is *which* deputy gets the shirt: the adequacy gate
/// is applied to a player's real standard, so no manager talks themselves into
/// fielding someone hopeless, but the choice between adequate options is made on
/// what the manager believes, which a poor one gets wrong.
fn ai_select_starting_xi<'a>(
    available_players: &[&'a domain::player::Player],
    formation: &str,
    quality: f64,
    seed: u64,
    load: FixtureLoad,
) -> Vec<&'a domain::player::Player> {
    ai_select_starting_xi_by(
        available_players,
        formation,
        quality,
        seed,
        load,
        crate::manager_identity::ManagerIdentity::NEUTRAL.rotation,
        crate::manager_identity::ManagerIdentity::NEUTRAL.youth_trust,
    )
}

/// How far a manager's disposition to rotate moves the condition below which he rests a starter,
/// in condition points either side of the neutral manager's. Wide enough that a manager who
/// rotates readily rests a player a rarely-rotating one rides, narrow enough that management
/// quality, which sets the base, still orders managers. Congestion moves every manager's threshold
/// to the same high band, so there it counts for half as much.
const ROTATION_DISPOSITION_RANGE: f64 = 8.0;

/// The most, in rating points, a manager's trust in youth moves his choice of deputy when he rests
/// a starter: a trusting manager gives the shirt to the adequate youngster a sceptic would not.
/// Smaller than the tolerance for a drop in quality (6 to 12 points), so trust only chooses among
/// deputies who are already adequate; it never fields one who is not.
const YOUTH_DEPUTY_LEAN: f64 = 5.0;

/// And meaningfully fresher than the starter it would replace, in condition points.
const MIN_FRESHNESS_GAIN: i16 = 10;

/// The fresh player a manager gives a tired `starter`'s `slot` to, if any: from the players not
/// already in the side, of the starter's own position group (so load management never skews the
/// formation's distribution, e.g. a fifth midfielder in place of a defender, which would leave the
/// eleven a man short), at least `floor` fit and meaningfully fresher than the starter, and
/// adequate. `bar` is (the condition a deputy must have, the drop in quality accepted).
///
/// Adequacy is measured against what the deputy can actually do: a manager may misjudge which of
/// two capable players is better, none of them mistakes a reserve for a first choice. The choice
/// between the adequate options is the manager's `read` of them.
fn fresh_deputy<'a>(
    available_players: &[&'a domain::player::Player],
    used_ids: &HashSet<String>,
    starter: &domain::player::Player,
    slot: &DomainPosition,
    bar: (f64, f64),
    read: &dyn Fn(&domain::player::Player) -> f64,
) -> Option<&'a domain::player::Player> {
    let (floor, tolerance) = bar;
    let starter_fit = positional_fit_for_assignment(starter, slot);
    let starter_group = starter.position.to_group_position();
    available_players
        .iter()
        .copied()
        .filter(|player| !used_ids.contains(&player.id))
        .filter(|player| player.position.to_group_position() == starter_group)
        .filter(|player| f64::from(player.condition) >= floor)
        .filter(|player| {
            i16::from(player.condition) - i16::from(starter.condition) >= MIN_FRESHNESS_GAIN
        })
        .filter(|player| positional_fit_for_assignment(player, slot) >= starter_fit - tolerance)
        .max_by(|left, right| {
            read(left)
                .partial_cmp(&read(right))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

/// How much of a prospect a player is, from 0 to 1: ten points of room to grow is all of one.
fn prospect_share(player: &domain::player::Player) -> f64 {
    (f64::from(player.potential.saturating_sub(player.ovr)) / 10.0).clamp(0.0, 1.0)
}

/// [`ai_select_starting_xi`] for a manager with a disposition to rotate (`rotation`, 0 to 1, 0.5
/// being the neutral manager) and a trust in youth (`youth_trust`, the same scale). Rotation
/// moves when he notices fatigue; it never moves whether he rests a player who can barely run,
/// which is the floor the quality gradient stands on. Trust moves who he gives the shirt to
/// among the deputies who are adequate, and nothing else: the first eleven is the best side.
fn ai_select_starting_xi_by<'a>(
    available_players: &[&'a domain::player::Player],
    formation: &str,
    quality: f64,
    seed: u64,
    load: FixtureLoad,
    rotation: f64,
    youth_trust: f64,
) -> Vec<&'a domain::player::Player> {
    /// A rotation candidate must be at least this fresh to be worth considering.
    const FRESH_FLOOR: f64 = 60.0;
    /// Below this a player is not fit to start, whatever their manager makes of
    /// the alternatives. This is the floor the quality gradient stands on.
    const EXHAUSTED: f64 = 45.0;
    /// Quality drop a manager will accept to rest someone, worst and best. Never
    /// zero: a manager who will accept no drop can never rotate at all.
    const MIN_FIT_TOLERANCE: f64 = 6.0;
    const MAX_FIT_TOLERANCE: f64 = 12.0;
    /// On a congested run every manager rests earlier, and accepts a little more
    /// of a drop to do it — a tired first eleven asked to play twice in four days
    /// arrives spent at the second match however good it is. Manager quality
    /// still shades both: a better one rests sooner. See [`FixtureLoad`].
    const CONGESTED_REST_THRESHOLD: f64 = 90.0;
    const CONGESTED_REST_BY_QUALITY: f64 = 10.0;
    const CONGESTED_MIN_FIT_TOLERANCE: f64 = 10.0;
    /// And what any of them will accept to get an exhausted player off the pitch.
    const EXHAUSTED_FIT_TOLERANCE: f64 = 20.0;
    /// Below this a starter is at real risk of injury, not merely of a poor game: the match engine's
    /// injury rate climbs with spent condition. A manager then accepts a deputy who is not fresh
    /// either (`EXHAUSTED` or better, not `FRESH_FLOOR`) and a bigger drop in quality to avoid it.
    const INJURY_RISK_CONDITION: f64 = 40.0;
    const INJURY_RISK_FIT_TOLERANCE: f64 = 30.0;
    /// Extra quality drop accepted per point of condition below the manager's rest threshold.
    const TIREDNESS_TOLERANCE_PER_POINT: f64 = 0.4;
    /// How far the worst manager can misread a player's standard, either way.
    const MAX_MISJUDGEMENT: f64 = 9.0;

    let slots = formation_slots(formation);

    // Step 1: first-choice XI by condition-free positional fit.
    // (slot index, chosen player) so the rotation step can re-evaluate per slot.
    let mut selected: Vec<(usize, &'a domain::player::Player)> =
        first_choice_eleven(available_players, formation)
            .into_iter()
            .enumerate()
            .collect();
    let mut used_ids: HashSet<String> = selected
        .iter()
        .map(|(_, player)| player.id.clone())
        .collect();

    // Step 2: load management.
    let disposition = (rotation - 0.5) * 2.0 * ROTATION_DISPOSITION_RANGE;
    let (unclamped_threshold, min_tolerance) = match load {
        // 50 (poor) .. 75 (elite); tolerance 6 .. 12.
        FixtureLoad::Normal => (50.0 + 25.0 * quality + disposition, MIN_FIT_TOLERANCE),
        // 90 (poor) .. 100 (elite); tolerance 10 .. 12.
        FixtureLoad::Congested => (
            CONGESTED_REST_THRESHOLD + CONGESTED_REST_BY_QUALITY * quality + disposition / 2.0,
            CONGESTED_MIN_FIT_TOLERANCE,
        ),
    };
    // Temperament moves when a manager notices fatigue, never past the point where a player is not
    // fit to start: the threshold stays at `EXHAUSTED` or above, as the worst manager's did before
    // dispositions existed (a quality-0, rarely-rotating one would otherwise sit at 42).
    let rest_threshold = unclamped_threshold.max(EXHAUSTED);
    let fit_tolerance = min_tolerance + (MAX_FIT_TOLERANCE - min_tolerance) * quality;
    let misjudgement = MAX_MISJUDGEMENT * (1.0 - quality); // 9 (poor) .. 0 (elite)

    // What the manager believes a player is worth in this slot, which is the
    // truth only for the very best of them. Stable per player per matchday, so a
    // manager holds one opinion for the whole team sheet rather than a fresh one
    // per comparison.
    let perceived_fit = |player: &domain::player::Player, slot: &DomainPosition| {
        positional_fit_for_assignment(player, slot)
            + judgement_noise(seed, &player.id) * misjudgement
    };

    for entry in selected.iter_mut() {
        let slot = &slots[entry.0];
        let starter = entry.1;

        let condition = f64::from(starter.condition);
        if condition >= rest_threshold {
            continue; // Fresh enough — no reason to rotate.
        }
        // A spent player comes out for anyone adequate; a tired one for someone the
        // closer to his own standard the less tired he is. The tolerance grows with every
        // point of condition under the manager's own threshold, up to the exhausted
        // player's: a flat figure here started 1-4 % of AI players under half fit, because
        // a star at 48 % has no fresh deputy within nine points of him (F5.0 §8).
        let at_risk_of_injury = condition < INJURY_RISK_CONDITION;
        let deputy_floor = if at_risk_of_injury {
            EXHAUSTED
        } else {
            FRESH_FLOOR
        };
        let tolerance = if at_risk_of_injury {
            INJURY_RISK_FIT_TOLERANCE
        } else if condition < EXHAUSTED {
            EXHAUSTED_FIT_TOLERANCE
        } else {
            (fit_tolerance + TIREDNESS_TOLERANCE_PER_POINT * (rest_threshold - condition))
                .min(EXHAUSTED_FIT_TOLERANCE)
        };

        // A manager who trusts youth reads a prospect a little higher than the sceptic does.
        let read = |player: &domain::player::Player| {
            perceived_fit(player, slot)
                + (youth_trust - 0.5) * 2.0 * YOUTH_DEPUTY_LEAN * prospect_share(player)
        };
        let fresh_alternative = fresh_deputy(
            available_players,
            &used_ids,
            starter,
            slot,
            (deputy_floor, tolerance),
            &read,
        );

        if let Some(fresh) = fresh_alternative {
            used_ids.remove(&starter.id);
            used_ids.insert(fresh.id.clone());
            entry.1 = fresh;
        }
    }

    selected.into_iter().map(|(_, player)| player).collect()
}

pub(crate) fn domain_to_engine_role(role: &domain::team::PlayerRole) -> EnginePlayerRole {
    match role {
        domain::team::PlayerRole::Standard => EnginePlayerRole::Standard,
        domain::team::PlayerRole::BallPlayingKeeper => EnginePlayerRole::BallPlayingKeeper,
        domain::team::PlayerRole::SweeperKeeper => EnginePlayerRole::SweeperKeeper,
        domain::team::PlayerRole::Stopper => EnginePlayerRole::Stopper,
        domain::team::PlayerRole::CoverCB => EnginePlayerRole::CoverCB,
        domain::team::PlayerRole::BallPlayingCB => EnginePlayerRole::BallPlayingCB,
        domain::team::PlayerRole::AttackingFB => EnginePlayerRole::AttackingFB,
        domain::team::PlayerRole::DefensiveFB => EnginePlayerRole::DefensiveFB,
        domain::team::PlayerRole::InvertedFB => EnginePlayerRole::InvertedFB,
        domain::team::PlayerRole::WingBack => EnginePlayerRole::WingBack,
        domain::team::PlayerRole::AnchorMan => EnginePlayerRole::AnchorMan,
        domain::team::PlayerRole::BallWinner => EnginePlayerRole::BallWinner,
        domain::team::PlayerRole::DeepLyingPlaymaker => EnginePlayerRole::DeepLyingPlaymaker,
        domain::team::PlayerRole::BoxToBox => EnginePlayerRole::BoxToBox,
        domain::team::PlayerRole::Carrilero => EnginePlayerRole::Carrilero,
        domain::team::PlayerRole::Mezzala => EnginePlayerRole::Mezzala,
        domain::team::PlayerRole::AdvancedPlaymaker => EnginePlayerRole::AdvancedPlaymaker,
        domain::team::PlayerRole::ShadowStriker => EnginePlayerRole::ShadowStriker,
        domain::team::PlayerRole::WideForward => EnginePlayerRole::WideForward,
        domain::team::PlayerRole::InsideForward => EnginePlayerRole::InsideForward,
        domain::team::PlayerRole::InvertedWinger => EnginePlayerRole::InvertedWinger,
        domain::team::PlayerRole::Poacher => EnginePlayerRole::Poacher,
        domain::team::PlayerRole::TargetMan => EnginePlayerRole::TargetMan,
        domain::team::PlayerRole::DeepLyingForward => EnginePlayerRole::DeepLyingForward,
        domain::team::PlayerRole::False9 => EnginePlayerRole::False9,
        domain::team::PlayerRole::PressingForward => EnginePlayerRole::PressingForward,
        domain::team::PlayerRole::CompleteForward => EnginePlayerRole::CompleteForward,
    }
}

pub(crate) fn domain_to_engine_tactics(t: &domain::team::TacticsPhaseSettings) -> TacticsConfig {
    TacticsConfig {
        pressing_intensity: match t.pressing_intensity {
            domain::team::PressingIntensity::Passive => PressingIntensity::Passive,
            domain::team::PressingIntensity::Medium => PressingIntensity::Medium,
            domain::team::PressingIntensity::Aggressive => PressingIntensity::Aggressive,
        },
        defensive_line: match t.defensive_line {
            domain::team::DefensiveLine::VeryLow => DefensiveLine::VeryLow,
            domain::team::DefensiveLine::Low => DefensiveLine::Low,
            domain::team::DefensiveLine::Medium => DefensiveLine::Medium,
            domain::team::DefensiveLine::High => DefensiveLine::High,
        },
        width: match t.width {
            domain::team::PitchWidth::Narrow => TacticsPitchWidth::Narrow,
            domain::team::PitchWidth::Normal => TacticsPitchWidth::Normal,
            domain::team::PitchWidth::Wide => TacticsPitchWidth::Wide,
        },
        build_up_style: match t.build_up_style {
            domain::team::BuildUpStyle::Short => TacticsBuildUpStyle::Short,
            domain::team::BuildUpStyle::Mixed => TacticsBuildUpStyle::Mixed,
            domain::team::BuildUpStyle::Long => TacticsBuildUpStyle::Long,
        },
        marking_style: match t.marking_style {
            domain::team::MarkingStyle::Zonal => MarkingStyle::Zonal,
            domain::team::MarkingStyle::Mixed => MarkingStyle::Mixed,
            domain::team::MarkingStyle::ManToMan => MarkingStyle::ManToMan,
        },
        tempo: match t.tempo {
            domain::team::Tempo::Patient => Tempo::Patient,
            domain::team::Tempo::Direct => Tempo::Direct,
        },
        defensive_shape: match t.defensive_shape {
            domain::team::DefensiveShape::Stretched => DefensiveShape::Stretched,
            domain::team::DefensiveShape::Normal => DefensiveShape::Normal,
            domain::team::DefensiveShape::Compact => DefensiveShape::Compact,
        },
        counter_press_duration: match t.counter_press_duration {
            domain::team::CounterPressDuration::None => CounterPressDuration::None,
            domain::team::CounterPressDuration::Short => CounterPressDuration::Short,
            domain::team::CounterPressDuration::Long => CounterPressDuration::Long,
        },
        break_speed: match t.break_speed {
            domain::team::BreakSpeed::Slow => BreakSpeed::Slow,
            domain::team::BreakSpeed::Medium => BreakSpeed::Medium,
            domain::team::BreakSpeed::Fast => BreakSpeed::Fast,
        },
    }
}

fn to_engine_player(
    p: &domain::player::Player,
    role: EnginePlayerRole,
    deployed: Option<&DomainPosition>,
) -> PlayerData {
    // Fall back to the player's natural position (not `p.position`, which on
    // legacy saves can still hold a stale coarse bucket written by the old
    // set_formation stat-ranking).
    let group = deployed
        .cloned()
        .unwrap_or_else(|| p.natural_position.clone())
        .to_group_position();
    let pos = match group {
        DomainPosition::Goalkeeper => Position::Goalkeeper,
        DomainPosition::Defender => Position::Defender,
        DomainPosition::Midfielder => Position::Midfielder,
        DomainPosition::Forward => Position::Forward,
        _ => Position::Midfielder,
    };

    PlayerData {
        id: p.id.clone(),
        name: p.match_name.clone(),
        position: pos,
        ovr: p.ovr,
        condition: p.condition,
        fitness: p.fitness,
        pace: p.attributes.pace,
        stamina: p.attributes.stamina,
        strength: p.attributes.strength,
        agility: p.attributes.agility,
        passing: p.attributes.passing,
        shooting: p.attributes.shooting,
        tackling: p.attributes.tackling,
        dribbling: p.attributes.dribbling,
        defending: p.attributes.defending,
        positioning: p.attributes.positioning,
        vision: p.attributes.vision,
        decisions: p.attributes.decisions,
        composure: p.attributes.composure,
        aggression: p.attributes.aggression,
        teamwork: p.attributes.teamwork,
        leadership: p.attributes.leadership,
        handling: p.attributes.handling,
        reflexes: p.attributes.reflexes,
        aerial: p.attributes.aerial,
        traits: p.traits.iter().map(|t| format!("{:?}", t)).collect(),
        role,
        mindset: 0,
    }
}

/// Auto-select set-piece takers from a set of player IDs.
/// Returns (captain_id, penalty_taker_id, free_kick_taker_id, corner_taker_id).
pub fn auto_select_set_pieces(
    game: &Game,
    player_ids: &[String],
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let players: Vec<&domain::player::Player> = player_ids
        .iter()
        .filter_map(|id| game.players.iter().find(|p| &p.id == id))
        .collect();
    set_piece_takers_among(&players)
}

/// The set-piece takers among `players`, who are the eleven on the pitch.
pub(crate) fn set_piece_takers_among(
    players: &[&domain::player::Player],
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    if players.is_empty() {
        return (None, None, None, None);
    }

    // Captain: highest leadership + teamwork
    let captain = players
        .iter()
        .max_by_key(|p| (p.attributes.leadership as u16) + (p.attributes.teamwork as u16))
        .map(|p| p.id.clone());

    // Penalty taker: highest shooting + composure (exclude GK)
    let penalty = players
        .iter()
        .filter(|p| p.position != DomainPosition::Goalkeeper)
        .max_by_key(|p| (p.attributes.shooting as u16) + (p.attributes.composure as u16))
        .map(|p| p.id.clone());

    // Free kick taker: highest passing + vision + shooting (exclude GK)
    let free_kick = players
        .iter()
        .filter(|p| p.position != DomainPosition::Goalkeeper)
        .max_by_key(|p| {
            (p.attributes.passing as u16)
                + (p.attributes.vision as u16)
                + (p.attributes.shooting as u16) / 2
        })
        .map(|p| p.id.clone());

    // Corner taker: highest passing + vision (exclude GK, prefer different from FK)
    let corner = players
        .iter()
        .filter(|p| p.position != DomainPosition::Goalkeeper)
        .max_by_key(|p| {
            let base = (p.attributes.passing as u16) + (p.attributes.vision as u16);
            // Small penalty if same as free kick taker to encourage variety
            if free_kick.as_ref() == Some(&p.id) {
                base.saturating_sub(5)
            } else {
                base
            }
        })
        .map(|p| p.id.clone());

    (captain, penalty, free_kick, corner)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) mod match_day_pool_tests {
    use super::tests::{attrs, club_whose_only_keeper_is_injured, mk, mk_pos};
    use super::*;
    use domain::player::Position as DomainPos;
    pub(crate) fn match_day_game(is_user: bool, seniors: usize, youth: usize) -> Game {
        use domain::player::SquadRole;
        let mut game = club_whose_only_keeper_is_injured(is_user);
        game.players.clear();
        for i in 0..seniors {
            let position = if i == 0 {
                DomainPos::Goalkeeper
            } else {
                DomainPos::CenterBack
            };
            let mut player = mk_pos(&format!("senior-{i:02}"), position, 60, 100);
            player.team_id = Some("club".into());
            game.players.push(player);
        }
        for i in 0..youth {
            let mut player = mk(&format!("youth-{i:02}"), 80 + i as u8, 100);
            player.team_id = Some("club".into());
            player.squad_role = SquadRole::Youth;
            game.players.push(player);
        }
        game
    }

    fn match_day_ids(game: &Game) -> HashSet<String> {
        let (team, bench) = build_team_with_bench(game, "club");
        team.players
            .into_iter()
            .chain(bench)
            .map(|p| p.id)
            .collect()
    }

    /// Given enough healthy seniors, when either manager builds a match-day squad,
    /// then youth are excluded and all seniors remain eligible, even above eighteen.
    #[test]
    fn a_full_senior_match_day_pool_excludes_youth_for_ai_and_user() {
        for is_user in [false, true] {
            for seniors in [18, 22] {
                let game = match_day_game(is_user, seniors, 4);
                let ids = match_day_ids(&game);
                assert_eq!(ids.len(), seniors);
                assert!(ids.iter().all(|id| id.starts_with("senior-")));
            }
        }
    }

    /// Given seventeen healthy seniors and several youth, when either manager builds
    /// the squad, then only the strongest youth tops it up to eighteen.
    #[test]
    fn one_youth_tops_up_seventeen_seniors_for_ai_and_user() {
        for is_user in [false, true] {
            let game = match_day_game(is_user, 17, 4);
            let ids = match_day_ids(&game);
            assert_eq!(ids.len(), 18);
            assert!(ids.contains("youth-03"));
            assert_eq!(ids.iter().filter(|id| id.starts_with("youth-")).count(), 1);
        }
    }

    /// Given seventeen healthy seniors and strong unregistered players, when either manager
    /// builds a match-day squad, then no unregistered player starts or sits on the bench, even
    /// though the club is a player short and would call up an academy player.
    #[test]
    fn an_unregistered_player_never_starts_or_sits_on_the_bench() {
        use domain::player::SquadRole;
        for is_user in [false, true] {
            let mut game = match_day_game(is_user, 17, 0);
            for i in 0..4 {
                let mut left_off = mk(&format!("left-off-{i:02}"), 95, 100);
                left_off.team_id = Some("club".into());
                left_off.squad_role = SquadRole::Unregistered;
                game.players.push(left_off);
            }
            let ids = match_day_ids(&game);
            assert!(ids.iter().all(|id| !id.starts_with("left-off-")), "{ids:?}");
            assert_eq!(ids.len(), 17);
        }
    }

    /// Given the manager's saved eleven names a player the club has since left off its list
    /// When the lineup is reconciled before the match
    /// Then he is replaced by a registered player and does not stay in the saved eleven.
    #[test]
    fn a_saved_eleven_loses_a_player_who_is_no_longer_registered() {
        use domain::player::SquadRole;
        let mut game = match_day_game(true, 18, 0);
        let team_id = "club";
        let eleven: Vec<String> = (0..11).map(|i| format!("senior-{i:02}")).collect();
        let team = game.teams.iter_mut().find(|t| t.id == team_id).unwrap();
        team.starting_xi_ids = eleven;
        game.players
            .iter_mut()
            .find(|p| p.id == "senior-05")
            .unwrap()
            .squad_role = SquadRole::Unregistered;

        reconcile_user_starting_xi(&mut game, team_id);

        let saved = &game
            .teams
            .iter()
            .find(|t| t.id == team_id)
            .unwrap()
            .starting_xi_ids;
        assert!(!saved.contains(&"senior-05".to_string()), "{saved:?}");
        assert_eq!(saved.len(), 11);
    }

    /// Given injured seniors and youth and a player from another club, when either
    /// manager builds the squad, then only this club's healthy players fill the gap.
    #[test]
    fn injuries_and_other_clubs_do_not_count_towards_the_healthy_pool() {
        use domain::player::Injury;
        for is_user in [false, true] {
            let mut game = match_day_game(is_user, 18, 5);
            for id in ["senior-16", "senior-17", "youth-04"] {
                game.players.iter_mut().find(|p| p.id == id).unwrap().injury = Some(Injury {
                    name: "common.injuries.calfStrain".into(),
                    days_remaining: 3,
                });
            }
            game.players
                .iter_mut()
                .find(|p| p.id == "youth-03")
                .unwrap()
                .team_id = Some("other".into());
            let ids = match_day_ids(&game);
            assert_eq!(ids.len(), 18);
            assert!(ids.contains("youth-02") && ids.contains("youth-01"));
            assert!(!ids.contains("youth-00"));
            for id in ["senior-16", "senior-17", "youth-04", "youth-03"] {
                assert!(!ids.contains(id));
            }
        }
    }

    /// Given a saved XI containing a youth player and eighteen healthy seniors, when
    /// the user builds the squad, then the saved XI cannot bypass the senior pool.
    #[test]
    fn a_saved_youth_starter_cannot_bypass_a_full_senior_pool() {
        let mut game = match_day_game(true, 18, 1);
        game.teams[0].starting_xi_ids = (0..10)
            .map(|i| format!("senior-{i:02}"))
            .chain(std::iter::once("youth-00".into()))
            .collect();
        game.league = Some(domain::league::League {
            fixtures: vec![domain::league::Fixture {
                home_team_id: "club".into(),
                away_team_id: "club".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        // The public kickoff preparation must reconcile what the next save stores.
        crate::live_match_manager::prepare_kick_off(&mut game, 0, None);
        let (team, bench) = build_team_with_bench(&game, "club");
        let starters: Vec<String> = team.players.iter().map(|p| p.id.clone()).collect();
        assert_eq!(starters.len(), 11);
        assert_eq!(starters.iter().collect::<HashSet<_>>().len(), 11);
        assert_eq!(
            &starters[..10],
            &(0..10)
                .map(|i| format!("senior-{i:02}"))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            starters[10], "senior-17",
            "the best remaining senior replaces the youth in his slot"
        );
        assert!(
            !starters
                .iter()
                .chain(bench.iter().map(|p| &p.id))
                .any(|id| id == "youth-00")
        );
        let loaded: Game = serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();
        assert_eq!(loaded.teams[0].starting_xi_ids, starters);
    }

    /// Given an AI club that signs free agents at kick-off, When the kick-off is prepared with
    /// the matchday's lookups, Then the same players are signed as without them and the lookups
    /// find the club's new players afterwards.
    #[test]
    fn a_kick_off_prepared_with_lookups_signs_as_without_and_the_lookups_follow() {
        use crate::turn::matchday_lookups::MatchdayLookups;
        let mut game = match_day_game(false, 18, 0);
        // One keeper short, and no midfielders or forwards at all.
        for (index, position) in [
            DomainPos::Goalkeeper,
            DomainPos::CentralMidfielder,
            DomainPos::CentralMidfielder,
            DomainPos::CentralMidfielder,
            DomainPos::CentralMidfielder,
            DomainPos::Striker,
            DomainPos::Striker,
        ]
        .into_iter()
        .enumerate()
        {
            let mut agent = mk_pos(&format!("agent-{index}"), position, 60, 100);
            agent.team_id = None;
            game.players.push(agent);
        }
        game.league = Some(domain::league::League {
            fixtures: vec![domain::league::Fixture {
                home_team_id: "club".into(),
                away_team_id: "ghost".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut without = game.clone();
        let mut with = game;
        let mut lookups = MatchdayLookups::of(&with);

        crate::live_match_manager::prepare_kick_off(&mut without, 0, None);
        crate::live_match_manager::prepare_kick_off(&mut with, 0, Some(&mut lookups));

        let teams = |game: &Game| -> Vec<Option<String>> {
            game.players.iter().map(|p| p.team_id.clone()).collect()
        };
        assert_eq!(teams(&with), teams(&without));
        assert!(
            teams(&with)
                .iter()
                .filter(|t| t.as_deref() == Some("club"))
                .count()
                > 18,
            "the club signed nobody, so this proves nothing"
        );
        assert_eq!(
            lookups.club(&with, "club"),
            crate::match_day_eligibility::club_positions(&with.players, "club")
        );
    }

    /// Given a saved XI whose senior starter is injured on match day
    /// When the kick-off is prepared
    /// Then his id is still saved in his slot: a one-match replacement is not the lineup
    #[test]
    fn an_injured_saved_senior_keeps_his_slot_in_the_saved_xi() {
        let mut game = match_day_game(true, 18, 0);
        let saved: Vec<String> = (0..11).map(|i| format!("senior-{i:02}")).collect();
        game.teams[0].starting_xi_ids = saved.clone();
        game.players
            .iter_mut()
            .find(|p| p.id == "senior-03")
            .unwrap()
            .injury = Some(domain::player::Injury {
            name: "Knock".into(),
            days_remaining: 3,
        });
        game.league = Some(domain::league::League {
            fixtures: vec![domain::league::Fixture {
                home_team_id: "club".into(),
                away_team_id: "club".into(),
                ..Default::default()
            }],
            ..Default::default()
        });

        crate::live_match_manager::prepare_kick_off(&mut game, 0, None);

        assert_eq!(game.teams[0].starting_xi_ids, saved);
    }

    fn saved_eleven_game() -> (Game, Vec<String>) {
        let mut game = match_day_game(true, 18, 0);
        // Distinct, ordered ratings so "the best fit for the slot" is unambiguous: senior-17 is the
        // best outfield player outside the eleven, senior-11 the worst.
        for (i, player) in game.players.iter_mut().enumerate().skip(1) {
            player.attributes = super::tests::attrs(50 + i as u8);
        }
        let saved: Vec<String> = (0..11).map(|i| format!("senior-{i:02}")).collect();
        game.teams[0].starting_xi_ids = saved.clone();
        (game, saved)
    }

    /// Given a user's saved eleven with a starter in slot 3
    /// When that starter leaves the club and a replacement is refilled for him
    /// Then the eleven is still eleven, every other starter keeps his own slot, and the
    ///      vacated slot holds a healthy player from outside the eleven.
    #[test]
    fn a_departing_starter_is_replaced_in_his_own_slot() {
        let (mut game, saved) = saved_eleven_game();

        refill_saved_eleven_slot_of(&mut game, "senior-03");
        game.teams[0].remove_player_references("senior-03");

        let xi = &game.teams[0].starting_xi_ids;
        assert_eq!(xi.len(), 11, "the saved eleven is still eleven");
        for (slot, id) in saved.iter().enumerate().filter(|(slot, _)| *slot != 3) {
            assert_eq!(&xi[slot], id, "slot {slot} kept its starter");
        }
        assert!(
            !saved.contains(&xi[3]),
            "the vacancy goes to a bench player"
        );
        assert_eq!(xi[3], "senior-17", "the best fit outside the eleven");
    }

    /// Given a goalkeeper in the saved eleven and a second keeper on the bench
    /// When the first-choice keeper leaves
    /// Then the other keeper takes the shirt in slot 0, not the best outfielder.
    #[test]
    fn a_departing_keeper_is_replaced_by_the_other_keeper() {
        let (mut game, _) = saved_eleven_game();
        let spare = game
            .players
            .iter_mut()
            .find(|p| p.id == "senior-12")
            .unwrap();
        spare.natural_position = DomainPos::Goalkeeper;
        spare.attributes = super::tests::attrs(30);

        refill_saved_eleven_slot_of(&mut game, "senior-00");

        assert_eq!(game.teams[0].starting_xi_ids[0], "senior-12");
    }

    /// Given a saved eleven with a starter whose contract the club ends
    /// When the contract is released
    /// Then the eleven is still eleven and the other starters keep their slots.
    #[test]
    fn a_released_starter_is_replaced_in_his_own_slot_of_the_saved_eleven() {
        let (mut game, saved) = saved_eleven_game();
        let index = game
            .players
            .iter()
            .position(|p| p.id == "senior-05")
            .unwrap();

        crate::contracts::release_player_contract(
            &mut game,
            index,
            crate::contracts::ContractReleaseReason::Expired,
        );

        let xi = &game.teams[0].starting_xi_ids;
        assert_eq!(xi.len(), 11);
        for (slot, id) in saved.iter().enumerate().filter(|(slot, _)| *slot != 5) {
            assert_eq!(&xi[slot], id, "slot {slot} kept its starter");
        }
        assert_ne!(xi[5], "senior-05");
    }

    /// Given a bench with a better-rated striker and a lesser-rated centre back
    /// When a centre back leaves the saved eleven
    /// Then the centre back takes his shirt: the slot is filled by fit, not by who is rated highest.
    #[test]
    fn a_vacated_slot_goes_to_the_best_fit_for_it_and_not_the_best_rated_player() {
        let (mut game, _) = saved_eleven_game();
        for player in game
            .players
            .iter_mut()
            .filter(|p| p.id.starts_with("senior-1"))
        {
            player.attributes = super::tests::attrs(40);
        }
        let striker = game
            .players
            .iter_mut()
            .find(|p| p.id == "senior-16")
            .unwrap();
        striker.natural_position = DomainPos::Striker;
        striker.attributes = super::tests::attrs(75);
        let centre_back = game
            .players
            .iter_mut()
            .find(|p| p.id == "senior-14")
            .unwrap();
        centre_back.attributes = super::tests::attrs(62);

        refill_saved_eleven_slot_of(&mut game, "senior-03");

        assert_eq!(game.teams[0].starting_xi_ids[3], "senior-14");
    }

    /// Given a squad so thin (ten healthy seniors) that the kick-off's eligibility adds injured
    ///   players to make up an eleven, and an injured reserve outside the saved eleven
    /// When a starter leaves
    /// Then the injured reserve does not take his slot: a short eleven is better than a hurt player
    ///   saved as a starter.
    #[test]
    fn a_thin_squad_does_not_save_an_injured_reserve_into_the_eleven() {
        let mut game = match_day_game(true, 12, 0);
        game.teams[0].starting_xi_ids = (0..11).map(|i| format!("senior-{i:02}")).collect();
        for hurt in ["senior-10", "senior-11"] {
            game.players
                .iter_mut()
                .find(|p| p.id == hurt)
                .unwrap()
                .injury = Some(domain::player::Injury {
                name: "Knock".into(),
                days_remaining: 9,
            });
        }

        refill_saved_eleven_slot_of(&mut game, "senior-03");
        game.teams[0].remove_player_references("senior-03");

        let xi = &game.teams[0].starting_xi_ids;
        assert_eq!(xi.len(), 10);
        assert!(!xi.contains(&"senior-11".to_string()));
    }

    /// Given a saved eleven and nobody healthy outside it
    /// When a starter leaves
    /// Then the slot is dropped as before: a short eleven is better than an invented one, and
    ///      the kick-off fills it from the treatment room.
    #[test]
    fn a_departing_starter_with_nobody_to_replace_him_leaves_a_short_eleven() {
        let mut game = match_day_game(true, 11, 0);
        game.teams[0].starting_xi_ids = (0..11).map(|i| format!("senior-{i:02}")).collect();

        refill_saved_eleven_slot_of(&mut game, "senior-03");
        game.teams[0].remove_player_references("senior-03");

        assert_eq!(game.teams[0].starting_xi_ids.len(), 10);
    }

    /// Given a player who is not in anyone's saved eleven
    /// When he leaves
    /// Then no eleven changes.
    #[test]
    fn a_departing_reserve_leaves_the_saved_eleven_alone() {
        let (mut game, saved) = saved_eleven_game();

        refill_saved_eleven_slot_of(&mut game, "senior-14");

        assert_eq!(game.teams[0].starting_xi_ids, saved);
    }

    /// Given an injured and a suspended player outside the saved eleven who are the best fits
    /// When a starter leaves
    /// Then neither is put into the saved eleven.
    #[test]
    fn a_vacated_slot_is_never_given_to_an_injured_or_suspended_player() {
        let (mut game, _) = saved_eleven_game();
        for (id, hurt) in [("senior-17", true), ("senior-16", false)] {
            let player = game.players.iter_mut().find(|p| p.id == id).unwrap();
            if hurt {
                player.injury = Some(domain::player::Injury {
                    name: "Knock".into(),
                    days_remaining: 9,
                });
            } else {
                player.suspended_matches = 2;
            }
        }

        refill_saved_eleven_slot_of(&mut game, "senior-03");

        assert_eq!(game.teams[0].starting_xi_ids[3], "senior-15");
    }

    /// Given fewer players than a full squad needs, when either manager builds it,
    /// then all available youth are used without promotion or fabricated players.
    #[test]
    fn a_thin_pool_uses_available_youth_without_promoting_them() {
        use domain::player::SquadRole;
        for is_user in [false, true] {
            let game = match_day_game(is_user, 10, 2);
            let ids = match_day_ids(&game);
            assert_eq!(ids.len(), 12);
            assert!(ids.contains("youth-00") && ids.contains("youth-01"));
            assert!(
                game.players
                    .iter()
                    .filter(|p| p.id.starts_with("youth-"))
                    .all(|p| p.squad_role == SquadRole::Youth)
            );
        }
    }

    /// Given equally rated youth and a one-player shortage, when the game is saved,
    /// loaded and its youth reordered, then the same bounded pool is chosen.
    #[test]
    fn youth_top_up_is_stable_after_save_load_and_candidate_reordering() {
        for is_user in [false, true] {
            let mut game = match_day_game(is_user, 17, 4);
            for p in game
                .players
                .iter_mut()
                .filter(|p| p.id.starts_with("youth-"))
            {
                p.attributes = attrs(90);
            }
            let ids = match_day_ids(&game);
            assert_eq!(ids.len(), 18);
            assert!(ids.contains("youth-00"));
            let mut loaded: Game =
                serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();
            loaded.players[17..].reverse();
            assert_eq!(match_day_ids(&loaded), ids);
            assert!(
                loaded
                    .players
                    .iter()
                    .filter(|p| p.id.starts_with("youth-"))
                    .all(|p| p.squad_role == domain::player::SquadRole::Youth)
            );
        }
    }
    fn keeper_crisis(is_user: bool, seniors: usize) -> Game {
        let mut game = match_day_game(is_user, seniors + 2, 3);
        for i in 0..2 {
            let p = &mut game.players[i];
            p.position = DomainPos::Goalkeeper;
            p.natural_position = DomainPos::Goalkeeper;
            p.injury = Some(domain::player::Injury {
                name: "knock".into(),
                days_remaining: 5,
            });
        }
        let keeper = game
            .players
            .iter_mut()
            .find(|p| p.id == "youth-00")
            .unwrap();
        keeper.position = DomainPos::Goalkeeper;
        keeper.natural_position = DomainPos::Goalkeeper;
        keeper.attributes = attrs(40);
        game
    }

    /// Given injured senior keepers and a youth keeper below the numeric cut,
    /// when the AI builds its squad, then the healthy youth keeper starts in goal.
    #[test]
    fn the_ai_calls_up_a_keeper_before_applying_the_pool_cap() {
        for seniors in [17, 18, 22] {
            let game = keeper_crisis(false, seniors);
            let (team, bench) = build_team_with_bench(&game, "club");
            assert_eq!(team.players[0].id, "youth-00");
            assert_eq!(team.players.len(), 11);
            assert_eq!(team.players.len() + bench.len(), seniors.max(17) + 1);
            assert!(!match_day_ids(&game).contains("youth-02"));
        }
    }

    /// Given injured senior keepers and a saved injured keeper, when the user
    /// builds the squad, then the healthy youth keeper replaces him at slot zero.
    #[test]
    fn the_user_calls_up_a_keeper_before_applying_the_pool_cap() {
        for seniors in [17, 18, 22] {
            let mut game = keeper_crisis(true, seniors);
            game.teams[0].starting_xi_ids = (0..11).map(|i| format!("senior-{i:02}")).collect();
            let (team, bench) = build_team_with_bench(&game, "club");
            assert_eq!(team.players[0].id, "youth-00");
            assert_eq!(team.players.len(), 11);
            assert_eq!(team.players.len() + bench.len(), seniors.max(17) + 1);
        }
    }

    /// Given no saved XI and injured senior keepers, when the user auto-selects,
    /// then the weak called-up keeper starts ahead of higher-rated outfielders.
    #[test]
    fn the_user_auto_selects_the_called_up_keeper_without_a_saved_eleven() {
        let mut game = keeper_crisis(true, 18);
        game.teams[0].starting_xi_ids.clear();
        let (side, _) = build_team_with_bench(&game, "club");
        assert_eq!(side.players.len(), 11);
        assert_eq!(side.players[0].id, "youth-00");
    }

    /// Given ten healthy players including a weak youth keeper and an injured
    /// outfielder, when either manager tops up the XI, then reseating keeps him in goal.
    #[test]
    fn treatment_room_reseating_keeps_the_called_up_keeper_in_goal() {
        for is_user in [false, true] {
            let mut game = match_day_game(is_user, 10, 1);
            let injured = &mut game.players[0];
            injured.position = DomainPos::CenterBack;
            injured.natural_position = DomainPos::CenterBack;
            injured.attributes = attrs(99);
            injured.injury = Some(domain::player::Injury {
                name: "knock".into(),
                days_remaining: 5,
            });
            let keeper = game.players.last_mut().unwrap();
            keeper.position = DomainPos::Goalkeeper;
            keeper.natural_position = DomainPos::Goalkeeper;
            keeper.attributes = attrs(40);
            let (side, _) = build_team_with_bench(&game, "club");
            assert_eq!(side.players.len(), 11);
            assert!(side.players.iter().any(|p| p.id == "senior-00"));
            assert_eq!(side.players[0].id, "youth-00");
        }
    }
}
