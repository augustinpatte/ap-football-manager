//! Permanent transfers: bidding out, answering bids in, and the counter-offer rounds.
//!
//! Both directions share the negotiation machinery — the ceilings, the round counter and the
//! feedback the manager reads — so they sit together rather than being split by who started
//! the conversation.

use super::*;

pub(crate) fn incoming_interest_score(
    current_date: NaiveDate,
    player: &domain::player::Player,
) -> i32 {
    let mut score = 0;

    if player.transfer_listed {
        score += 30;
    }

    if let Some(days_remaining) = contract_days_remaining(current_date, player.contract_end()) {
        if days_remaining <= 60 {
            score += 40;
        } else if days_remaining <= 180 {
            score += 25;
        } else if days_remaining <= 365 {
            score += 10;
        }
    }

    if player.market_value >= 1_000_000 {
        score += 20;
    } else if player.market_value >= 500_000 {
        score += 10;
    }

    if player.morale <= 45 {
        score += 10;
    }

    score
}
pub(crate) fn suggested_incoming_fee(
    current_date: NaiveDate,
    player: &domain::player::Player,
) -> u64 {
    let mut multiplier: f64 = if player.transfer_listed { 0.9 } else { 1.0 };

    if let Some(days_remaining) = contract_days_remaining(current_date, player.contract_end()) {
        if days_remaining <= 60 {
            multiplier -= 0.15;
        } else if days_remaining <= 180 {
            multiplier -= 0.1;
        }
    }

    if player.morale <= 45 {
        multiplier -= 0.05;
    }

    let multiplier = multiplier.clamp(0.7, 1.05);
    ((player.market_value as f64) * multiplier).round() as u64
}
pub(crate) fn find_open_offer_from_club<'a>(
    player: &'a domain::player::Player,
    club_id: &str,
) -> Option<&'a domain::player::TransferOffer> {
    player
        .transfer_offers
        .iter()
        .find(|offer| offer.from_team_id == club_id && offer.status == TransferOfferStatus::Pending)
}
/// The negotiation `club_id` is in over this player: its live offer, or the one the owner refused
/// within [`REBID_COOLDOWN_DAYS`], which the next bid continues rather than starts over. The
/// incoming side's cooldown reads the same closed offers, so there is one rule.
pub(crate) fn latest_negotiation_with_club<'a>(
    player: &'a domain::player::Player,
    club_id: &str,
    today: NaiveDate,
) -> Option<&'a domain::player::TransferOffer> {
    if let Some(open) = find_open_offer_from_club(player, club_id) {
        return Some(open);
    }
    player
        .transfer_offers
        .iter()
        .filter(|offer| {
            offer.from_team_id == club_id
                && offer.status == TransferOfferStatus::Rejected
                && closed_within_cooldown(player, offer, today)
        })
        .max_by_key(|offer| {
            offer
                .closed_on
                .clone()
                .unwrap_or_else(|| offer.date.clone())
        })
}

/// What the bid panel shows of the user's negotiation over a player, from the same rule the next
/// bid is judged by ([`latest_negotiation_with_club`], [`talks_are_broken_off`]): the screen presents
/// this and holds no copy of the cooldown.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BidNegotiationStatus {
    /// The offer the next bid continues, or the broken-off talks; none when the next bid starts
    /// over at round one.
    pub offer_id: Option<String>,
    /// Whether the next bid continues that negotiation. False for broken-off talks (the owner
    /// refuses to talk) and when there is no negotiation.
    pub continues_talks: bool,
    /// For broken-off talks: the day the owner will talk again.
    #[serde(default)]
    pub talks_resume_on: Option<String>,
}

pub fn bid_negotiation_status(
    game: &Game,
    player_id: &str,
) -> Result<BidNegotiationStatus, String> {
    let user_team_id = game
        .manager
        .team_id
        .as_deref()
        .ok_or_else(|| "be.error.noTeamAssigned".to_string())?;
    let player = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .ok_or_else(|| "be.error.playerNotFound".to_string())?;
    let today = game.clock.current_date.date_naive();

    let offer = latest_negotiation_with_club(player, user_team_id, today);
    let broken_off = talks_are_broken_off(offer);
    let talks_resume_on = offer.filter(|_| broken_off).and_then(|offer| {
        let closed = offer.closed_on.as_deref().unwrap_or(&offer.date);
        NaiveDate::parse_from_str(closed, "%Y-%m-%d")
            .ok()
            .map(|day| {
                (day + Duration::days(REBID_COOLDOWN_DAYS))
                    .format("%Y-%m-%d")
                    .to_string()
            })
    });

    Ok(BidNegotiationStatus {
        offer_id: offer.map(|offer| offer.id.clone()),
        continues_talks: offer.is_some() && !broken_off,
        talks_resume_on,
    })
}

fn closed_within_cooldown(
    player: &domain::player::Player,
    offer: &domain::player::TransferOffer,
    today: NaiveDate,
) -> bool {
    within_rebid_cooldown(offer.closed_on.as_deref(), &offer.date, today)
        && heard_by_current_owner(player, offer.closed_on.as_deref().unwrap_or(&offer.date))
}

/// Whether the owner has walked away from this buyer and the cooldown still holds.
fn talks_are_broken_off(offer: Option<&domain::player::TransferOffer>) -> bool {
    offer.is_some_and(|offer| {
        offer.status == TransferOfferStatus::Rejected
            && offer.negotiation_round >= NEGOTIATION_BREAK_OFF_ROUND
    })
}

pub(crate) fn negotiation_round_from_offer(offer: Option<&domain::player::TransferOffer>) -> u8 {
    offer
        .map(|offer| offer.negotiation_round.max(1).saturating_add(1))
        .unwrap_or(1)
}
pub(crate) fn transfer_negotiation_metrics(
    round: u8,
    stalled: bool,
    respected_signal: bool,
) -> (u8, u8) {
    let mut tension = 34_i16 + (i16::from(round.saturating_sub(1)) * 16);
    let mut patience = 82_i16 - (i16::from(round.saturating_sub(1)) * 18);

    if stalled {
        tension += 12;
        patience -= 12;
    }

    if respected_signal {
        tension -= 8;
        patience += 8;
    }

    (tension.clamp(20, 90) as u8, patience.clamp(18, 86) as u8)
}
/// Keeps the terms the buyer attached on the offer itself, so a deal that waits for the window to
/// open — or for the manager to answer a counter — carries them to completion.
fn store_offer_terms(game: &mut Game, player_id: &str, offer_id: &str, terms: &TransferTerms) {
    if let Some(offer) = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
        .and_then(|player| player.transfer_offers.iter_mut().find(|o| o.id == offer_id))
    {
        offer.terms = terms.clone();
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn upsert_transfer_offer(
    player: &mut domain::player::Player,
    from_team_id: &str,
    fee: u64,
    status: TransferOfferStatus,
    date: &str,
    last_manager_fee: Option<u64>,
    negotiation_round: u8,
    suggested_counter_fee: Option<u64>,
    registration_date: Option<String>,
) -> String {
    // An outgoing bid can be rejected outright, so this helper has to honour the same rule as
    // `close_transfer_offer`: a closing status keeps the arrival date and records the ending.
    let closing = matches!(
        status,
        TransferOfferStatus::Rejected | TransferOfferStatus::Withdrawn
    );

    let today = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok();
    let reusable = latest_negotiation_with_club(player, from_team_id, today.unwrap_or_default())
        .map(|offer| offer.id.clone());
    if let Some(offer) = player
        .transfer_offers
        .iter_mut()
        .find(|offer| reusable.as_deref() == Some(offer.id.as_str()))
    {
        offer.fee = fee;
        offer.status = status;
        if closing {
            offer.closed_on = Some(date.to_string());
        } else {
            offer.date = date.to_string();
            offer.closed_on = None;
        }
        offer.last_manager_fee = last_manager_fee;
        offer.negotiation_round = negotiation_round;
        offer.suggested_counter_fee = suggested_counter_fee;
        offer.registration_date = registration_date;
        return offer.id.clone();
    }

    let offer_id = Uuid::new_v4().to_string();
    player.transfer_offers.push(domain::player::TransferOffer {
        id: offer_id.clone(),
        from_team_id: from_team_id.to_string(),
        fee,
        wage_offered: 0,
        last_manager_fee,
        negotiation_round,
        suggested_counter_fee,
        status,
        date: date.to_string(),
        registration_date,
        closed_on: closing.then(|| date.to_string()),
        registration_failure_reason: None,
        terms: Default::default(),
    });
    offer_id
}
pub(crate) fn create_incoming_user_offer(
    game: &mut Game,
    candidate: &MarketCandidate,
    buyer_id: &str,
    buyer_name: &str,
    today: &str,
) {
    let seed = game.seed.to_string();
    let mut sequence = 0_usize;
    let new_offer_id = loop {
        let id = crate::seed::derived_id(&[
            "incoming-transfer-offer",
            &seed,
            &candidate.player_id,
            buyer_id,
            today,
            &sequence.to_string(),
        ]);
        let in_offers = game
            .players
            .iter()
            .any(|player| player.transfer_offers.iter().any(|offer| offer.id == id));
        let in_sales_memory = game
            .delegation
            .sales
            .offers
            .iter()
            .any(|offer| offer.offer_id == id);
        if !in_offers && !in_sales_memory {
            break id;
        }
        sequence += 1;
    };
    let (player_name, interested_clubs) = {
        let Some(player) = game
            .players
            .iter_mut()
            .find(|player| player.id == candidate.player_id)
        else {
            return;
        };

        player.transfer_offers.push(domain::player::TransferOffer {
            id: new_offer_id.clone(),
            from_team_id: buyer_id.to_string(),
            fee: candidate.fee,
            wage_offered: 0,
            last_manager_fee: None,
            negotiation_round: 1,
            suggested_counter_fee: None,
            status: TransferOfferStatus::Pending,
            date: today.to_string(),
            registration_date: None,
            closed_on: None,
            registration_failure_reason: None,
            terms: Default::default(),
        });

        // Distinct clubs currently holding a live bid — the figure the digest
        // reports ("N clubs interested").
        let interested_clubs = player
            .transfer_offers
            .iter()
            .filter(|offer| offer.status == TransferOfferStatus::Pending)
            .map(|offer| offer.from_team_id.clone())
            .collect::<HashSet<String>>()
            .len();

        (player.full_name.clone(), interested_clubs)
    };

    // One updating thread per player rather than a fresh message per club, so
    // repeat interest never floods the inbox.
    let message = crate::messages::transfer_interest_digest_message(
        &candidate.player_id,
        &player_name,
        interested_clubs,
        buyer_name,
        candidate.fee,
        &new_offer_id,
        today,
    );
    if let Some(existing) = game
        .messages
        .iter_mut()
        .find(|existing| existing.id == message.id)
    {
        *existing = message;
    } else {
        game.messages.push(message);
    }
}
/// The most a buyer will pay in answer to a counter-offer, as a multiple of the larger of the
/// selling club's own price and the buyer's own bid (and never beyond its budget). A seller asking
/// more than this, of a buyer who bid no more than the price, is asking for what no buyer gives.
pub(crate) const BUYER_COUNTER_CEILING_RATIO: f64 = 1.2;

pub(crate) fn buyer_counter_offer_ceiling(
    current_date: NaiveDate,
    player: &domain::player::Player,
    current_offer_fee: u64,
    buyer_team: &domain::team::Team,
) -> u64 {
    let baseline_fee = suggested_incoming_fee(current_date, player).max(current_offer_fee);
    let ceiling = ((baseline_fee as f64) * BUYER_COUNTER_CEILING_RATIO).round() as u64;
    ceiling.min(transfer_fee_ceiling(buyer_team))
}
pub(crate) fn transfer_outcome(
    decision: TransferNegotiationDecision,
    suggested_fee: Option<u64>,
    is_terminal: bool,
    registration_date: Option<String>,
    feedback: NegotiationFeedback,
) -> TransferNegotiationOutcome {
    TransferNegotiationOutcome {
        decision,
        suggested_fee,
        is_terminal,
        registration_date,
        feedback,
        player_demand: None,
        player_obstacle: None,
    }
}
pub fn project_transfer_bid_financial_impact(
    game: &Game,
    player_id: &str,
    fee: u64,
) -> Result<TransferBidFinancialProjection, String> {
    project_transfer_bid_financial_impact_with_terms(
        game,
        player_id,
        fee,
        &TransferTerms::default(),
    )
}

/// What a bid with these terms would do to the buyer's books: the cash due on completion, the
/// whole fee and bonus against the transfer budget, and the instalments left to pay.
pub fn project_transfer_bid_financial_impact_with_terms(
    game: &Game,
    player_id: &str,
    fee: u64,
    terms: &TransferTerms,
) -> Result<TransferBidFinancialProjection, String> {
    let user_team_id = game
        .manager
        .team_id
        .clone()
        .ok_or_else(|| "be.error.noTeamAssigned".to_string())?;

    let player = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .ok_or_else(|| "be.error.playerNotFound".to_string())?;

    if player.team_id.as_deref() == Some(user_team_id.as_str()) {
        return Err(ERR_CANNOT_BID_ON_OWN_PLAYER.to_string());
    }

    if player_has_pending_registration(player) {
        return Err(ERR_PLAYER_ALREADY_LOANED.to_string());
    }

    let team = game
        .teams
        .iter()
        .find(|team| team.id == user_team_id)
        .ok_or_else(|| "be.error.managedTeamNotFound".to_string())?;

    // What he would be paid at this club: the contract the transfer would give him, not
    // the one he is on. Falls back to his current wage only if the terms cannot be worked
    // out, since the preview is informational.
    let standard_terms = buyers_agreed_terms(game, player, &team.id, terms).ok();
    let player_outlook = judge_in_game(game, player, &team.id, terms)
        .ok()
        .map(|judgement| PlayerOutlook::from(&judgement));
    let incoming_wage = standard_terms
        .as_ref()
        .map_or_else(|| i64::from(player.wage()), |(_, wage, _)| i64::from(*wage));
    let committed_bill = BuyerWageFacts::of_committed(game, &team.id);
    let blocked_by_wage_policy = standard_terms.as_ref().is_some_and(|(buyer, wage, _)| {
        !committed_bill
            .purchase_verdict(buyer, player, *wage)
            .permits()
    });
    let annual_wage_bill_before = committed_bill.current_bill();
    let reserved_fees = pending_fee_commitments(game, &team.id);
    let annual_wage_bill_after = annual_wage_bill_before + incoming_wage;
    let projected_wage_budget_usage_pct = if team.wage_budget > 0 {
        ((annual_wage_bill_after as f64 / team.wage_budget as f64) * 100.0).round() as i64
    } else {
        0
    };

    let cash_due = terms::cash_due_on_completion(fee, terms);
    let (transfer_budget_after, finance_after) =
        money_left_after(team, &reserved_fees, fee, terms, cash_due);
    let (_, later_instalment_amount) = terms::instalment_split(fee, terms.instalments);

    // Same rule as make_transfer_bid uses when it decides Accepted vs
    // PendingRegistration: a registration date later than today means the
    // debit is deferred to the next window opening. Fall back to None if the
    // registration date is unresolvable (window closed with no future
    // opens_on) — the projection is purely informational, so it shouldn't
    // fail here.
    let current_date = game.clock.current_date.date_naive();
    let pending_registration_date = deal_registration_date(game, player, &team.id, fee, terms)
        .ok()
        .filter(|date| *date != current_date)
        .map(|date| date.format("%Y-%m-%d").to_string());

    Ok(TransferBidFinancialProjection {
        transfer_budget_before: team.transfer_budget,
        transfer_budget_after,
        pending_commitments_budget: reserved_fees.budget,
        pending_commitments_cash: reserved_fees.cash,
        finance_before: team.finance,
        finance_after,
        annual_wage_bill_before,
        annual_wage_bill_after,
        annual_wage_budget: team.wage_budget,
        current_weekly_wage_spend: annual_wage_bill_before,
        projected_weekly_wage_spend: annual_wage_bill_after,
        weekly_wage_budget: team.wage_budget,
        incoming_player_weekly_wage: incoming_wage,
        projected_wage_budget_usage_pct,
        exceeds_transfer_budget: transfer_budget_after < 0,
        exceeds_finance: finance_after < 0,
        blocked_by_wage_policy,
        pending_registration_date,
        cash_due_on_completion: cash_due,
        signing_bonus: terms.signing_bonus,
        later_instalments: terms.instalments.saturating_sub(1),
        later_instalment_amount,
        stepping_stone_available: wants_stepping_stone(player, current_date),
        player_outlook,
    })
}
/// Submit a transfer bid from user's team for a player.
/// The AI evaluates the bid and can accept, reject, or counter based on club context.
pub fn make_transfer_bid(
    game: &mut Game,
    player_id: &str,
    fee: u64,
) -> Result<TransferNegotiationOutcome, String> {
    make_transfer_bid_with_terms(game, player_id, fee, TransferTerms::default())
}

/// Whether a bid must put a contract to the player before the deal can complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayerHearing {
    /// The buyer's standard contract is assumed and judged by the player on the spot. For the
    /// assistant, who acts within limits the manager set, and for callers that have no screen.
    Assumed,
    /// The manager is bidding: once the clubs agree, nothing moves until the player has been
    /// shown the contract and has answered it.
    Required,
}

/// [`make_transfer_bid`] with terms attached to the fee. The clubs bargain over the fee and the
/// terms together (instalments cost a premium, a sell-on clause earns a discount); once they
/// agree, the player has his own say, and the money must fit the buyer's cash and budget.
///
/// The buyer's standard contract is assumed when none is named. The manager's own bids go
/// through [`make_manager_transfer_bid`], which does not assume it.
pub fn make_transfer_bid_with_terms(
    game: &mut Game,
    player_id: &str,
    fee: u64,
    terms: TransferTerms,
) -> Result<TransferNegotiationOutcome, String> {
    place_bid(game, player_id, fee, terms, PlayerHearing::Assumed)
}

/// The manager's bid. When the clubs agree and the bid names no contract for the player, nothing
/// is completed: the answer is [`TransferNegotiationDecision::PlayerTalks`] with the contract the
/// player would sign, and the deal completes on the bid that puts a contract to him and that he
/// accepts. A player who wants other terms names them and one who refuses says so, exactly as
/// when a contract is named.
pub fn make_manager_transfer_bid(
    game: &mut Game,
    player_id: &str,
    fee: u64,
    terms: TransferTerms,
) -> Result<TransferNegotiationOutcome, String> {
    place_bid(game, player_id, fee, terms, PlayerHearing::Required)
}

/// The transfer budget and the cash `team` would have left if it made this bid, once the agreed
/// deals waiting to register (`reserved`) have been paid: the whole fee and bonus come off the
/// budget, the cash due on completion off the cash.
fn money_left_after(
    team: &Team,
    reserved: &terms::PendingFees,
    fee: u64,
    terms: &TransferTerms,
    cash_due: u64,
) -> (i64, i64) {
    let budget_after = team.transfer_budget
        - reserved.budget
        - fee as i64
        - i64::try_from(terms.signing_bonus).unwrap_or(i64::MAX);
    let cash_after = team.finance - reserved.cash - i64::try_from(cash_due).unwrap_or(i64::MAX);
    (budget_after, cash_after)
}

fn place_bid(
    game: &mut Game,
    player_id: &str,
    fee: u64,
    terms: TransferTerms,
    hearing: PlayerHearing,
) -> Result<TransferNegotiationOutcome, String> {
    terms::validate_terms(&terms)?;
    expire_stale_transfer_offers(game);

    let current_date = game.clock.current_date.date_naive();
    // The window must be open (or about to open) before anything else is asked.
    transfer_registration_date(game)?;

    let user_team_id = game
        .manager
        .team_id
        .clone()
        .ok_or("be.error.noTeamAssigned")?;

    let player = game
        .players
        .iter()
        .find(|p| p.id == player_id)
        .ok_or("be.error.playerNotFound")?;
    let registration_date = deal_registration_date(game, player, &user_team_id, fee, &terms)?;
    let register_immediately = registration_date == current_date;
    let registration_date_string = registration_date.format("%Y-%m-%d").to_string();

    if player.team_id.as_deref() == Some(&user_team_id) {
        return Err(ERR_CANNOT_BID_ON_OWN_PLAYER.into());
    }

    if player_has_active_or_pending_loan(player) {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }

    if has_pending_transfer_registration(player) {
        return Err(ERR_OFFER_NOT_PENDING.into());
    }

    let owner_team_id = player.team_id.clone().ok_or(ERR_PLAYER_HAS_NO_TEAM)?;

    let my_team = game
        .teams
        .iter()
        .find(|t| t.id == user_team_id)
        .ok_or("be.error.managedTeamNotFound")?;

    terms::fund_block_after(
        my_team,
        &pending_fee_commitments(game, &user_team_id),
        fee,
        &terms,
    )
    .map_err(|block| block.error_key().to_string())?;
    terms::ensure_promise_is_wanted(player, &terms, current_date)?;

    let owner_team = game
        .teams
        .iter()
        .find(|t| t.id == owner_team_id)
        .ok_or("be.error.teamNotFound")?;

    let buyer_team = my_team;

    let phase = window_phase(game.season_context.transfer_window.days_remaining);
    let threshold = minimum_acceptable_fee_at(current_date, player, owner_team, buyer_team, phase)
        .saturating_mul(terms::seller_price_pct(&terms))
        / 100;
    let judgement = judge_in_game(game, player, &user_team_id, &terms)?;
    let date = game.clock.current_date.format("%Y-%m-%d").to_string();
    let existing_offer = latest_negotiation_with_club(player, &user_team_id, current_date);
    if talks_are_broken_off(existing_offer) {
        return Err(ERR_TALKS_BROKEN_OFF.into());
    }
    let previous_fee = existing_offer.map(|offer| offer.fee);
    let previous_counter_fee = existing_offer.and_then(|offer| offer.suggested_counter_fee);
    let round = negotiation_round_from_offer(existing_offer);
    let respected_signal = previous_counter_fee
        .map(|counter| fee >= counter.saturating_mul(95) / 100)
        .unwrap_or(false);
    let stalled = previous_fee
        .map(|previous| fee <= previous.saturating_add(50_000))
        .unwrap_or(false);
    let concession = if respected_signal {
        ((threshold as f64) * 0.04).round() as u64
    } else if round >= 3 && !stalled {
        ((threshold as f64) * 0.02).round() as u64
    } else {
        0
    };
    let adjusted_threshold = threshold.saturating_sub(concession);
    let counter_floor_ratio = if round >= 2 && stalled {
        0.94
    } else if round >= 3 {
        0.92
    } else {
        0.88
    };
    let counter_floor = ((adjusted_threshold as f64) * counter_floor_ratio).round() as u64;
    let openness_score = player_move_openness_score(current_date, player, owner_team, buyer_team);
    let (tension, patience) = transfer_negotiation_metrics(round, stalled, respected_signal);

    if fee >= adjusted_threshold {
        // Before the offer is marked agreed: refusing after would leave it agreed
        // with the player still at his club.
        crate::squad_floor::ensure_departure_keeps_floor(game, player_id)?;
        // A manager's bid that puts no contract to the player signs and reserves nothing, so it
        // needs no senior place yet: the contract step asks for one.
        let only_talks = hearing == PlayerHearing::Required && !terms.names_player_terms();
        if only_talks {
            ensure_wage_policy_permits(game, player_id, &user_team_id, &terms)?;
        } else {
            ensure_buyer_can_pay_standard_wage(game, player_id, &user_team_id, &terms)?;
        }
        // The clubs agree; the player still has to. Not terminal: the manager can come back with
        // better pay, a longer deal, a promise or a bonus, and the clubs' agreement is struck
        // again.
        if only_talks && judgement.verdict == Verdict::Accept {
            return Ok(player_awaits_terms(
                &judgement, fee, tension, patience, round,
            ));
        }
        if judgement.verdict != Verdict::Accept {
            return Ok(player_stands_in_the_way(
                &judgement, fee, tension, patience, round,
            ));
        }
        if register_immediately {
            terms::ensure_completion_postable(
                game,
                player_id,
                &user_team_id,
                &owner_team_id,
                fee,
                &terms,
            )?;
        }
        let status = if register_immediately {
            TransferOfferStatus::Accepted
        } else {
            TransferOfferStatus::PendingRegistration
        };
        let registration_date = (!register_immediately).then_some(registration_date_string.clone());
        let offer_id = if let Some(p) = game.players.iter_mut().find(|p| p.id == player_id) {
            upsert_transfer_offer(
                p,
                &user_team_id,
                fee,
                status,
                &date,
                Some(fee),
                round,
                None,
                registration_date,
            )
        } else {
            return Err("be.error.playerNotFound".into());
        };

        store_offer_terms(game, player_id, &offer_id, &terms);
        if register_immediately {
            execute_transfer_with_terms(
                game,
                player_id,
                &user_team_id,
                &owner_team_id,
                fee,
                &terms,
            )?;
            finalize_successful_transfer_offer(game, player_id, &offer_id)?;
        } else {
            reserve_player_for_pending_transfer(game, player_id, &offer_id)?;
        }
        notify_transfer_agreement(game, player_id, &offer_id, &owner_team_id);

        return Ok(transfer_outcome(
            TransferNegotiationDecision::Accepted,
            None,
            true,
            (!register_immediately).then_some(registration_date_string.clone()),
            build_transfer_feedback(
                if register_immediately {
                    "transfers.transferFeedbackAcceptedHeadline"
                } else {
                    "transfers.transferFeedbackScheduledHeadline"
                },
                if register_immediately {
                    "transfers.transferFeedbackAcceptedDetail"
                } else {
                    "transfers.transferFeedbackScheduledDetail"
                },
                NegotiationMood::Positive,
                tension.saturating_sub(8),
                patience.saturating_add(6).min(90),
                round,
                &[("fee", fee.to_string()), ("date", registration_date_string)],
            ),
        ));
    }

    // Past the break-off round a bid that still falls short ends the talks, counter or not.
    let broke_off = round >= NEGOTIATION_BREAK_OFF_ROUND;
    if fee >= counter_floor && !broke_off {
        let suggested_fee = round_transfer_fee(adjusted_threshold);
        let counter_offer_id = game
            .players
            .iter_mut()
            .find(|p| p.id == player_id)
            .map(|p| {
                upsert_transfer_offer(
                    p,
                    &user_team_id,
                    fee,
                    TransferOfferStatus::Pending,
                    &date,
                    Some(fee),
                    round,
                    Some(suggested_fee),
                    None,
                )
            });
        if let Some(offer_id) = counter_offer_id {
            store_offer_terms(game, player_id, &offer_id, &terms);
        }

        return Ok(transfer_outcome(
            TransferNegotiationDecision::CounterOffer,
            Some(suggested_fee),
            false,
            None,
            build_transfer_feedback(
                "transfers.transferFeedbackCounterHeadline",
                "transfers.transferFeedbackCounterDetail",
                if openness_score >= 45 {
                    NegotiationMood::Firm
                } else {
                    NegotiationMood::Tense
                },
                if openness_score >= 45 {
                    tension.saturating_sub(6)
                } else {
                    tension.saturating_add(6).min(90)
                },
                if openness_score >= 45 {
                    patience.saturating_add(4).min(90)
                } else {
                    patience.saturating_sub(4)
                },
                round,
                &[("fee", suggested_fee.to_string())],
            ),
        ));
    }

    if let Some(p) = game.players.iter_mut().find(|p| p.id == player_id) {
        upsert_transfer_offer(
            p,
            &user_team_id,
            fee,
            TransferOfferStatus::Rejected,
            &date,
            Some(fee),
            round,
            None,
            None,
        );
    }

    Ok(transfer_outcome(
        TransferNegotiationDecision::Rejected,
        None,
        true,
        None,
        build_transfer_feedback(
            if broke_off {
                "transfers.transferFeedbackBrokeOffHeadline"
            } else {
                "transfers.transferFeedbackRejectedHeadline"
            },
            if broke_off {
                "transfers.transferFeedbackBrokeOffDetail"
            } else {
                "transfers.transferFeedbackRejectedDetail"
            },
            NegotiationMood::Guarded,
            tension.saturating_add(10).min(92),
            patience.saturating_sub(14),
            round,
            &[("fee", round_transfer_fee(adjusted_threshold).to_string())],
        ),
    ))
}
/// Whether the manager's club could make this bid right now, by every rule that does not depend on
/// the other side's answer: the window, who owns him, the buyer's cash and transfer budget, and the
/// board's view of the wage he would be paid. Mutates nothing. A caller that is about to open a
/// negotiation on someone else's behalf asks first, so it does not queue a bid that cannot be made.
pub(crate) fn bid_is_possible(
    game: &Game,
    player_id: &str,
    fee: u64,
    terms: &TransferTerms,
) -> Result<(), String> {
    terms::validate_terms(terms)?;
    transfer_registration_date(game)?;
    let user_team_id = game
        .manager
        .team_id
        .as_deref()
        .ok_or("be.error.noTeamAssigned")?;
    let player = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .ok_or("be.error.playerNotFound")?;
    if player.team_id.as_deref() == Some(user_team_id) {
        return Err(ERR_CANNOT_BID_ON_OWN_PLAYER.into());
    }
    if player_has_active_or_pending_loan(player) {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }
    if has_pending_transfer_registration(player) {
        return Err(ERR_OFFER_NOT_PENDING.into());
    }
    if player.team_id.is_none() {
        return Err(ERR_PLAYER_HAS_NO_TEAM.into());
    }
    let buyer = game
        .teams
        .iter()
        .find(|team| team.id == user_team_id)
        .ok_or("be.error.managedTeamNotFound")?;
    terms::fund_block_after(
        buyer,
        &pending_fee_commitments(game, user_team_id),
        fee,
        terms,
    )
    .map_err(|block| block.error_key().to_string())?;
    ensure_buyer_can_pay_standard_wage(game, player_id, user_team_id, terms)
}

/// The clubs agree and the player does not: a non-terminal answer that says what he wants, so the
/// manager can come back with it. A player who would sign for more, or a longer deal, names his
/// terms; one that no pay can bring round says only that the move does not suit him.
fn player_stands_in_the_way(
    judgement: &MoveJudgement,
    fee: u64,
    tension: u8,
    patience: u8,
    round: u8,
) -> TransferNegotiationOutcome {
    let demand = judgement
        .counter
        .map(|(weekly_wage, contract_years)| PlayerDemand {
            weekly_wage,
            contract_years,
        });
    let (headline, detail) = if demand.is_some() {
        (
            "transfers.transferFeedbackPlayerWantsMoreHeadline",
            "transfers.transferFeedbackPlayerWantsMoreDetail",
        )
    } else {
        (
            "transfers.transferFeedbackPlayerRefusesHeadline",
            "transfers.transferFeedbackPlayerRefusesDetail",
        )
    };
    let mut params = vec![("fee", fee.to_string())];
    if let Some(demand) = &demand {
        params.push(("wage", demand.weekly_wage.to_string()));
        params.push(("years", demand.contract_years.to_string()));
    }
    let mut outcome = transfer_outcome(
        TransferNegotiationDecision::Rejected,
        None,
        false,
        None,
        build_transfer_feedback(
            headline,
            detail,
            NegotiationMood::Guarded,
            tension,
            patience,
            round,
            &params,
        ),
    );
    outcome.player_demand = demand;
    outcome.player_obstacle = judgement.main_obstacle;
    outcome
}

/// The clubs agree and the player would sign the contract shown: the manager has to put it to him.
/// Nothing is stored or paid, so a deal left here leaves no half-agreed offer behind.
fn player_awaits_terms(
    judgement: &MoveJudgement,
    fee: u64,
    tension: u8,
    patience: u8,
    round: u8,
) -> TransferNegotiationOutcome {
    let demand = PlayerDemand {
        weekly_wage: judgement.terms.weekly_wage,
        contract_years: judgement.terms.contract_years,
    };
    let mut outcome = transfer_outcome(
        TransferNegotiationDecision::PlayerTalks,
        None,
        false,
        None,
        build_transfer_feedback(
            "transfers.transferFeedbackPlayerTermsHeadline",
            "transfers.transferFeedbackPlayerTermsDetail",
            NegotiationMood::Positive,
            tension.saturating_sub(6),
            patience.saturating_add(4).min(90),
            round,
            &[
                ("fee", fee.to_string()),
                ("wage", demand.weekly_wage.to_string()),
                ("years", demand.contract_years.to_string()),
            ],
        ),
    );
    outcome.player_demand = Some(demand);
    outcome
}

/// Respond to an incoming transfer offer on one of user's players.
pub fn respond_to_offer(
    game: &mut Game,
    player_id: &str,
    offer_id: &str,
    accept: bool,
) -> Result<(), String> {
    expire_stale_transfer_offers(game);

    let user_team_id = game
        .manager
        .team_id
        .clone()
        .ok_or("be.error.noTeamAssigned")?;

    let player = game
        .players
        .iter()
        .find(|p| p.id == player_id && p.team_id.as_deref() == Some(&user_team_id))
        .ok_or(ERR_PLAYER_NOT_OWNED_BY_USER)?;

    if accept && player_has_active_or_pending_loan(player) {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }

    if accept && has_pending_transfer_registration(player) {
        return Err(ERR_OFFER_NOT_PENDING.into());
    }

    let offer = player
        .transfer_offers
        .iter()
        .find(|o| o.id == offer_id && o.status == TransferOfferStatus::Pending)
        .ok_or(ERR_OFFER_NOT_PENDING)?;

    let from_team_id = offer.from_team_id.clone();
    let fee = offer.fee;
    let current_date = game.clock.current_date.date_naive();
    let registration_date = if accept {
        deal_registration_date(game, player, &from_team_id, fee, &TransferTerms::default())?
    } else {
        current_date
    };
    let register_immediately = registration_date == current_date;
    let registration_date_string = registration_date.format("%Y-%m-%d").to_string();
    let owner_team = game
        .teams
        .iter()
        .find(|team| team.id == user_team_id)
        .ok_or("be.error.managedTeamNotFound")?;
    let buyer_team = game
        .teams
        .iter()
        .find(|team| team.id == from_team_id)
        .ok_or("be.error.teamNotFound")?;
    let openness_score = player_move_openness_score(current_date, player, owner_team, buyer_team);

    // What the player will be paid at the buyer, once he has agreed to go.
    let mut agreed_terms = TransferTerms::default();
    if accept {
        // Before the offer is marked agreed: refusing after would leave it agreed
        // with the player still at his club.
        crate::squad_floor::ensure_departure_keeps_floor(game, player_id)?;
        agreed_terms = incoming_deal_terms(game, player_id, &from_team_id)?;
        ensure_buyer_can_pay_standard_wage(game, player_id, &from_team_id, &agreed_terms)?;
    }
    if accept && register_immediately {
        ensure_transfer_cash_postable(game, &from_team_id, &user_team_id, fee)?;
        terms::ensure_sale_clauses_payable(
            game,
            player_id,
            &user_team_id,
            fee,
            &TransferTerms::default(),
        )?;
    }

    // Update offer status
    if let Some(p) = game.players.iter_mut().find(|p| p.id == player_id)
        && let Some(o) = p.transfer_offers.iter_mut().find(|o| o.id == offer_id)
    {
        if accept {
            o.status = if register_immediately {
                TransferOfferStatus::Accepted
            } else {
                TransferOfferStatus::PendingRegistration
            };
            o.terms = agreed_terms.clone();
        } else {
            close_transfer_offer(
                o,
                TransferOfferStatus::Rejected,
                &current_date.format("%Y-%m-%d").to_string(),
            );
        }
        o.registration_date = if accept && !register_immediately {
            Some(registration_date_string.clone())
        } else {
            None
        };
    }

    if accept {
        if register_immediately {
            execute_transfer_with_terms(
                game,
                player_id,
                &from_team_id,
                &user_team_id,
                fee,
                &agreed_terms,
            )?;
            finalize_successful_transfer_offer(game, player_id, offer_id)?;
        } else {
            reserve_player_for_pending_transfer(game, player_id, offer_id)?;
        }
        notify_transfer_agreement(game, player_id, offer_id, &user_team_id);
    } else if let Some(player) = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
    {
        apply_blocked_move_consequences(player, openness_score);
    }
    if !accept {
        on_offer_refused(game, player_id, &from_team_id, fee);
    }

    Ok(())
}
pub fn counter_offer(
    game: &mut Game,
    player_id: &str,
    offer_id: &str,
    requested_fee: u64,
) -> Result<TransferNegotiationOutcome, String> {
    expire_stale_transfer_offers(game);

    let user_team_id = game
        .manager
        .team_id
        .clone()
        .ok_or("be.error.noTeamAssigned")?;

    let player = game
        .players
        .iter()
        .find(|p| p.id == player_id && p.team_id.as_deref() == Some(&user_team_id))
        .ok_or(ERR_PLAYER_NOT_OWNED_BY_USER)?;

    if player_has_active_or_pending_loan(player) {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }

    if has_pending_transfer_registration(player) {
        return Err(ERR_OFFER_NOT_PENDING.into());
    }

    let offer = player
        .transfer_offers
        .iter()
        .find(|offer| offer.id == offer_id && offer.status == TransferOfferStatus::Pending)
        .ok_or(ERR_OFFER_NOT_PENDING)?;

    if requested_fee <= offer.fee {
        return Err(ERR_COUNTER_OFFER_MUST_EXCEED_CURRENT.into());
    }

    // Whether the player can leave at all is settled before the buyer is asked about a price: a
    // counter for a sale the squad floor forbids must not close the talks (a firm "no" at an
    // excessive fee would) nor be answered with a price the manager could never take.
    crate::squad_floor::ensure_departure_keeps_floor(game, player_id)?;

    let buyer_team = game
        .teams
        .iter()
        .find(|team| team.id == offer.from_team_id)
        .ok_or("be.error.teamNotFound")?;

    let buyer_team_id = buyer_team.id.clone();
    let current_date = game.clock.current_date.date_naive();
    let registration_date = transfer_registration_date(game)?;
    let register_immediately = registration_date == current_date;
    let registration_date_string = registration_date.format("%Y-%m-%d").to_string();
    let round = offer.negotiation_round.max(1).saturating_add(1);
    let respected_signal = offer
        .suggested_counter_fee
        .map(|suggested| requested_fee <= suggested.saturating_add(50_000))
        .unwrap_or(false);
    let stalled = requested_fee > offer.fee.saturating_add(175_000);
    let (tension, patience) = transfer_negotiation_metrics(round, stalled, respected_signal);
    let counter_ceiling = buyer_counter_offer_ceiling(current_date, player, offer.fee, buyer_team);
    let budget_cap = transfer_fee_ceiling(buyer_team);
    let goodwill_margin = if respected_signal { 50_000 } else { 0 };
    let accepted = requested_fee
        <= counter_ceiling
            .saturating_add(goodwill_margin)
            .min(budget_cap);
    let counter_window =
        ((counter_ceiling as f64) * if round >= 3 && stalled { 1.03 } else { 1.08 }).round() as u64;
    let date = game.clock.current_date.format("%Y-%m-%d").to_string();

    let mut agreed_terms = TransferTerms::default();
    if accepted {
        // Before the offer is marked agreed: refusing after would leave it agreed
        // with the player still at his club. (The squad floor was checked above.)
        agreed_terms = incoming_deal_terms(game, player_id, &buyer_team_id)?;
        ensure_buyer_can_pay_standard_wage(game, player_id, &buyer_team_id, &agreed_terms)?;
    }
    if accepted && register_immediately {
        ensure_transfer_cash_postable(game, &buyer_team_id, &user_team_id, requested_fee)?;
        terms::ensure_sale_clauses_payable(
            game,
            player_id,
            &user_team_id,
            requested_fee,
            &TransferTerms::default(),
        )?;
    }

    if let Some(player) = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
        && let Some(offer) = player
            .transfer_offers
            .iter_mut()
            .find(|offer| offer.id == offer_id)
    {
        if accepted {
            offer.fee = requested_fee;
            offer.status = if register_immediately {
                TransferOfferStatus::Accepted
            } else {
                TransferOfferStatus::PendingRegistration
            };
            offer.last_manager_fee = Some(requested_fee);
            offer.negotiation_round = round;
            offer.suggested_counter_fee = None;
            offer.terms = agreed_terms.clone();
            offer.registration_date = if register_immediately {
                None
            } else {
                Some(registration_date_string.clone())
            };
        } else if requested_fee > counter_window {
            close_transfer_offer(offer, TransferOfferStatus::Rejected, &date);
            offer.last_manager_fee = Some(requested_fee);
            offer.negotiation_round = round;
            offer.registration_date = None;
        }
        // Both branches end the negotiation, so `date` keeps the arrival stamp. Only the
        // counter-offer path below re-opens talks, and that one does bump it.
    }

    if accepted {
        if register_immediately {
            execute_transfer_with_terms(
                game,
                player_id,
                &buyer_team_id,
                &user_team_id,
                requested_fee,
                &agreed_terms,
            )?;
            finalize_successful_transfer_offer(game, player_id, offer_id)?;
        } else {
            reserve_player_for_pending_transfer(game, player_id, offer_id)?;
        }
        notify_transfer_agreement(game, player_id, offer_id, &user_team_id);
        return Ok(transfer_outcome(
            TransferNegotiationDecision::Accepted,
            None,
            true,
            (!register_immediately).then_some(registration_date_string.clone()),
            build_transfer_feedback(
                if register_immediately {
                    "transfers.transferFeedbackAcceptedHeadline"
                } else {
                    "transfers.transferFeedbackScheduledHeadline"
                },
                if register_immediately {
                    "transfers.transferFeedbackAcceptedDetail"
                } else {
                    "transfers.transferFeedbackScheduledDetail"
                },
                NegotiationMood::Positive,
                tension.saturating_sub(8),
                patience.saturating_add(8).min(92),
                round,
                &[
                    ("fee", requested_fee.to_string()),
                    ("date", registration_date_string),
                ],
            ),
        ));
    }

    if requested_fee <= counter_window {
        let suggested_fee = round_transfer_fee(counter_ceiling);
        if let Some(player) = game
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            && let Some(offer) = player
                .transfer_offers
                .iter_mut()
                .find(|offer| offer.id == offer_id)
        {
            offer.fee = suggested_fee;
            offer.status = TransferOfferStatus::Pending;
            // Talks are live again, so any earlier closure stamp no longer applies.
            offer.closed_on = None;
            offer.last_manager_fee = Some(requested_fee);
            offer.negotiation_round = round;
            offer.suggested_counter_fee = Some(suggested_fee);
            offer.registration_date = None;
            offer.date = date;
        }

        return Ok(transfer_outcome(
            TransferNegotiationDecision::CounterOffer,
            Some(suggested_fee),
            false,
            None,
            build_transfer_feedback(
                "transfers.transferFeedbackCounterHeadline",
                "transfers.transferFeedbackCounterDetail",
                NegotiationMood::Firm,
                tension,
                patience,
                round,
                &[("fee", suggested_fee.to_string())],
            ),
        ));
    }

    Ok(transfer_outcome(
        TransferNegotiationDecision::Rejected,
        None,
        true,
        None,
        build_transfer_feedback(
            "transfers.transferFeedbackRejectedHeadline",
            "transfers.transferFeedbackRejectedDetail",
            NegotiationMood::Tense,
            tension.saturating_add(10).min(92),
            patience.saturating_sub(12),
            round,
            &[("fee", round_transfer_fee(counter_ceiling).to_string())],
        ),
    ))
}

#[cfg(test)]
mod acceptance_tests {
    use super::super::tests::{acceptance_game, assert_acceptance_notice, incoming_transfer};
    use super::*;

    /// Given the same career snapshot and two incoming bids on the same day
    /// When the market creates those bids in each replay
    /// Then corresponding IDs match and the two bids remain distinct.
    #[test]
    fn incoming_offer_ids_are_replayable_and_distinct() {
        let mut first = acceptance_game("team1", false);
        let mut replay = first.clone();
        let candidate = MarketCandidate {
            player_id: "player-award".to_string(),
            owner_team_id: "team1".to_string(),
            fee: 1_000_000,
        };
        for game in [&mut first, &mut replay] {
            create_incoming_user_offer(game, &candidate, "team2", "Buyer", "2026-01-12");
            create_incoming_user_offer(game, &candidate, "team2", "Buyer", "2026-01-12");
        }
        let first_ids: Vec<_> = first.players[0]
            .transfer_offers
            .iter()
            .map(|offer| &offer.id)
            .collect();
        let replay_ids: Vec<_> = replay.players[0]
            .transfer_offers
            .iter()
            .map(|offer| &offer.id)
            .collect();
        assert_eq!(first_ids.len(), 2);
        assert_ne!(first_ids[0], first_ids[1]);
        assert_eq!(first_ids, replay_ids);
    }

    /// Given an old offer retained only in the assistant's sales memory
    /// When the same club makes another offer on the same day
    /// Then the new offer cannot be mistaken for the completed one.
    #[test]
    fn incoming_offer_ids_do_not_reuse_sales_memory() {
        let mut game = acceptance_game("team1", false);
        let candidate = MarketCandidate {
            player_id: "player-award".to_string(),
            owner_team_id: "team1".to_string(),
            fee: 1_000_000,
        };
        create_incoming_user_offer(&mut game, &candidate, "team2", "Buyer", "2026-01-12");
        let previous_id = game.players[0].transfer_offers[0].id.clone();
        game.delegation
            .sales
            .offers
            .push(domain::delegation::OfferRecord {
                offer_id: previous_id.clone(),
                date: "2026-01-12".to_string(),
                counters: 0,
                settled: true,
            });
        game.players[0].transfer_offers.clear();
        create_incoming_user_offer(&mut game, &candidate, "team2", "Buyer", "2026-01-12");
        assert_ne!(game.players[0].transfer_offers[0].id, previous_id);
    }

    fn bid(deferred: bool) {
        let mut game = acceptance_game("team2", deferred);
        let outcome = make_transfer_bid(&mut game, "player-award", 2_000_001).unwrap();
        assert_eq!(outcome.decision, TransferNegotiationDecision::Accepted);
        let message = assert_acceptance_notice(
            &game,
            if deferred {
                "be.msg.transferAgreed.body"
            } else {
                "be.msg.transferComplete.body"
            },
            if deferred { "2026-07-02" } else { "" },
        );
        assert_eq!(message.i18n_params["fee"], "2000001");
        assert_eq!(
            game.players[0].team_id.as_deref(),
            Some(if deferred { "team2" } else { "team1" })
        );
    }
    /// Given an open window, when a bid is accepted, then the buyer receives one completed-transfer notice.
    #[test]
    fn an_immediate_bid_notifies_the_buyer() {
        bid(false);
    }
    /// Given a closed window, when a bid is accepted, then the buyer receives the registration date.
    #[test]
    fn a_deferred_bid_notifies_the_buyer_of_registration() {
        bid(true);
    }

    fn incoming(deferred: bool, counter: bool) {
        let mut game = acceptance_game("team1", deferred);
        let id = incoming_transfer(&mut game);
        if counter {
            assert_eq!(
                counter_offer(&mut game, "player-award", &id, 650_001)
                    .unwrap()
                    .decision,
                TransferNegotiationDecision::Accepted
            );
        } else {
            respond_to_offer(&mut game, "player-award", &id, true).unwrap();
        }
        let message = assert_acceptance_notice(
            &game,
            if deferred {
                "be.msg.transferAgreed.body"
            } else {
                "be.msg.transferComplete.bodySold"
            },
            if deferred { "2026-07-02" } else { "" },
        );
        assert_eq!(
            message.i18n_params["fee"],
            if counter { "650001" } else { "600000" }
        );
        assert_eq!(message.i18n_params["buyer"], "Beta FC");
    }
    /// Given an incoming bid in an open window, when accepted, then the seller is told the player left.
    #[test]
    fn accepting_an_immediate_sale_notifies_the_seller() {
        incoming(false, false);
    }
    /// Given an incoming bid in a closed window, when accepted, then the seller receives the registration date.
    #[test]
    fn accepting_a_deferred_sale_notifies_the_seller() {
        incoming(true, false);
    }
    /// Given an incoming bid, when an immediate counter is accepted, then the seller receives the final fee.
    #[test]
    fn an_accepted_immediate_counter_notifies_the_seller() {
        incoming(false, true);
    }
    /// Given a closed window, when a counter is accepted, then the seller receives the final fee and date.
    #[test]
    fn an_accepted_deferred_counter_notifies_the_seller() {
        incoming(true, true);
    }

    /// Given an incoming bid, when declined, then no agreement notice is sent.
    #[test]
    fn a_declined_transfer_sends_no_agreement_notice() {
        let mut game = acceptance_game("team1", false);
        let id = incoming_transfer(&mut game);
        respond_to_offer(&mut game, "player-award", &id, false).unwrap();
        assert!(game.messages.is_empty());
    }
    /// Given an unaffordable bid, when submitted, then no agreement notice is sent.
    #[test]
    fn a_failed_transfer_sends_no_agreement_notice() {
        let mut game = acceptance_game("team2", false);
        assert!(make_transfer_bid(&mut game, "player-award", 6_000_000).is_err());
        assert!(game.messages.is_empty());
    }
    /// Given a counter within the negotiation window, when talks continue, then no agreement notice is sent.
    #[test]
    fn a_transfer_counter_that_keeps_talking_sends_no_agreement_notice() {
        let mut game = acceptance_game("team1", false);
        let id = incoming_transfer(&mut game);
        assert_eq!(
            counter_offer(&mut game, "player-award", &id, 750_000)
                .unwrap()
                .decision,
            TransferNegotiationDecision::CounterOffer
        );
        assert!(game.messages.is_empty());
    }

    /// Given an offer above the buyer's ceiling, when rejected, then no agreement notice is sent.
    #[test]
    fn a_rejected_transfer_counter_sends_no_agreement_notice() {
        let mut game = acceptance_game("team1", false);
        let id = incoming_transfer(&mut game);
        assert_eq!(
            counter_offer(&mut game, "player-award", &id, 4_000_000)
                .unwrap()
                .decision,
            TransferNegotiationDecision::Rejected
        );
        assert!(game.messages.is_empty());
    }
}
