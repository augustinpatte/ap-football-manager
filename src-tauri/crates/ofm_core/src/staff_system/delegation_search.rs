//! Whom the assistant goes after: the squad's wants in order, and the best realistic player for
//! each, from the players the club has the right to read.
//!
//! A want is either a **hole in numbers** (a group under the plan's target, badly or not) or a
//! **better player** where the side is weaker than its own standard. For a hole, a player has to
//! reach the plan's depth bar; for an upgrade he has to add what he costs. Either way he is read
//! through the assistant's perception, never from attributes the club has no report of, and he has
//! to be someone the club can actually bid for and who would come.

use chrono::NaiveDate;
use domain::delegation::{ProposalAction, SearchSummary};
use domain::negotiation_policy::BuyingStance;
use domain::player::{Player, SquadRole};
use domain::transfer_terms::TransferTerms;

use super::delegation::{books_of, date, stamp};
use super::delegation_plan::{GROUP_NAMES, SquadPlan};
use super::delegation_stance::{BuyTerms, Urgency, buy_terms};
use crate::contracts::{InterestLevel, OfferTerms};
use crate::game::Game;
use crate::player_knowledge::{PlayerKnowledge, player_knowledge};
use crate::squad_floor::group_index;
use crate::squad_intelligence::ClubSquad;
use crate::squad_intelligence::appetite::Appetite;
use crate::squad_intelligence::impact::{
    MIN_GAIN, Marginal, Price, Reason as GainReason, SigningCase,
};
use crate::squad_intelligence::perception::blur_points;
use crate::transfers::{bid_is_possible, judge_in_game, round_transfer_fee};

/// Candidates weighed in full (consent, affordability) after the cheap filters, best first.
const SHORTLIST: usize = 30;
/// Oldest he will buy, and the goalkeeper's age; two years more where a group is badly short.
const MAX_AGE: i32 = 31;
const MAX_AGE_GOALKEEPER: i32 = 34;
const URGENT_EXTRA_AGE: i32 = 2;
/// Upgrades are looked for while the squad is under its preferred size plus this.
const UPGRADE_HEADROOM: usize = 2;
/// The same for a buyer who has been told to be ambitious: a squad one or two players over its
/// preferred size can still improve by exchange, provided the senior list has a place.
const AMBITION_UPGRADE_HEADROOM: usize = 4;
/// What an upgrade must add before an ambitious buyer looks beyond the squad's needs for it: twice
/// the floor of an ordinary signing, 0.24 points of the eleven's *mean* rating (about 2.6 when
/// summed over the eleven slots, not 2.6 per starter). The gain is the model's own and includes its
/// forward-looking value, so a player a little better today can clear it by what he will become.
/// Under it a better player is ordinary variation and the move is churn.
pub(super) const AMBITION_MIN_GAIN: f32 = 2.0 * MIN_GAIN;
/// Most upgrade needs looked at in one search, most severe first.
const UPGRADES_CONSIDERED: usize = 3;
/// What the price of a body for a hole counts against his rating, in rating points per share of
/// the money (fee) and of the wage room spent.
const FEE_WEIGHT: f32 = 25.0;
const WAGE_WEIGHT: f32 = 15.0;
/// What a point of side strength is worth against a rating point when ranking bodies for a hole.
const GAIN_WEIGHT: f32 = 10.0;

/// What every "the senior list has no place" refusal starts with (full, or full of promises).
const PLACE_REFUSAL_PREFIX: &str = "be.error.freeAgents.squadFull";

/// The assistant: who he is and how good, which is how well he reads a squad and a player.
#[derive(Clone, Copy)]
pub(super) struct Eye<'a> {
    pub id: &'a str,
    pub rating: f64,
}

/// Something the squad wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Want {
    pub group: usize,
    /// The slot of the side to fill, when the side names one.
    pub role: String,
    pub urgency: Urgency,
    /// The want comes from an ambitious buyer looking beyond the squad's needs, not from a place
    /// that is weak. Its candidates have to clear [`AMBITION_MIN_GAIN`].
    pub scan: bool,
    /// The squad is at its comfortable size, or its senior list has no place: a better player is
    /// bought only in exchange for one who leaves, and only once he has gone. Always with `scan`.
    pub exchange: bool,
}

/// A player the assistant wants, and what he may pay for him.
#[derive(Debug, Clone)]
pub(super) struct Target {
    pub player_id: String,
    pub need: String,
    pub role: String,
    /// `starter`, `depth`, `succession` or `freeAgent`.
    pub reason: &'static str,
    /// What he adds to the side, in rating points across the eleven.
    pub gain_points: i32,
    pub opening_fee: u64,
    pub max_fee: u64,
    /// How good a deal the signing is against the others looked at (higher is better): what he
    /// adds to the side less what the money is worth to the club.
    pub rank: f32,
}

/// The club's squad as the assistant reads it, through his own foresight: how far ahead he looks
/// grows smoothly with his rating.
pub(super) fn read_squad(game: &Game, team_id: &str, eye: Eye<'_>) -> Option<ClubSquad> {
    let appetite =
        Appetite::of(&crate::transfers::profile_of(game, team_id)).seen_by_assistant(eye.rating);
    ClubSquad::of(game, team_id, appetite)
}

/// How many players of each group the manager is already being asked about: signing, borrowing,
/// registering or promoting him. Each is a gap the assistant has spoken for until it is answered.
pub(super) fn proposed_by_group(game: &Game) -> [usize; 4] {
    let mut counts = [0usize; 4];
    for proposal in &game.delegation.proposals {
        if let ProposalAction::SignPlayer { player_id, .. }
        | ProposalAction::LoanPlayer { player_id, .. }
        | ProposalAction::RegisterPlayer { player_id }
        | ProposalAction::PromoteYouth { player_id } = &proposal.action
            && let Some(player) = game.players.iter().find(|p| &p.id == player_id)
        {
            counts[group_index(&player.natural_position)] += 1;
        }
    }
    counts
}

/// The groups in which a purchase or a negotiation of the assistant's own is already in hand, with
/// how many.
fn in_hand(game: &Game, team_id: &str) -> [usize; 4] {
    let mut counts = [0usize; 4];
    for approach in &game.delegation.recruitment.active {
        if let Some(player) = game.players.iter().find(|p| p.id == approach.player_id) {
            counts[group_index(&player.natural_position)] += 1;
        }
    }
    for (group, asked) in proposed_by_group(game).into_iter().enumerate() {
        counts[group] += asked;
    }
    // An upgrade agreed and waiting has not changed the side yet, so its own review would still
    // call the place weak and buy a second player for it.
    for player in &game.players {
        if player.team_id.as_deref() != Some(team_id)
            && crate::transfers::pending_places_reserved_by(player, team_id) > 0
        {
            counts[group_index(&player.natural_position)] += 1;
        }
    }
    counts
}

/// What the squad wants, in the order it is looked for: the badly short groups, the groups under
/// target, then upgrades.
pub(super) fn wants(game: &Game, team_id: &str, squad: &ClubSquad, plan: &SquadPlan) -> Vec<Want> {
    let in_hand = in_hand(game, team_id);
    let asked = proposed_by_group(game);
    let needs = squad.needs();
    let role_of = |group: usize| {
        needs.iter().find(|need| need.group == group).map_or_else(
            || GROUP_NAMES[group].to_string(),
            |need| format!("{:?}", need.position),
        )
    };
    let mut found: Vec<Want> = plan
        .short_groups()
        .into_iter()
        // Arrivals agreed are in the plan's count already; talks still open are not.
        .filter(|&group| {
            let talking = game
                .delegation
                .recruitment
                .active
                .iter()
                .filter(|a| a.need == GROUP_NAMES[group])
                .count();
            plan.deficit(group) > talking + asked[group]
        })
        .map(|group| Want {
            group,
            role: role_of(group),
            urgency: if plan.is_urgent(group) {
                Urgency::Urgent
            } else {
                Urgency::Depth
            },
            scan: false,
            exchange: false,
        })
        .collect();
    if plan.total() < (plan.preferred + UPGRADE_HEADROOM).min(30) {
        let mut upgrades = 0;
        for need in &needs {
            if upgrades == UPGRADES_CONSIDERED {
                break;
            }
            if in_hand[need.group] > 0 || found.iter().any(|w| w.group == need.group) {
                continue;
            }
            upgrades += 1;
            found.push(Want {
                group: need.group,
                role: format!("{:?}", need.position),
                urgency: Urgency::Quality,
                scan: false,
                exchange: false,
            });
        }
    }
    found
}

/// What an ambitious buyer looks for beyond the squad's needs: a clearly better player in any
/// group the squad is not already acting on. A squad whose eleven is level has no weak place, so
/// the needs above never ask for a better player; an ambitious manager's assistant does. Nothing
/// is bought for being on this list: each candidate still has to add [`AMBITION_MIN_GAIN`], repay
/// his price, be known to the club, be willing and be affordable.
pub(super) fn upgrade_scan(
    game: &Game,
    team_id: &str,
    plan: &SquadPlan,
    already: &[Want],
) -> Vec<Want> {
    if game.delegation.negotiation.buying != BuyingStance::Ambitious {
        return Vec::new();
    }
    // At the comfortable size, or with a full senior list, a better player can only come in
    // exchange for one who goes: looking for him is separate from being allowed to buy him, and
    // what lets him be bought (a place freed by a lawful departure) is the exchange's business.
    let exchange = plan.total() >= (plan.preferred + AMBITION_UPGRADE_HEADROOM).min(30)
        || crate::transfers::signing_place_refusal(game, team_id, "").is_some();
    if exchange && game.delegation.recruitment.replacement.is_some() {
        return Vec::new();
    }
    let in_hand = in_hand(game, team_id);
    // Forwards decide most matches, then the middle of the park, then the back and the goal.
    [3, 2, 1, 0]
        .into_iter()
        .filter(|&group| in_hand[group] == 0 && already.iter().all(|w| w.group != group))
        .map(|group| Want {
            group,
            role: GROUP_NAMES[group].to_string(),
            urgency: Urgency::Quality,
            scan: true,
            exchange,
        })
        .collect()
}

/// Every want the assistant acts on: the squad's needs, then, for an ambitious buyer, the search
/// for a better player beyond them.
pub(super) fn all_wants(
    game: &Game,
    team_id: &str,
    squad: &ClubSquad,
    plan: &SquadPlan,
) -> Vec<Want> {
    let mut found = wants(game, team_id, squad, plan);
    let scan = upgrade_scan(game, team_id, plan, &found);
    found.extend(scan);
    found
}

fn age_of(player: &Player, today: NaiveDate) -> i32 {
    domain::age::age_on_or_unknown(today, &player.date_of_birth)
}

fn age_limit(want: &Want) -> i32 {
    let base = if want.group == 0 {
        MAX_AGE_GOALKEEPER
    } else {
        MAX_AGE
    };
    if want.urgency == Urgency::Urgent {
        base + URGENT_EXTRA_AGE
    } else {
        base
    }
}

/// Whether the assistant may look at this player at all: someone else's senior or a free agent,
/// known to the club (his own division, or reported on by a scout), and nothing already in motion
/// for him.
pub(super) fn is_eligible(game: &Game, player: &Player, team_id: &str, today: &str) -> bool {
    let memory = &game.delegation.recruitment;
    player.team_id.as_deref() != Some(team_id)
        && !player.retired
        && (player.team_id.is_none() || player.squad_role == SquadRole::Senior)
        && player.active_loan.is_none()
        && !memory.is_shelved(&player.id, today)
        && !memory.is_active(&player.id)
        && matches!(
            player_knowledge(game, player),
            PlayerKnowledge::Known | PlayerKnowledge::Scouted { .. }
        )
        // The manager's own talks with him, or a club turned away lately, are not to be disturbed.
        && crate::transfers::latest_negotiation_with_club(player, team_id, date(game)).is_none()
        && !player
            .morale_core
            .free_agent_talks
            .iter()
            .any(|talk| talk.club_id == team_id && talk.is_open())
        && !crate::transfers::player_has_pending_registration(player)
        && !game.delegation.proposals.iter().any(|proposal| {
            matches!(&proposal.action,
                ProposalAction::SignPlayer { player_id, .. }
                | ProposalAction::LoanPlayer { player_id, .. } if *player_id == player.id)
        })
}

/// A candidate who passed the cheap filters.
struct Candidate<'a> {
    rank: f32,
    player: &'a Player,
    marginal: Marginal,
}

/// What a quality upgrade has to add before it is looked at: the ordinary floor for a weak place,
/// twice that for an upgrade an ambitious buyer looks for beyond the squad's needs.
pub(super) fn gain_floor(want: &Want) -> f32 {
    if want.scan {
        AMBITION_MIN_GAIN
    } else {
        MIN_GAIN
    }
}

/// How the assistant reads a player's rating.
pub(super) fn perceived(game: &Game, eye: Eye<'_>, player: &Player) -> (f32, f32) {
    let blur = blur_points(
        eye.rating,
        eye.id,
        &player.id,
        &player_knowledge(game, player),
    );
    (f32::from(player.ovr) + blur, blur)
}

fn share(amount: u64, of: i64) -> f32 {
    (amount as f32 / (of.max(1) as f32)).min(4.0)
}

fn shortlist<'a>(
    game: &'a Game,
    team_id: &str,
    eye: Eye<'_>,
    want: &Want,
    squad: &ClubSquad,
    plan: &SquadPlan,
    tally: &mut SearchSummary,
) -> Vec<Candidate<'a>> {
    let today_date = date(game);
    let today = stamp(game);
    let books = books_of(game, team_id);
    let window_open = crate::transfers::transfer_window_is_open(game);
    let bar = f32::from(plan.depth_bar(want.group));
    let thin = plan.is_urgent(want.group);
    let mut candidates: Vec<Candidate<'a>> = game
        .players
        .iter()
        .filter(|p| group_index(&p.natural_position) == want.group)
        // Outside the windows only a player with no club can be signed.
        .filter(|p| window_open || p.team_id.is_none())
        .filter(|p| age_of(p, today_date) <= age_limit(want))
        .filter(|p| is_eligible(game, p, team_id, &today))
        .filter_map(|player| {
            let (level, blur) = perceived(game, eye, player);
            if want.urgency != Urgency::Quality && level < bar {
                return None;
            }
            let marginal = squad.signing(player, blur)?;
            let fee = if player.team_id.is_some() {
                player.market_value
            } else {
                0
            };
            let rank = if want.urgency == Urgency::Quality {
                if marginal.gain < gain_floor(want) {
                    tally.no_better_player += 1;
                    return None;
                }
                squad
                    .price(
                        &marginal,
                        Price {
                            fee,
                            weekly_wage: player.wage(),
                        },
                    )
                    .utility
            } else {
                // The best body for the money: his level and what he adds, less what he takes
                // from the room there is.
                level + GAIN_WEIGHT * marginal.gain
                    - FEE_WEIGHT * share(fee, books.transfer_cash)
                    - WAGE_WEIGHT * share(u64::from(player.wage()), books.wage_room)
                    - if thin {
                        0.0
                    } else {
                        (level - bar).max(0.0) * 0.25
                    }
            };
            Some(Candidate {
                rank,
                player,
                marginal,
            })
        })
        .collect();
    candidates.sort_by(|a, b| {
        b.rank
            .total_cmp(&a.rank)
            .then_with(|| a.player.id.cmp(&b.player.id))
    });
    candidates.truncate(SHORTLIST);
    candidates
}

/// The best player to approach for the first want somebody realistic can be found for. Every
/// refusal along the way is counted in `tally`.
pub(super) fn choose_target(
    game: &Game,
    team_id: &str,
    eye: Eye<'_>,
    squad: &ClubSquad,
    plan: &SquadPlan,
    wants: &[Want],
    tally: &mut SearchSummary,
) -> Option<(Target, Want)> {
    let gaps = plan.total_deficit();
    let ambitious = game.delegation.negotiation.buying == BuyingStance::Ambitious;
    // An ambitious buyer weighs every upgrade he could make and takes the best deal; the others
    // take the first want somebody realistic can be found for, as they always have.
    let mut best_upgrade: Option<(Target, Want)> = None;
    for want in wants {
        let terms = buy_terms(game.delegation.negotiation.buying, want.urgency, gaps);
        if want.scan {
            tally.looked_for_upgrades = true;
        }
        let found = shortlist(game, team_id, eye, want, squad, plan, tally)
            .into_iter()
            .find_map(|candidate| weigh(game, team_id, &candidate, want, squad, terms, tally));
        let Some(target) = found else { continue };
        if ambitious && want.urgency == Urgency::Quality {
            let better = best_upgrade
                .as_ref()
                .is_none_or(|(held, _)| target.rank > held.rank);
            if better {
                best_upgrade = Some((target, want.clone()));
            }
            continue;
        }
        return Some((target, want.clone()));
    }
    best_upgrade
}

/// The assistant's own terms for one named player: the same reading, floor, price and consent as
/// when he is found by the search, for the player an exchange was made for. `None` when he is no
/// longer someone the club could sign.
pub(super) fn target_for(
    game: &Game,
    team_id: &str,
    eye: Eye<'_>,
    (squad, plan): (&ClubSquad, &SquadPlan),
    want: &Want,
    player_id: &str,
    tally: &mut SearchSummary,
) -> Option<Target> {
    let player = game.players.iter().find(|p| p.id == player_id)?;
    if !crate::transfers::transfer_window_is_open(game) && player.team_id.is_some() {
        return None;
    }
    if !is_eligible(game, player, team_id, &stamp(game)) {
        return None;
    }
    let (_, blur) = perceived(game, eye, player);
    let marginal = squad.signing(player, blur)?;
    if marginal.gain < gain_floor(want) {
        tally.no_better_player += 1;
        return None;
    }
    let fee = if player.team_id.is_some() {
        player.market_value
    } else {
        0
    };
    let rank = squad
        .price(
            &marginal,
            Price {
                fee,
                weekly_wage: player.wage(),
            },
        )
        .utility;
    let terms = buy_terms(
        game.delegation.negotiation.buying,
        want.urgency,
        plan.total_deficit(),
    );
    weigh(
        game,
        team_id,
        &Candidate {
            rank,
            player,
            marginal,
        },
        want,
        squad,
        terms,
        tally,
    )
}

fn reason_name(reason: GainReason) -> &'static str {
    match reason {
        GainReason::Starter => "starter",
        GainReason::Depth => "depth",
        GainReason::Succession => "succession",
    }
}

/// A free agent costs no fee; the talk with him is the manager's own.
fn weigh_free_agent(
    game: &Game,
    team_id: &str,
    candidate: &Candidate<'_>,
    want: &Want,
    tally: &mut SearchSummary,
) -> Option<Target> {
    let player = candidate.player;
    let interest = free_agent_interest(game, player)?;
    if interest.0 == InterestLevel::Unlikely {
        tally.unwilling += 1;
        return None;
    }
    if i64::from(interest.1.weekly_wage) > books_of(game, team_id).wage_room
        || crate::transfers::signing_place_refusal(game, team_id, &player.id).is_some()
    {
        tally.not_possible += 1;
        return None;
    }
    Some(Target {
        player_id: player.id.clone(),
        need: GROUP_NAMES[want.group].to_string(),
        role: want.role.clone(),
        reason: "freeAgent",
        gain_points: candidate.marginal.points,
        opening_fee: 0,
        max_fee: 0,
        rank: candidate.rank,
    })
}

/// How a free agent would take the wage he expects from the manager's club, and those terms.
pub(super) fn free_agent_interest(
    game: &Game,
    player: &Player,
) -> Option<(InterestLevel, OfferTerms)> {
    let probe = OfferTerms {
        weekly_wage: player.wage().max(1),
        contract_years: 0,
        signing_bonus: 0,
        promise_stepping_stone: false,
    };
    let first = crate::contracts::assess_free_agent_interest(game, &player.id, probe).ok()?;
    let terms = OfferTerms {
        weekly_wage: first.expected_wage,
        contract_years: first.expected_years,
        signing_bonus: 0,
        promise_stepping_stone: false,
    };
    let at_his_price =
        crate::contracts::assess_free_agent_interest(game, &player.id, terms).ok()?;
    Some((at_his_price.verdict, terms))
}

/// Whether this player can actually be bid for and would come, and at what price.
fn weigh(
    game: &Game,
    team_id: &str,
    candidate: &Candidate<'_>,
    want: &Want,
    squad: &ClubSquad,
    terms: BuyTerms,
    tally: &mut SearchSummary,
) -> Option<Target> {
    tally.weighed += 1;
    let player = candidate.player;
    if player.team_id.is_none() {
        return weigh_free_agent(game, team_id, candidate, want, tally);
    }
    let team = game.teams.iter().find(|t| t.id == team_id)?;
    let seller = game
        .teams
        .iter()
        .find(|t| Some(t.id.as_str()) == player.team_id.as_deref())?;
    // The assistant's read of the price: what the selling club would ask of this club today.
    let ask = crate::transfers::minimum_acceptable_fee_at(
        date(game),
        player,
        seller,
        team,
        crate::transfers::window_phase(game.season_context.transfer_window.days_remaining),
    );
    let worth = player.market_value.max(1);
    if ask.saturating_mul(100) > worth.saturating_mul(terms.overpriced_pct) {
        tally.overpriced += 1;
        return None;
    }
    let opening_fee = round_transfer_fee(ask.saturating_mul(terms.opening_pct) / 100);
    let max_fee = round_transfer_fee(ask.saturating_mul(terms.ceiling_pct) / 100)
        .min(crate::transfers::transfer_fee_ceiling(team))
        .max(opening_fee.min(crate::transfers::transfer_fee_ceiling(team)));
    let share_cap = books_of(game, team_id)
        .transfer_cash
        .saturating_mul(terms.budget_share_pct)
        / 100;
    if opening_fee == 0 || opening_fee > max_fee || i64::try_from(opening_fee).ok()? > share_cap {
        tally.unaffordable += 1;
        return None;
    }
    if let Err(refusal) = bid_is_possible(game, &player.id, opening_fee, &TransferTerms::default())
    {
        // A better player the senior list has no place for yet is still the right target: the
        // caller makes room for him by a step the manager's rules allow, or says he is waiting.
        // Every other refusal is the club's own and ends the chase.
        let only_the_place = want.scan && refusal.starts_with(PLACE_REFUSAL_PREFIX);
        if !only_the_place {
            tally.not_possible += 1;
            return None;
        }
    }
    // An upgrade has to add more than the money is worth to the club at the price really asked; a
    // body for a hole is judged by the hole.
    let priced: SigningCase = squad.price(
        &candidate.marginal,
        Price {
            fee: opening_fee,
            weekly_wage: player.wage(),
        },
    );
    if want.urgency == Urgency::Quality && !priced.is_worth_it() {
        tally.not_worth_it += 1;
        return None;
    }
    // He has to be someone who would come to this club: a refusal no wage can answer ends it
    // before a bid is spent on it.
    let judgement = judge_in_game(game, player, team_id, &TransferTerms::default()).ok()?;
    if judgement.interest() == InterestLevel::Unlikely && judgement.counter.is_none() {
        tally.unwilling += 1;
        return None;
    }
    if i64::from(judgement.terms.weekly_wage) > books_of(game, team_id).wage_room {
        tally.not_possible += 1;
        return None;
    }
    Some(Target {
        player_id: player.id.clone(),
        need: GROUP_NAMES[want.group].to_string(),
        role: want.role.clone(),
        reason: match want.urgency {
            Urgency::Quality => reason_name(candidate.marginal.reason),
            Urgency::Urgent | Urgency::Depth => "depth",
        },
        gain_points: candidate.marginal.points,
        opening_fee,
        max_fee,
        rank: candidate.rank,
    })
}

/// Whether a replacement for `departing` could really be had: a player of his group the club knows,
/// good enough, whose club would sell at a price the money and the sale's proceeds cover, and who
/// would come. The place and the wage the departure frees are counted.
pub(super) fn replacement_path(
    game: &Game,
    team_id: &str,
    eye: Eye<'_>,
    departing: &Player,
    proceeds: u64,
) -> bool {
    let Some(team) = game.teams.iter().find(|t| t.id == team_id) else {
        return false;
    };
    let books = books_of(game, team_id);
    let cash = books
        .transfer_cash
        .saturating_add(i64::try_from(proceeds).unwrap_or(i64::MAX));
    let wage_room = books.wage_room + i64::from(departing.wage());
    let group = group_index(&departing.natural_position);
    let bar = f32::from(SquadPlan::replacement_bar(departing));
    let today_date = date(game);
    let today = stamp(game);
    let terms = buy_terms(game.delegation.negotiation.buying, Urgency::Urgent, 1);
    let mut candidates: Vec<&Player> = game
        .players
        .iter()
        .filter(|p| group_index(&p.natural_position) == group && p.team_id.is_some())
        .filter(|p| age_of(p, today_date) <= MAX_AGE_GOALKEEPER.min(MAX_AGE + URGENT_EXTRA_AGE))
        .filter(|p| is_eligible(game, p, team_id, &today))
        .filter(|p| perceived(game, eye, p).0 >= bar)
        .filter(|p| i64::try_from(p.market_value).is_ok_and(|value| value <= cash))
        .collect();
    candidates.sort_by(|a, b| {
        a.market_value
            .cmp(&b.market_value)
            .then_with(|| a.id.cmp(&b.id))
    });
    candidates.into_iter().take(SHORTLIST).any(|player| {
        let Some(seller) = game
            .teams
            .iter()
            .find(|t| Some(t.id.as_str()) == player.team_id.as_deref())
        else {
            return false;
        };
        let ask = crate::transfers::minimum_acceptable_fee_at(
            today_date,
            player,
            seller,
            team,
            crate::transfers::window_phase(game.season_context.transfer_window.days_remaining),
        );
        ask.saturating_mul(100)
            <= player
                .market_value
                .max(1)
                .saturating_mul(terms.overpriced_pct)
            && i64::try_from(ask).is_ok_and(|ask| ask <= cash)
            && judge_in_game(game, player, team_id, &TransferTerms::default()).is_ok_and(|j| {
                (j.interest() != InterestLevel::Unlikely || j.counter.is_some())
                    && i64::from(j.terms.weekly_wage) <= wage_room
            })
    })
}
