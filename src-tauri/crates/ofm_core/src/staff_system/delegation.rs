//! Delegated duties: what the assistant does by itself once the manager has handed a
//! responsibility over, and how the manager answers the proposals he leaves for them.
//!
//! A delegated duty acts through the same functions as the manager (`market`, `assistant`,
//! `scouting`), so what the assistant does is exactly what the manager could have done. It
//! needs an assistant manager in post; without one nothing runs. The assistant's own quality
//! shows in how well he judges candidates. Hires, releases, renewals and promotions are the
//! major decisions: with `confirm_major` they are left as proposals instead of being made.

use chrono::NaiveDate;
use domain::delegation::{DecisionOutcome, DelegationLogEntry, Duty, ProposalAction};
use domain::staff::{Staff, StaffPost};

use super::assistant::{self, RecAction, RecKind};
use super::delegation_control as control;
use super::delegation_internal as internal;
use super::delegation_listing as listing;
use super::delegation_loans as loans;
use super::delegation_offers as offers;
use super::delegation_owner as owner;
use super::delegation_policy::{Authorization, Books, Reason, Spend, authorize_in_books};
use super::delegation_recruitment::{self as recruiting, Eye};
use super::delegation_report as report;
use super::delegation_scouting as scouting;
use super::delegation_squad as squad;
use super::delegation_training as training;
use super::market::{self, OfferResponse};
use super::profile::{StaffProfile, team_staff};
use crate::game::Game;
use crate::stable_hash::stable_hash;

/// Days before the end of a contract that the assistant starts on its renewal.
pub const RENEWAL_LEAD_DAYS: i64 = 60;
/// Lowest overall the assistant renews on his own account.
pub const RENEWAL_FLOOR: u8 = 45;
/// A free agent must beat the worst holder of a seat by this much to be proposed as an upgrade.
pub const UPGRADE_MARGIN: u8 = 12;
/// Proposals older than this are dropped.
pub const PROPOSAL_LIFETIME_DAYS: i64 = 21;

pub(super) fn date(game: &Game) -> NaiveDate {
    game.clock.current_date.date_naive()
}

pub(super) fn stamp(game: &Game) -> String {
    date(game).format("%Y-%m-%d").to_string()
}

pub(super) fn user_team(game: &Game) -> Option<String> {
    game.manager.team_id.clone()
}

/// How the assistant sees a candidate: their real quality, blurred by how poor his own eye is
/// (up to ±10 points for an assistant of 0, none at 100). Fixed per pair, so it never flickers.
fn perceived(assistant_rating: f64, assistant_id: &str, candidate: &Staff) -> f64 {
    let blur = (100.0 - assistant_rating).clamp(0.0, 100.0) / 100.0 * 10.0;
    let h = stable_hash(format!("{assistant_id}/{}", candidate.id).as_bytes(), 0);
    let unit = (h % 2001) as f64 / 1000.0 - 1.0; // -1..=1
    f64::from(candidate.overall()) + unit * blur
}

pub(super) fn log(game: &mut Game, duty: Duty, title_key: &str, params: Vec<(String, String)>) {
    record(game, duty, title_key, params, DecisionOutcome::Executed);
}

pub(super) fn record(
    game: &mut Game,
    duty: Duty,
    title_key: &str,
    params: Vec<(String, String)>,
    outcome: DecisionOutcome,
) {
    let date = stamp(game);
    game.delegation.push_log(DelegationLogEntry {
        date,
        duty,
        title_key: title_key.to_string(),
        params,
        outcome,
    });
}

/// Why a step is a proposal: the manager's standing request, or a limit he set.
fn reason_key(authorization: Authorization, usual: &'static str) -> &'static str {
    match authorization {
        Authorization::NeedsApproval(Reason::ApprovalRequired) | Authorization::Auto => usual,
        Authorization::NeedsApproval(_) | Authorization::NotDelegated => {
            "delegation.reason.aboveLimit"
        }
    }
}

pub(super) fn param(k: &str, v: impl ToString) -> (String, String) {
    (k.to_string(), v.to_string())
}

fn due(game: &Game, duty: Duty) -> bool {
    if !game.delegation.is_delegated(duty) {
        return false;
    }
    match game
        .delegation
        .last_run_on(duty)
        .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
    {
        Some(last) => (date(game) - last).num_days() >= duty.period_days(),
        None => true,
    }
}

/// What the club can carry today: the books Total authority is measured against.
pub(super) fn books_of(game: &Game, team_id: &str) -> Books {
    let Some(team) = game.teams.iter().find(|t| t.id == team_id) else {
        return Books {
            transfer_cash: 0,
            wage_room: 0,
            staff_room: 0,
        };
    };
    Books {
        // Likewise the fees: a second purchase is judged against the cash and the budget that
        // the agreed ones leave, not the ones they will both be paid from.
        transfer_cash: {
            let promised = crate::transfers::pending_fee_commitments(game, team_id);
            (team.transfer_budget - promised.budget)
                .min(team.finance - promised.cash)
                .max(0)
        },
        // The wages of deals agreed and waiting to register are as good as paid: a second
        // approach is judged against what is left of the room, not the room both would share.
        wage_room: (team.wage_budget
            - crate::finances::calc_wages(game, team_id)
            - crate::transfers::pending_wage_commitments(game, team_id))
        .max(0),
        staff_room: market::staff_headroom(game, team_id),
    }
}

pub(super) fn assistant_of(game: &Game, team_id: &str) -> Option<(String, f64)> {
    let staff = team_staff(game, team_id);
    let a = staff
        .iter()
        .find(|s| s.post() == StaffPost::AssistantManager)?;
    Some((a.id.clone(), StaffProfile::from_staff(&staff).assistant))
}

/// Before the day's training: a delegated training plan (see `delegation_training`).
pub fn run_training(game: &mut Game, weekday_num: u32) {
    training::run(game, weekday_num);
}

/// The manager moved this player on or off a list, or took a held place back, by hand: the
/// assistant leaves him where he is for half a year.
pub fn leave_to_manager(game: &mut Game, player_id: &str) {
    const DAYS: u64 = 180;
    let until = recruiting::after(game, DAYS);
    game.delegation.recruitment.shelve(
        player_id,
        &until,
        domain::delegation::ShelveReason::ManagerDeclined,
    );
}

/// Removes what an exchange, which this build does not run, left in a saved career. Called on
/// every day and when a save loads; see `delegation_replacement::retire_when_switched_off`.
pub fn retire_switched_off_exchange(game: &mut Game) -> bool {
    super::delegation_replacement::retire_when_switched_off(game)
}

/// After the day: everything else that is delegated and due.
pub fn run_after_day(game: &mut Game) {
    // Before anything is gated on who is delegated: a plan must not outlive its switch.
    retire_switched_off_exchange(game);
    let Some(team_id) = user_team(game) else {
        return;
    };
    let assistant = assistant_of(game, &team_id);
    if assistant.is_none() {
        report::note_missing_assistant(game, &team_id);
    }
    owner::reconcile(game, &team_id);
    // The squad floor is kept every day, not on the recruiter's three-day rhythm: a retirement or
    // an expiry that takes the club under it is a matter of days, and the check costs a count.
    if game.delegation.is_delegated(Duty::PlayerRecruitment)
        && owner::resolve(game, &team_id, Duty::PlayerRecruitment).is_some()
    {
        squad::keep_the_floor(game, &team_id);
    }
    let today = stamp(game);
    // The eleven is named before the preparation reads it.
    for duty in [
        Duty::Lineup,
        Duty::MatchPreparation,
        Duty::Scouting,
        Duty::Youth,
        Duty::StaffRecruitment,
        Duty::StaffRenewals,
        Duty::PlayerRenewals,
        Duty::PlayerRecruitment,
        Duty::Tactics,
        Duty::Offers,
    ] {
        if !due(game, duty) {
            continue;
        }
        // The member in charge of this duty: the one the manager named, else the assistant. A
        // duty nobody can run today is left for the day somebody can, without being marked run.
        let Some(in_charge) = owner::resolve(game, &team_id, duty) else {
            continue;
        };
        let rating = in_charge.rating;
        let assistant_id = in_charge.id.clone();
        game.delegation.mark_run(duty, &today);
        match duty {
            Duty::Lineup => squad::lineup(game, &team_id, rating),
            Duty::MatchPreparation => match_preparation(game, &team_id, rating),
            Duty::Scouting => scouting::run(game, &team_id, rating),
            Duty::Youth => youth(game, &team_id, rating),
            Duty::StaffRecruitment => recruitment(game, &team_id, &assistant_id, rating),
            Duty::StaffRenewals => renewals(game, &team_id, &assistant_id, rating),
            Duty::PlayerRenewals => squad::player_renewals(game, &team_id),
            Duty::PlayerRecruitment => recruiting::player_recruitment(
                game,
                &team_id,
                Eye {
                    id: &assistant_id,
                    rating,
                },
            ),
            Duty::Tactics => control::tactics(game, &team_id, rating),
            Duty::Offers => {
                let eye = Eye {
                    id: &assistant_id,
                    rating,
                };
                offers::answer_offers(game, &team_id, eye);
                listing::review_listings(game, &team_id, eye);
            }
            Duty::Training => {}
        }
    }
    expire_proposals(game);
    report::notify(game, &team_id);
}

/// Rests tired starters and covers injured ones when a match is a day away, and sets the
/// style the opponent calls for.
fn match_preparation(game: &mut Game, team_id: &str, rating: f64) {
    let recs = assistant::recommendations_read_by(game, team_id, Some(rating));
    // Only when the match is imminent: the recommendation set already looks three days ahead,
    // the preparation acts when it is tomorrow or today.
    let imminent = matches_within(game, team_id, 1);
    if !imminent {
        return;
    }
    for rec in recs {
        let acts = matches!(
            rec.kind,
            RecKind::ReplaceStarter | RecKind::RestPlayer | RecKind::TacticalAdjustment
        );
        if !acts || rec.severity < 2 || rec.action == RecAction::None {
            continue;
        }
        if assistant::apply_action(game, team_id, &rec.action).is_ok() {
            log(
                game,
                Duty::MatchPreparation,
                &rec.title_key,
                rec.params.clone(),
            );
        }
    }
}

pub(super) fn matches_within(game: &Game, team_id: &str, days: i64) -> bool {
    let today = date(game);
    game.competitions_in_play()
        .iter()
        .filter(|c| game.competition_in_active_scope(c))
        .flat_map(|c| c.fixtures.iter())
        .filter(|f| f.status == domain::league::FixtureStatus::Scheduled)
        .filter(|f| f.home_team_id == team_id || f.away_team_id == team_id)
        .filter_map(|f| NaiveDate::parse_from_str(&f.date, "%Y-%m-%d").ok())
        .any(|d| (0..=days).contains(&(d - today).num_days()))
}

/// Brings academy players who have reached the first team's level into it.
fn youth(game: &mut Game, team_id: &str, rating: f64) {
    let recs = assistant::recommendations_read_by(game, team_id, Some(rating));
    let confirm = game.delegation.needs_confirmation(Duty::Youth);
    let date = stamp(game);
    for rec in recs.into_iter().filter(|r| r.kind == RecKind::PromoteYouth) {
        // A promotion takes a senior place: only one the squad plan has room for, read afresh
        // after each, so a boy never takes the place of somebody the squad needs.
        if !internal::may_promote(game, team_id, rec.player_id.as_deref()) {
            continue;
        }
        if confirm {
            game.delegation.propose(
                Duty::Youth,
                &date,
                rec.action.clone().into_proposal(),
                &rec.title_key,
                rec.params.clone(),
                &rec.reason_key,
            );
        } else if assistant::apply_action(game, team_id, &rec.action).is_ok() {
            log(
                game,
                Duty::Youth,
                "delegation.log.promoted",
                rec.params.clone(),
            );
        }
    }
}

impl RecAction {
    fn into_proposal(self) -> ProposalAction {
        match self {
            RecAction::PromoteYouth { player_id } => ProposalAction::PromoteYouth { player_id },
            _ => unreachable!("only promotions are proposed"),
        }
    }
}

/// Fills vacant posts with the best affordable free agent, and proposes upgrades.
fn recruitment(game: &mut Game, team_id: &str, assistant_id: &str, rating: f64) {
    let reputation = game
        .teams
        .iter()
        .find(|t| t.id == team_id)
        .map_or(0, |t| t.reputation);
    let today = stamp(game);
    for status in market::structure(game, team_id) {
        if !status.is_vacant() {
            continue;
        }
        let mut candidates: Vec<&Staff> = game
            .staff
            .iter()
            .filter(|s| s.team_id.is_none() && s.post() == status.post)
            .filter(|s| {
                market::hire_blocker(game, team_id, &s.id, market::asking_wage(s, reputation))
                    .is_none()
            })
            .collect();
        candidates.sort_by(|a, b| {
            perceived(rating, assistant_id, b)
                .total_cmp(&perceived(rating, assistant_id, a))
                .then(a.id.cmp(&b.id))
        });
        let Some(choice) = candidates.first() else {
            continue;
        };
        let (id, name, wage) = (
            choice.id.clone(),
            choice.display_name.clone(),
            market::asking_wage(choice, reputation),
        );
        let params = vec![
            param("name", &name),
            param("post", format!("{:?}", status.post)),
            param("wage", wage),
        ];
        let authorization = authorize_in_books(
            &game.delegation,
            Duty::StaffRecruitment,
            Spend::StaffContract {
                weekly_wage: wage,
                years: 2,
            },
            &books_of(game, team_id),
            0,
        );
        if authorization != Authorization::Auto {
            game.delegation.propose(
                Duty::StaffRecruitment,
                &today,
                ProposalAction::HireStaff {
                    staff_id: id,
                    wage,
                    years: 2,
                },
                "delegation.proposal.hire",
                params,
                reason_key(authorization, "delegation.reason.vacancy"),
            );
        } else if market::hire(game, team_id, &id, wage, 2).is_ok() {
            log(game, Duty::StaffRecruitment, "delegation.log.hired", params);
        }
    }
    // Upgrades are always the manager's call: the assistant never dismisses anyone by himself.
    for status in market::structure(game, team_id) {
        let members: Vec<&Staff> = team_staff(game, team_id)
            .into_iter()
            .filter(|s| s.post() == status.post)
            .collect();
        let Some(worst) = members.iter().min_by_key(|s| (s.overall(), s.id.clone())) else {
            continue;
        };
        if status.has_room() {
            continue;
        }
        let best_free = game
            .staff
            .iter()
            .filter(|s| s.team_id.is_none() && s.post() == status.post)
            .filter(|s| s.overall() >= worst.overall().saturating_add(UPGRADE_MARGIN))
            .filter(|s| {
                i64::from(market::asking_wage(s, reputation))
                    <= market::staff_headroom(game, team_id) + i64::from(worst.wage)
            })
            .max_by(|a, b| a.overall().cmp(&b.overall()).then(b.id.cmp(&a.id)));
        if let Some(candidate) = best_free {
            let params = vec![
                param("name", &candidate.display_name),
                param("replaces", &worst.display_name),
                param("ovr", candidate.overall()),
                param("current", worst.overall()),
            ];
            let wage = market::asking_wage(candidate, reputation);
            let action = ProposalAction::ReleaseStaff {
                staff_id: worst.id.clone(),
            };
            let hire = ProposalAction::HireStaff {
                staff_id: candidate.id.clone(),
                wage,
                years: 2,
            };
            let (a, h) = (action, hire);
            game.delegation.propose(
                Duty::StaffRecruitment,
                &today,
                a,
                "delegation.proposal.upgradeRelease",
                params.clone(),
                "delegation.reason.upgrade",
            );
            game.delegation.propose(
                Duty::StaffRecruitment,
                &today,
                h,
                "delegation.proposal.upgradeHire",
                params,
                "delegation.reason.upgrade",
            );
        }
    }
}

/// Renews good members whose contracts are running out.
fn renewals(game: &mut Game, team_id: &str, assistant_id: &str, rating: f64) {
    let reputation = game
        .teams
        .iter()
        .find(|t| t.id == team_id)
        .map_or(0, |t| t.reputation);
    let today = stamp(game);
    let ending: Vec<(String, String, u32)> = team_staff(game, team_id)
        .into_iter()
        .filter(|s| market::days_left(game, s).is_some_and(|d| d <= RENEWAL_LEAD_DAYS))
        .filter(|s| perceived(rating, assistant_id, s) >= f64::from(RENEWAL_FLOOR))
        .map(|s| {
            (
                s.id.clone(),
                s.display_name.clone(),
                market::renewal_ask(s, reputation),
            )
        })
        .collect();
    for (id, name, ask) in ending {
        let years = 2;
        let params = vec![
            param("name", &name),
            param("wage", ask),
            param("years", years),
        ];
        let authorization = authorize_in_books(
            &game.delegation,
            Duty::StaffRenewals,
            Spend::StaffContract {
                weekly_wage: ask,
                years,
            },
            &books_of(game, team_id),
            0,
        );
        if authorization != Authorization::Auto {
            game.delegation.propose(
                Duty::StaffRenewals,
                &today,
                ProposalAction::RenewStaff {
                    staff_id: id,
                    wage: ask,
                    years,
                },
                "delegation.proposal.renew",
                params,
                reason_key(authorization, "delegation.reason.contractEnding"),
            );
        } else if market::negotiate_renewal(game, team_id, &id, ask, years)
            .is_ok_and(|r| r == OfferResponse::Accepted)
        {
            log(game, Duty::StaffRenewals, "delegation.log.renewed", params);
        }
    }
}

fn expire_proposals(game: &mut Game) {
    let today = date(game);
    game.delegation.proposals.retain(|p| {
        NaiveDate::parse_from_str(&p.created, "%Y-%m-%d")
            .is_ok_and(|c| (today - c).num_days() <= PROPOSAL_LIFETIME_DAYS)
    });
}

/// What each duty remembers of a refusal, so that it does not ask again at once.
fn note_declined(game: &mut Game, action: &ProposalAction) {
    match action {
        ProposalAction::SignPlayer { player_id, .. }
        | ProposalAction::LoanPlayer { player_id, .. } => {
            recruiting::on_declined(game, player_id);
        }
        ProposalAction::AcceptOffer { player_id, .. }
        | ProposalAction::CounterOffer { player_id, .. }
        | ProposalAction::ListForSale { player_id } => {
            offers::on_declined(game, player_id);
        }
        ProposalAction::RegisterPlayer { player_id }
        | ProposalAction::ReleaseReturnPlace { player_id }
        | ProposalAction::PromoteYouth { player_id } => {
            internal::on_declined(game, player_id);
        }
        ProposalAction::SetTraining { .. } => training::on_load_declined(game),
        _ => {}
    }
}

/// Carries out a proposal the manager agreed to, through the same path the manager would use.
fn carry_out(game: &mut Game, team_id: &str, action: &ProposalAction) -> Result<(), String> {
    match action {
        ProposalAction::HireStaff {
            staff_id,
            wage,
            years,
        } => market::hire(game, team_id, staff_id, *wage, *years),
        ProposalAction::RenewStaff {
            staff_id,
            wage,
            years,
        } => market::negotiate_renewal(game, team_id, staff_id, *wage, *years).and_then(|r| {
            if r == OfferResponse::Accepted {
                Ok(())
            } else {
                Err("be.error.staff.offerRefused".to_string())
            }
        }),
        ProposalAction::ReleaseStaff { staff_id } => {
            market::release(game, team_id, staff_id).map(|_| ())
        }
        ProposalAction::SetTraining { focus, intensity } => assistant::apply_action(
            game,
            team_id,
            &RecAction::SetTraining {
                focus: focus.clone(),
                intensity: intensity.clone(),
            },
        ),
        ProposalAction::PromoteYouth { player_id } => assistant::apply_action(
            game,
            team_id,
            &RecAction::PromoteYouth {
                player_id: player_id.clone(),
            },
        ),
        ProposalAction::SendScout {
            scout_id,
            player_id,
        } => crate::scouting::send_scout(game, scout_id, player_id),
        ProposalAction::RenewPlayer {
            player_id,
            wage,
            years,
        } => squad::renew_player(game, team_id, player_id, *wage, *years),
        ProposalAction::RestPlayers { .. } => Ok(()),
        ProposalAction::SignPlayer {
            player_id,
            fee,
            wage,
            years,
        } => recruiting::sign_approved(game, player_id, *fee, *wage, *years),
        ProposalAction::AcceptOffer {
            player_id,
            offer_id,
            fee,
        } => offers::accept_approved(game, player_id, offer_id, *fee),
        ProposalAction::CounterOffer {
            player_id,
            offer_id,
            fee,
        } => offers::counter_approved(game, player_id, offer_id, *fee),
        ProposalAction::ListForSale { player_id } => listing::list_approved(game, player_id),
        ProposalAction::RegisterPlayer { player_id } => {
            internal::register_approved(game, team_id, player_id)
        }
        ProposalAction::ReleaseReturnPlace { player_id } => {
            internal::release_approved(game, team_id, player_id)
        }
        ProposalAction::LoanPlayer {
            player_id,
            wage_contribution_pct,
            end_date,
        } => loans::borrow_approved(game, player_id, end_date, *wage_contribution_pct),
    }
}

/// The manager answers a proposal. Accepting carries it out through the ordinary rules, so it
/// can still fail (the budget changed, the member signed elsewhere); a failed proposal is
/// dropped and the error returned.
pub fn resolve_proposal(game: &mut Game, proposal_id: &str, accept: bool) -> Result<(), String> {
    let team_id = user_team(game).ok_or("be.error.noTeamAssigned")?;
    let index = game
        .delegation
        .proposals
        .iter()
        .position(|p| p.id == proposal_id)
        .ok_or("be.error.delegation.proposalNotFound")?;
    let proposal = game.delegation.proposals.remove(index);
    if !accept {
        note_declined(game, &proposal.action);
        record(
            game,
            proposal.duty,
            &proposal.title_key,
            proposal.params,
            DecisionOutcome::Declined,
        );
        return Ok(());
    }
    let result = carry_out(game, &team_id, &proposal.action);
    if result.is_ok() {
        if matches!(proposal.action, ProposalAction::SetTraining { .. }) {
            training::on_load_approved(game, &team_id);
        }
        record(
            game,
            proposal.duty,
            &format!("{}.accepted", proposal.title_key),
            proposal.params,
            DecisionOutcome::Approved,
        );
    }
    result
}

#[cfg(test)]
mod tests {
    use super::super::assistant::tests::{game, staff_member};
    use super::*;
    use domain::delegation::DelegationMode;
    use domain::player::SquadRole;
    use domain::team::{TrainingFocus, TrainingIntensity};

    fn delegate(g: &mut Game, duty: Duty, confirm: bool) {
        g.delegation.set(duty, true, confirm);
    }

    /// Given a club with 5 000 000 in cash and in its transfer budget, which has agreed to buy a
    ///   player for 2 000 000 and waits for the window to open
    /// When the assistant's books are read
    /// Then the cash he may spend is what is left once that deal is paid, 3 000 000: his wage
    ///      room already reads the agreed deal, and a second purchase must not be allowed to
    ///      promise the same money.
    #[test]
    fn the_assistants_transfer_cash_is_what_agreed_deals_leave() {
        let mut g = game(Some(60), 5);
        g.teams[0].finance = 5_000_000;
        g.teams[0].transfer_budget = 5_000_000;
        g.players
            .iter_mut()
            .find(|p| p.team_id.as_deref() == Some("team2"))
            .expect("a player of the other club")
            .transfer_offers
            .push(
                serde_json::from_value(serde_json::json!({
                    "id": "agreed", "from_team_id": "team1", "fee": 2_000_000,
                    "wage_offered": 0, "status": "PendingRegistration", "date": "2026-07-20",
                    "registration_date": "2027-01-01"
                }))
                .unwrap(),
            );

        assert_eq!(books_of(&g, "team1").transfer_cash, 3_000_000);
    }

    #[test]
    fn nothing_happens_when_nothing_is_delegated() {
        let mut g = game(Some(80), 1);
        g.staff.retain(|s| s.post() != StaffPost::Physio);
        run_after_day(&mut g);
        assert!(g.delegation.log.is_empty());
        assert!(g.delegation.proposals.is_empty());
        assert!(!g.staff.iter().any(|s| s.post() == StaffPost::Physio));
    }

    #[test]
    fn nothing_runs_without_an_assistant() {
        let mut g = game(None, 1);
        delegate(&mut g, Duty::StaffRecruitment, false);
        let mut free = staff_member("free", StaffPost::AssistantManager, 70, "x");
        free.team_id = None;
        g.staff.push(free);
        run_after_day(&mut g);
        assert!(
            g.staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .is_none()
        );
    }

    #[test]
    fn delegated_recruitment_fills_a_vacancy_without_asking() {
        let mut g = game(Some(80), 6);
        g.staff.retain(|s| s.post() != StaffPost::Physio);
        let mut free = staff_member("free", StaffPost::Physio, 70, "x");
        free.team_id = None;
        g.staff.push(free);
        delegate(&mut g, Duty::StaffRecruitment, false);
        run_after_day(&mut g);
        assert_eq!(
            g.staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .as_deref(),
            Some("team1")
        );
        assert_eq!(g.delegation.log.len(), 1);
        assert_eq!(g.delegation.log[0].duty, Duty::StaffRecruitment);
    }

    #[test]
    fn with_confirmation_the_vacancy_becomes_a_proposal_the_manager_decides() {
        let mut g = game(Some(80), 6);
        g.staff.retain(|s| s.post() != StaffPost::Physio);
        let mut free = staff_member("free", StaffPost::Physio, 70, "x");
        free.team_id = None;
        g.staff.push(free);
        delegate(&mut g, Duty::StaffRecruitment, true);
        run_after_day(&mut g);
        assert!(
            g.staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .is_none()
        );
        assert_eq!(g.delegation.proposals.len(), 1);
        let id = g.delegation.proposals[0].id.clone();

        // A refusal leaves everything as it was.
        let mut refused = g.clone();
        resolve_proposal(&mut refused, &id, false).unwrap();
        assert!(refused.delegation.proposals.is_empty());
        assert!(
            refused
                .staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .is_none()
        );

        // An acceptance hires through the ordinary rules.
        resolve_proposal(&mut g, &id, true).unwrap();
        assert_eq!(
            g.staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .as_deref(),
            Some("team1")
        );
        assert!(g.delegation.proposals.is_empty());
    }

    #[test]
    fn a_duty_runs_once_per_period() {
        let mut g = game(Some(80), 6);
        delegate(&mut g, Duty::Youth, false);
        let mut kid = domain::player::Player {
            ..g.players[0].clone()
        };
        kid.id = "kid".into();
        kid.squad_role = SquadRole::Youth;
        kid.date_of_birth = "2007-01-01".into();
        kid.ovr = 70;
        g.players.push(kid);
        run_after_day(&mut g);
        assert_eq!(
            g.players.iter().find(|p| p.id == "kid").unwrap().squad_role,
            SquadRole::Senior
        );
        let runs = g.delegation.last_run.len();
        // The next day it is not due again.
        g.clock.current_date += chrono::Duration::days(1);
        g.delegation.log.clear();
        run_after_day(&mut g);
        assert_eq!(g.delegation.last_run.len(), runs);
        assert!(g.delegation.log.is_empty());
    }

    #[test]
    fn delegated_renewals_renew_a_good_member_and_leave_a_poor_one() {
        let mut g = game(Some(80), 6);
        let mut good = staff_member("good", StaffPost::Scout, 70, "team1");
        good.contract_end = Some("2026-09-01".into());
        let mut poor = staff_member("poor", StaffPost::Scout, 10, "team1");
        poor.contract_end = Some("2026-09-01".into());
        g.staff.push(good);
        g.staff.push(poor);
        delegate(&mut g, Duty::StaffRenewals, false);
        run_after_day(&mut g);
        let good = g.staff.iter().find(|s| s.id == "good").unwrap();
        assert!(good.contract_end.as_deref().unwrap() > "2027-01-01");
        let poor = g.staff.iter().find(|s| s.id == "poor").unwrap();
        assert_eq!(poor.contract_end.as_deref(), Some("2026-09-01"));
    }

    #[test]
    fn delegated_match_preparation_rests_the_injured_starter_the_day_before() {
        let mut g = game(Some(80), 1);
        g.players.iter_mut().find(|p| p.id == "s11").unwrap().ovr = 68;
        g.players.iter_mut().find(|p| p.id == "s0").unwrap().injury =
            Some(domain::player::Injury {
                name: "x".into(),
                days_remaining: 10,
            });
        delegate(&mut g, Duty::MatchPreparation, false);
        run_after_day(&mut g);
        assert!(!g.teams[0].starting_xi_ids.contains(&"s0".to_string()));
        assert!(g.teams[0].starting_xi_ids.contains(&"s11".to_string()));
    }

    #[test]
    fn delegated_training_follows_the_assistants_plan_and_orders_recovery_when_the_eleven_is_spent()
    {
        let mut g = game(Some(80), 6);
        delegate(&mut g, Duty::Training, false);
        for p in g
            .players
            .iter_mut()
            .filter(|p| p.team_id.as_deref() == Some("team1"))
        {
            p.condition = 5;
        }
        g.teams[0].training_focus = TrainingFocus::Attacking;
        g.teams[0].training_intensity = TrainingIntensity::High;
        run_training(&mut g, 1);
        assert_eq!(g.teams[0].training_focus, TrainingFocus::Recovery);
        assert_eq!(g.teams[0].training_intensity, TrainingIntensity::Low);
    }

    #[test]
    fn delegated_scouting_sends_an_idle_scout_after_a_player() {
        let mut g = game(Some(80), 6);
        let mut scout = staff_member("scout1", StaffPost::Scout, 70, "team1");
        scout.wage = 500;
        g.staff.retain(|s| s.post() != StaffPost::Scout);
        g.staff.push(scout);
        g.teams[0].transfer_budget = 10_000_000;
        for p in g
            .players
            .iter_mut()
            .filter(|p| p.team_id.as_deref() == Some("team2"))
        {
            p.date_of_birth = "2005-01-01".into();
            p.market_value = 1_000_000;
            // The test squad has no forwards: that is the gap the scout is sent to fill.
            p.natural_position = domain::player::Position::Striker;
        }
        delegate(&mut g, Duty::Scouting, false);
        run_after_day(&mut g);
        assert_eq!(g.scouting_assignments.len(), 1);
        assert_eq!(g.scouting_assignments[0].scout_id, "scout1");
    }

    /// Given a club whose only "Scout"-role staff member is a recruitment analyst
    /// When the assistant runs delegated scouting on a day with a clear gap to fill
    /// Then no assignment is made: an analyst cannot be sent on a scouting job, the same rule the
    /// manager's own Scout button follows.
    #[test]
    fn delegated_scouting_never_sends_an_analyst() {
        let mut g = game(Some(80), 6);
        let mut analyst = staff_member("analyst1", StaffPost::Analyst, 70, "team1");
        analyst.wage = 500;
        g.staff
            .retain(|s| s.post() != StaffPost::Scout && s.post() != StaffPost::Analyst);
        g.staff.push(analyst);
        g.teams[0].transfer_budget = 10_000_000;
        for p in g
            .players
            .iter_mut()
            .filter(|p| p.team_id.as_deref() == Some("team2"))
        {
            p.date_of_birth = "2005-01-01".into();
            p.market_value = 1_000_000;
            p.natural_position = domain::player::Position::Striker;
        }
        delegate(&mut g, Duty::Scouting, false);
        run_after_day(&mut g);
        assert!(g.scouting_assignments.is_empty());
    }

    /// A club with one idle scout and two candidate targets of the same public standing, the one
    /// with the far higher hidden potential listed first by id.
    fn club_with_one_scout_and_two_prospects() -> (Game, String, String) {
        let mut g = game(Some(80), 6);
        let mut scout = staff_member("scout1", StaffPost::Scout, 70, "team1");
        scout.wage = 500;
        g.staff.retain(|s| s.post() != StaffPost::Scout);
        g.staff.push(scout);
        g.teams[0].transfer_budget = 10_000_000;
        for p in g
            .players
            .iter_mut()
            .filter(|p| p.team_id.as_deref() == Some("team2"))
        {
            p.date_of_birth = "2006-01-01".into();
            p.market_value = 1_000_000;
            p.natural_position = domain::player::Position::Striker;
            p.ovr = 50;
            p.potential = 50;
        }
        let ids: Vec<String> = g
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some("team2"))
            .map(|p| p.id.clone())
            .take(2)
            .collect();
        (g, ids[0].clone(), ids[1].clone())
    }

    /// Given two prospects, one rated 64 with a hidden ceiling of 99 and one rated 65 with none
    ///   (close enough that a squad model reading the ceiling would prefer the first)
    /// When the scouting duty picks whom to send the scout to
    /// Then it goes by what the club can see, the 65: the in-charge does not read hidden potential.
    #[test]
    fn the_scouting_duty_ranks_by_the_public_rating_not_the_hidden_potential() {
        let (mut g, hidden_gem, solid) = club_with_one_scout_and_two_prospects();
        for (id, ovr, potential) in [(&hidden_gem, 64, 99), (&solid, 65, 65)] {
            let p = g.players.iter_mut().find(|p| &p.id == id).unwrap();
            p.ovr = ovr;
            p.potential = potential;
        }
        delegate(&mut g, Duty::Scouting, false);
        scouting::run(&mut g, "team1", 80.0);
        assert_eq!(g.scouting_assignments.len(), 1);
        assert_eq!(g.scouting_assignments[0].player_id, solid);
    }

    /// Given a free agent rated far above the one other candidate (whose market value is also far
    ///   above the club's budget, which a free agent's is irrelevant to: he costs no fee)
    /// When the scouting duty runs with an idle scout
    /// Then the scout goes to the free agent: a player with no club is as much a target as one with
    ///   a club, and until now was never looked at, so no assistant could ever know one to sign.
    #[test]
    fn the_scouting_duty_sends_the_scout_to_a_free_agent_worth_a_look() {
        let (mut g, free_agent, other) = club_with_one_scout_and_two_prospects();
        {
            let p = g.players.iter_mut().find(|p| p.id == free_agent).unwrap();
            p.team_id = None;
            p.ovr = 80;
            p.market_value = 50_000_000;
        }
        g.players.iter_mut().find(|p| p.id == other).unwrap().ovr = 40;
        delegate(&mut g, Duty::Scouting, false);
        scouting::run(&mut g, "team1", 80.0);
        assert_eq!(g.scouting_assignments.len(), 1);
        assert_eq!(g.scouting_assignments[0].player_id, free_agent);
    }

    /// Given a retired player with no club, rated above everybody
    /// When the scouting duty runs with an idle scout
    /// Then the scout is sent to somebody else: only a player a club could actually sign counts as
    ///   free, and he cannot be signed.
    #[test]
    fn the_scouting_duty_never_sends_a_scout_after_a_retired_player() {
        let (mut g, retired, _) = club_with_one_scout_and_two_prospects();
        {
            let p = g.players.iter_mut().find(|p| p.id == retired).unwrap();
            p.team_id = None;
            p.retired = true;
            p.ovr = 99;
        }
        delegate(&mut g, Duty::Scouting, false);
        scouting::run(&mut g, "team1", 80.0);
        assert_eq!(g.scouting_assignments.len(), 1);
        assert_ne!(g.scouting_assignments[0].player_id, retired);
    }

    /// Given a made-up national-squad filler (no club, never a free agent a club could sign), rated
    ///   above everybody
    /// When the scouting duty runs with an idle scout
    /// Then the scout is sent to somebody else: "has no club" is not the same as "is on the free
    ///   market".
    #[test]
    fn the_scouting_duty_never_sends_a_scout_after_a_national_squad_filler() {
        let (mut g, filler, _) = club_with_one_scout_and_two_prospects();
        {
            let p = g.players.iter_mut().find(|p| p.id == filler).unwrap();
            p.team_id = None;
            p.id = format!("{}{}", domain::player::NATIONAL_POOL_ID_PREFIX, p.id);
            p.ovr = 99;
        }
        let filler = format!("{}{}", domain::player::NATIONAL_POOL_ID_PREFIX, filler);
        delegate(&mut g, Duty::Scouting, false);
        scouting::run(&mut g, "team1", 80.0);
        assert_eq!(g.scouting_assignments.len(), 1);
        assert_ne!(g.scouting_assignments[0].player_id, filler);
    }

    /// Given a player on the manager's shortlist with no report, and a better-rated candidate
    /// When the scouting duty runs
    /// Then the scout goes to the shortlisted player first: the manager asked for him.
    #[test]
    fn the_scouting_duty_follows_the_managers_shortlist_first() {
        let (mut g, a, b) = club_with_one_scout_and_two_prospects();
        g.players.iter_mut().find(|p| p.id == a).unwrap().ovr = 80;
        g.players.iter_mut().find(|p| p.id == b).unwrap().ovr = 40;
        crate::scouting_dossier::shortlist_add(&mut g, &b).unwrap();
        delegate(&mut g, Duty::Scouting, false);
        scouting::run(&mut g, "team1", 80.0);
        assert_eq!(g.scouting_assignments[0].player_id, b);
    }

    /// Given reports the manager already has and a duty that has never reviewed any
    /// When the scouting duty first runs
    /// Then it shortlists nobody (they are not new to him) and starts reviewing from today.
    #[test]
    fn the_first_review_does_not_reach_back_over_reports_already_read() {
        use crate::scouting_dossier::{Range, ScoutReport};
        let (mut g, star, _) = club_with_one_scout_and_two_prospects();
        {
            let p = g.players.iter_mut().find(|p| p.id == star).unwrap();
            p.ovr = 95;
            p.market_value = 1_000;
        }
        g.scouting_dossier.reports.push(ScoutReport {
            player_id: star.clone(),
            scout_id: "scout1".into(),
            scout_name: "S".into(),
            scouted_on: "2026-08-01".into(),
            judging_ability: 80,
            judging_potential: 80,
            reports: 1,
            ability: Range { low: 92, high: 98 },
            potential: None,
            age: 20,
            strengths: vec![],
            weaknesses: vec![],
        });
        delegate(&mut g, Duty::Scouting, false);
        scouting::run(&mut g, "team1", 80.0);
        assert!(!g.scouting_dossier.is_shortlisted(&star));
        assert!(!g.scouting_dossier.delegate_reviewed_through.is_empty());
    }

    /// Given a report on a player who would start for the side at a price the club can pay
    /// When the scouting duty runs twice, with the manager taking him off the shortlist between
    /// Then he is shortlisted once, with a log line, and not put back: a report is judged once.
    #[test]
    fn a_report_is_judged_once_and_a_removal_is_respected() {
        use crate::scouting_dossier::{Range, ScoutReport};
        let (mut g, star, _) = club_with_one_scout_and_two_prospects();
        g.staff.retain(|s| {
            s.role != domain::staff::StaffRole::Scout || s.team_id.as_deref() != Some("team1")
        });
        {
            let p = g.players.iter_mut().find(|p| p.id == star).unwrap();
            p.ovr = 95;
            p.potential = 95;
            p.market_value = 1_000;
        }
        g.scouting_dossier.reports.push(ScoutReport {
            player_id: star.clone(),
            scout_id: "scout1".into(),
            scout_name: "S".into(),
            scouted_on: "2026-08-01".into(),
            judging_ability: 80,
            judging_potential: 80,
            reports: 1,
            ability: Range { low: 92, high: 98 },
            potential: Some(Range { low: 92, high: 98 }),
            age: 20,
            strengths: vec![],
            weaknesses: vec![],
        });
        g.scouting_dossier.delegate_reviewed_through = "2026-07-31".into();
        delegate(&mut g, Duty::Scouting, false);
        scouting::run(&mut g, "team1", 80.0);
        assert!(
            g.scouting_dossier.is_shortlisted(&star),
            "a star at a fair price is shortlisted"
        );
        assert!(
            g.delegation
                .log
                .iter()
                .any(|e| e.title_key == "delegation.log.scoutShortlisted")
        );

        crate::scouting_dossier::shortlist_remove(&mut g, &star).unwrap();
        scouting::run(&mut g, "team1", 80.0);
        assert!(
            !g.scouting_dossier.is_shortlisted(&star),
            "the manager's removal stands"
        );
    }

    /// Given a duty that acts alone within the manager's ceilings (not Total authority) and a limit
    /// below the asking wage, when the recruitment duty runs, then the vacancy is proposed, not
    /// filled: the assistant signs nothing above a limit.
    #[test]
    fn a_hire_above_the_wage_limit_is_proposed_when_the_duty_acts_within_ceilings() {
        let mut g = game(Some(80), 6);
        g.delegation.apply_mode(DelegationMode::Full);
        g.delegation.limits.finance_bound = false;
        g.delegation.limits.max_staff_wage = 100;
        g.staff.retain(|s| s.post() != StaffPost::Physio);
        let mut free = staff_member("free", StaffPost::Physio, 70, "x");
        free.team_id = None;
        g.staff.push(free);
        run_after_day(&mut g);
        assert!(
            g.staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .is_none()
        );
        // The hire is the one proposal of the staff duty; other duties may have their own.
        let hires: Vec<_> = g
            .delegation
            .proposals
            .iter()
            .filter(|p| p.duty == Duty::StaffRecruitment)
            .collect();
        assert_eq!(hires.len(), 1);
        assert_eq!(hires[0].reason_key, "delegation.reason.aboveLimit");
    }

    /// Given the same vacancy under Total authority and a wage the old ceiling forbids but the staff
    /// budget can carry, when the recruitment duty runs, then the assistant hires him himself.
    #[test]
    fn under_total_authority_a_hire_within_the_staff_budget_is_made_without_asking() {
        let mut g = game(Some(80), 6);
        g.delegation.apply_mode(DelegationMode::Full);
        g.delegation.limits.max_staff_wage = 100;
        g.staff.retain(|s| s.post() != StaffPost::Physio);
        let mut free = staff_member("free", StaffPost::Physio, 70, "x");
        free.team_id = None;
        g.staff.push(free);
        g.teams[0].wage_budget = 50_000_000;
        run_after_day(&mut g);
        assert_eq!(
            g.staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .as_deref(),
            Some("team1")
        );
        assert!(
            g.delegation
                .proposals
                .iter()
                .all(|p| p.duty != Duty::StaffRecruitment)
        );
    }

    /// Given the manager answers proposals, when he accepts one and declines another, then the
    /// history records each answer with its outcome.
    #[test]
    fn the_history_records_what_the_manager_answered() {
        let mut g = game(Some(80), 6);
        g.delegation.apply_mode(DelegationMode::Approval);
        let required: Vec<StaffPost> = StaffPost::ALL
            .iter()
            .copied()
            .filter(|p| p.required() > 0 && *p != StaffPost::AssistantManager)
            .take(2)
            .collect();
        g.staff.retain(|s| !required.contains(&s.post()));
        for (id, post) in ["p", "a"].into_iter().zip(required) {
            let mut free = staff_member(id, post, 70, "x");
            free.team_id = None;
            g.staff.push(free);
        }
        run_after_day(&mut g);
        let ids: Vec<String> = g
            .delegation
            .proposals
            .iter()
            .map(|p| p.id.clone())
            .collect();
        assert!(ids.len() >= 2, "{ids:?}");
        resolve_proposal(&mut g, &ids[0], true).unwrap();
        resolve_proposal(&mut g, &ids[1], false).unwrap();
        let outcomes: Vec<DecisionOutcome> = g.delegation.log.iter().map(|e| e.outcome).collect();
        assert_eq!(
            outcomes,
            vec![DecisionOutcome::Approved, DecisionOutcome::Declined]
        );
    }

    /// Given full delegation switched back to manual and on again, when days pass, then the
    /// assistant acts only while the manager has handed duties over.
    #[test]
    fn switching_between_manual_and_full_delegation_takes_effect_at_once() {
        let mut g = game(Some(80), 6);
        g.staff.retain(|s| s.post() != StaffPost::Physio);
        let mut free = staff_member("free", StaffPost::Physio, 70, "x");
        free.team_id = None;
        g.staff.push(free);
        g.delegation.apply_mode(DelegationMode::Full);
        g.delegation.apply_mode(DelegationMode::Manual);
        run_after_day(&mut g);
        assert!(
            g.staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .is_none()
        );
        assert!(g.delegation.log.is_empty());
        g.delegation.apply_mode(DelegationMode::Full);
        run_after_day(&mut g);
        assert_eq!(
            g.staff
                .iter()
                .find(|s| s.id == "free")
                .unwrap()
                .team_id
                .as_deref(),
            Some("team1")
        );
    }

    /// Given a fortnight of delegated decisions, when it is over, then the manager gets one
    /// digest, and not a second one the next day.
    #[test]
    fn a_fortnight_of_decisions_makes_one_digest() {
        let mut g = game(Some(80), 6);
        g.delegation.apply_mode(DelegationMode::Full);
        log(
            &mut g,
            Duty::Training,
            "delegation.log.recoveryOrdered",
            vec![],
        );
        let digests = |g: &Game| {
            g.messages
                .iter()
                .filter(|m| m.id.starts_with("assistant_digest_"))
                .count()
        };
        run_after_day(&mut g);
        assert_eq!(digests(&g), 1);
        g.clock.current_date += chrono::Duration::days(1);
        log(
            &mut g,
            Duty::Training,
            "delegation.log.recoveryOrdered",
            vec![],
        );
        run_after_day(&mut g);
        assert_eq!(digests(&g), 1, "no second digest inside the fortnight");
        g.clock.current_date += chrono::Duration::days(14);
        run_after_day(&mut g);
        assert_eq!(digests(&g), 2);
    }

    /// Given proposals that stay unanswered for days, when each day ends, then the manager is
    /// reminded at most every three days.
    #[test]
    fn waiting_proposals_do_not_nag_every_day() {
        let mut g = game(Some(80), 6);
        g.delegation.apply_mode(DelegationMode::Approval);
        g.staff.retain(|s| s.post() != StaffPost::Physio);
        let mut free = staff_member("free", StaffPost::Physio, 70, "x");
        free.team_id = None;
        g.staff.push(free);
        for _ in 0..6 {
            run_after_day(&mut g);
            g.clock.current_date += chrono::Duration::days(1);
        }
        let reminders = g
            .messages
            .iter()
            .filter(|m| m.id.starts_with("assistant_proposals_"))
            .count();
        assert_eq!(reminders, 2);
    }

    /// Given duties handed over and an assistant who has left, when a day ends, then the
    /// manager is told once, and nothing is done in the meantime.
    #[test]
    fn an_assistant_who_leaves_is_missed_once() {
        let mut g = game(None, 6);
        g.delegation.apply_mode(DelegationMode::Full);
        run_after_day(&mut g);
        run_after_day(&mut g);
        let notices = g
            .messages
            .iter()
            .filter(|m| m.id.starts_with("assistant_missing_"))
            .count();
        assert_eq!(notices, 1);
        assert!(g.delegation.log.is_empty());
    }

    /// Given full delegation, when a match season rolls into the next one, then the settings,
    /// limits and history are untouched by the rollover.
    #[test]
    fn delegation_settings_survive_a_json_round_trip_with_limits_and_history() {
        let mut g = game(Some(80), 6);
        g.delegation.apply_mode(DelegationMode::Full);
        g.delegation.limits.max_staff_wage = 1_234;
        log(&mut g, Duty::Lineup, "delegation.log.lineupChosen", vec![]);
        let json = serde_json::to_string(&g).unwrap();
        let back: Game = serde_json::from_str(&json).unwrap();
        assert_eq!(back.delegation, g.delegation);
        assert_eq!(back.delegation.mode(), DelegationMode::Full);
    }

    #[test]
    fn the_delegation_state_survives_a_json_round_trip() {
        let mut g = game(Some(80), 6);
        delegate(&mut g, Duty::Scouting, false);
        g.delegation.mark_run(Duty::Scouting, "2026-08-01");
        let json = serde_json::to_string(&g.delegation).unwrap();
        let back: domain::delegation::DelegationState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, g.delegation);
    }

    // --- Wages of deals that are agreed and waiting to register ------------------------------

    /// Room for 28,120 a week under the wage budget, as in the P4.6 finding.
    const ROOM: i64 = 28_120;

    fn club_with_room() -> Game {
        let mut g = game(Some(80), 1);
        let bill = crate::finances::calc_wages(&g, "team1");
        g.teams[0].wage_budget = bill + ROOM;
        g
    }

    /// An agreed purchase of `player_id` by team1 at `wage` a week, waiting for its date.
    fn agree_purchase(g: &mut Game, player_id: &str, wage: u32) {
        let player = g.players.iter_mut().find(|p| p.id == player_id).unwrap();
        crate::transfers::upsert_transfer_offer(
            player,
            "team1",
            1_000_000,
            domain::player::TransferOfferStatus::PendingRegistration,
            "2026-08-01",
            None,
            1,
            None,
            Some("2026-09-01".to_string()),
        );
        player
            .transfer_offers
            .last_mut()
            .unwrap()
            .terms
            .player_weekly_wage = wage;
    }

    fn wage_room(g: &Game) -> i64 {
        books_of(g, "team1").wage_room
    }

    fn authorisation_for(g: &Game, wage: u32) -> super::super::delegation_policy::Authorization {
        let mut g = g.clone();
        g.delegation.limits.finance_bound = true;
        g.delegation.set(Duty::PlayerRecruitment, true, false);
        super::super::delegation_policy::authorize_in_books(
            &g.delegation,
            Duty::PlayerRecruitment,
            super::super::delegation_policy::Spend::Transfer {
                fee: 0,
                weekly_wage: wage,
                years: 3,
            },
            &books_of(&g, "team1"),
            wage,
        )
    }

    /// Given a club with room for 28,120 a week and two deals it has agreed at 18,000 and 16,000
    /// that wait for their registration date
    /// When the assistant is asked whether the second may be made on his own
    /// Then he may not: the first has used the room, and the second becomes a proposal for the
    /// manager. Without the first agreed, the second goes through (the control).
    #[test]
    fn a_second_approach_is_judged_against_the_room_an_agreed_deal_has_left() {
        use super::super::delegation_policy::{Authorization, Reason};
        let mut g = club_with_room();
        assert_eq!(wage_room(&g), ROOM);
        assert_eq!(authorisation_for(&g, 16_000), Authorization::Auto);

        agree_purchase(&mut g, "o0", 18_000);
        assert_eq!(wage_room(&g), ROOM - 18_000);
        assert_eq!(
            authorisation_for(&g, 16_000),
            Authorization::NeedsApproval(Reason::BeyondTheClubsMeans)
        );

        agree_purchase(&mut g, "o1", 16_000);
        assert_eq!(
            wage_room(&g),
            0,
            "two deals together use more than the room"
        );
    }

    /// Given an agreed purchase whose terms name no wage (the buyer's standard terms)
    /// When the room is read
    /// Then the standard wage is reserved: a deal with no wage named is not a free one.
    #[test]
    fn a_deal_on_the_buyers_standard_terms_reserves_the_standard_wage() {
        let mut g = club_with_room();
        agree_purchase(&mut g, "o0", 0);
        assert!(
            wage_room(&g) < ROOM,
            "nothing was reserved for a deal on standard terms"
        );
    }

    /// Given an agreed deal that is then withdrawn, voided at registration, or rejected
    /// When the room is read
    /// Then it is back: a reservation lives only as long as the agreement.
    #[test]
    fn a_deal_that_falls_through_gives_its_wage_room_back() {
        use domain::player::TransferOfferStatus::{Rejected, Withdrawn};
        for ended in [Withdrawn, Rejected] {
            let mut g = club_with_room();
            agree_purchase(&mut g, "o0", 18_000);
            assert_eq!(wage_room(&g), ROOM - 18_000);
            let player = g.players.iter_mut().find(|p| p.id == "o0").unwrap();
            player.transfer_offers.last_mut().unwrap().status = ended.clone();
            assert_eq!(wage_room(&g), ROOM, "{ended:?}");
        }
    }

    /// Given an agreed deal that registers
    /// When the room is read afterwards
    /// Then the wage is counted once, in the bill, and not again as a reservation.
    #[test]
    fn a_deal_that_registers_is_counted_once() {
        let mut g = club_with_room();
        agree_purchase(&mut g, "o0", 18_000);
        let player = g.players.iter_mut().find(|p| p.id == "o0").unwrap();
        player.transfer_offers.last_mut().unwrap().status =
            domain::player::TransferOfferStatus::Accepted;
        player.team_id = Some("team1".to_string());
        player.stage_wage(18_000);
        let bill_without_him = crate::finances::calc_wages(&g, "team1") - 18_000;
        assert_eq!(
            wage_room(&g),
            (g.teams[0].wage_budget - bill_without_him - 18_000).max(0)
        );
        assert_eq!(wage_room(&g), ROOM - 18_000);
    }

    /// Given an agreed loan at half the player's wage, and a deal agreed by another club
    /// When team1's room is read
    /// Then the loan reserves its half and the other club's deal reserves nothing here.
    #[test]
    fn a_loan_reserves_its_share_and_another_clubs_deal_reserves_nothing() {
        let mut g = club_with_room();
        let loanee = g.players.iter_mut().find(|p| p.id == "o2").unwrap();
        loanee.stage_wage(10_000);
        crate::transfers::upsert_loan_offer(
            loanee,
            "team1",
            "team2",
            "2026-09-01",
            "2027-05-30",
            50,
            None,
            domain::player::LoanOfferStatus::PendingRegistration,
            "2026-08-01",
        );
        assert_eq!(wage_room(&g), ROOM - 5_000);
        // A purchase that another club (the player's own is team2's rival) has agreed.
        let other = g.players.iter_mut().find(|p| p.id == "o3").unwrap();
        crate::transfers::upsert_transfer_offer(
            other,
            "team2",
            1_000_000,
            domain::player::TransferOfferStatus::PendingRegistration,
            "2026-08-01",
            None,
            1,
            None,
            Some("2026-09-01".to_string()),
        );
        assert_eq!(wage_room(&g), ROOM - 5_000);
    }

    /// Given two agreed deals
    /// When the game is saved and loaded
    /// Then the room is the same: the reservation is derived from the offers, which are saved.
    #[test]
    fn the_reservation_survives_a_save() {
        let mut g = club_with_room();
        agree_purchase(&mut g, "o0", 18_000);
        agree_purchase(&mut g, "o1", 16_000);
        let reloaded: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
        assert_eq!(wage_room(&reloaded), wage_room(&g));
        assert_eq!(wage_room(&reloaded), 0);
    }
}
