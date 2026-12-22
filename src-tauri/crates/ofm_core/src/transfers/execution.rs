//! Carrying out a transfer or a loan once its terms are agreed.
//!
//! The negotiation that reaches those terms is still in the parent module. By
//! the time anything here runs the deal is settled, and these functions only
//! move the player, the money and the paperwork.

use super::*;

pub(crate) fn round_transfer_fee(value: u64) -> u64 {
    if value == 0 {
        return 0;
    }

    value.div_ceil(50_000) * 50_000
}

pub(super) fn build_transfer_feedback(
    headline_key: &str,
    detail_key: &str,
    mood: NegotiationMood,
    tension: u8,
    patience: u8,
    round: u8,
    params: &[(&str, String)],
) -> NegotiationFeedback {
    NegotiationFeedback {
        mood,
        headline_key: headline_key.to_string(),
        detail_key: Some(detail_key.to_string()),
        tension,
        patience,
        round,
        params: params
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone()))
            .collect(),
    }
}

// The eight parameters are the agreed loan terms, and every caller has them as
// separate values already — validated field by field during negotiation, or
// read off a `LoanOffer`. Bundling them into a terms struct here would only
// move the assembly to the call sites. It becomes worth doing if `LoanOffer`
// ever grows a shared terms type the negotiation code can pass straight
// through.
#[allow(clippy::too_many_arguments)]
pub(super) fn execute_loan(
    game: &mut Game,
    player_id: &str,
    parent_team_id: &str,
    loan_team_id: &str,
    start_date: &str,
    end_date: &str,
    wage_contribution_pct: u8,
    buy_option_fee: Option<u64>,
) -> Result<(), String> {
    if parent_team_id == loan_team_id {
        return Err(ERR_CANNOT_BID_ON_OWN_PLAYER.into());
    }
    // First, before anything moves: an agreement struck while the club had
    // players to spare can fall due after it has lost some.
    crate::squad_floor::ensure_departure_keeps_floor(game, player_id)?;

    let player_snapshot = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .cloned()
        .ok_or("be.error.playerNotFound")?;
    if player_snapshot.active_loan.is_some() {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }

    let parent_team_name = game.team_name_or_id(parent_team_id);
    let loan_team_name = game.team_name_or_id(loan_team_id);

    let resolved_jersey_number = game
        .teams
        .iter()
        .find(|team| team.id == loan_team_id)
        .and_then(|team| crate::roster::resolve_jersey_for(game, &player_snapshot, team));

    crate::turn::squad::refill_saved_eleven_slot_of(game, player_id);
    for team in &mut game.teams {
        team.remove_player_references(player_id);
    }

    // Captured before the player is borrowed mutably below.
    let closed_on = game.clock.current_date.format("%Y-%m-%d").to_string();

    let player = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
        .ok_or("be.error.playerNotFound")?;

    // A player his parent left off its senior list is registered by the club that borrows him, whose
    // place was checked; his parent held no place for him, so it holds none for his return either
    // (it registers him then only if it has one).
    let parent_held_a_place = player.squad_role != domain::player::SquadRole::Unregistered;
    if !parent_held_a_place {
        player.squad_role = domain::player::SquadRole::Senior;
    }
    player.team_id = Some(loan_team_id.to_string());
    player.jersey_number = resolved_jersey_number;
    player.transfer_listed = false;
    player.loan_listed = false;
    player.active_loan = Some(ActiveLoan {
        parent_team_id: parent_team_id.to_string(),
        loan_team_id: loan_team_id.to_string(),
        loan_team_name: None,
        start_date: start_date.to_string(),
        end_date: end_date.to_string(),
        wage_contribution_pct,
        buy_option_fee,
        loan_start_minutes: player.stats.minutes_played,
        loan_start_appearances: player.stats.appearances,
        development_reported_minutes: player.stats.minutes_played,
        development_reported_appearances: player.stats.appearances,
        terms_source: domain::player::LoanTermsSource::Agreed,
        return_place_held: parent_held_a_place,
    });
    // A loan is a movement, not a contract: he stays on his parent club's agreement.
    record_movement(
        player,
        PlayerMovementEntry {
            from_team_id: Some(parent_team_id.to_string()),
            from_team_name: Some(parent_team_name.clone()),
            to_team_id: Some(loan_team_id.to_string()),
            to_team_name: Some(loan_team_name.clone()),
            loan_end_date: Some(end_date.to_string()),
            ..PlayerMovementEntry::new(start_date, PlayerMovementKind::LoanStart)
        },
    );

    withdraw_pending_transfer_offers(player, &closed_on);

    for offer in &mut player.loan_offers {
        if matches!(
            offer.status,
            LoanOfferStatus::Pending | LoanOfferStatus::PendingRegistration
        ) {
            super::close_loan_offer(offer, LoanOfferStatus::Withdrawn, &closed_on);
        }
    }

    let article_id = format!(
        "loan_news_{}_{}_{}_{}",
        player_id, parent_team_id, loan_team_id, start_date
    );
    if !game.news.iter().any(|article| article.id == article_id) {
        game.news.push(crate::news::loan_move_article(
            &article_id,
            player_id,
            &player_snapshot.full_name,
            parent_team_id,
            &parent_team_name,
            loan_team_id,
            &loan_team_name,
            end_date,
            start_date,
        ));
    }

    Ok(())
}

pub(super) fn reserve_player_for_pending_loan(
    game: &mut Game,
    player_id: &str,
    accepted_offer_id: &str,
) -> Result<(), String> {
    let closed_on = game.clock.current_date.format("%Y-%m-%d").to_string();
    let player = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
        .ok_or("be.error.playerNotFound")?;

    if player.active_loan.is_some() {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }

    player.transfer_listed = false;
    player.loan_listed = false;
    withdraw_pending_transfer_offers(player, &closed_on);
    for offer in &mut player.loan_offers {
        if offer.id != accepted_offer_id && offer.status == LoanOfferStatus::Pending {
            super::close_loan_offer(offer, LoanOfferStatus::Withdrawn, &closed_on);
        }
    }

    Ok(())
}

pub(super) fn reserve_player_for_pending_transfer(
    game: &mut Game,
    player_id: &str,
    _accepted_offer_id: &str,
) -> Result<(), String> {
    let player = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
        .ok_or("be.error.playerNotFound")?;

    if player_has_active_or_pending_loan(player) {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }

    Ok(())
}

pub(super) fn transfer_buyer_can_register(
    game: &Game,
    buyer_team_id: &str,
    fee: u64,
    terms: &domain::transfer_terms::TransferTerms,
) -> bool {
    game.teams
        .iter()
        .find(|team| team.id == buyer_team_id)
        .is_some_and(|team| terms::fund_block(team, fee, terms).is_ok())
}

pub(super) fn ensure_transfer_cash_postable(
    game: &Game,
    buyer_id: &str,
    seller_id: &str,
    fee: u64,
) -> Result<(), String> {
    let fee_i64 = i64::try_from(fee).map_err(|_| "be.error.finance.amountOverflow".to_string())?;
    let date = game.clock.current_date.date_naive();
    crate::finances::validate_posts(
        game,
        &[
            crate::finances::PostRequest::new(
                buyer_id,
                -fee_i64,
                crate::finances::CashKind::TransferFeeOut,
                date,
            ),
            crate::finances::PostRequest::new(
                seller_id,
                fee_i64,
                crate::finances::CashKind::TransferFeeIn,
                date,
            ),
        ],
    )
}

/// The contract a club would give a player it buys: the buying club, his wage and the day it ends.
/// The wage and length the deal's terms name, or the buyer's standard ones (the ones a renewal is
/// judged by) where they name none. The player agreed to these (see `consent`); the board has not
/// been asked: [`buyers_contract_terms`] asks it, and a preview that only wants to show the figures
/// uses this.
pub(super) fn buyers_agreed_terms(
    game: &Game,
    player: &Player,
    buyer_team_id: &str,
    deal_terms: &TransferTerms,
) -> Result<(Team, u32, NaiveDate), String> {
    let buyer = game
        .teams
        .iter()
        .find(|team| team.id == buyer_team_id)
        .cloned()
        .ok_or("be.error.teamNotFound")?;
    let today = game.clock.current_date.date_naive();
    let (wage, standard_end) =
        standard_contract_terms(player, &buyer, today, deal_terms.player_weekly_wage)
            .ok_or(ERR_UNABLE_TO_CALCULATE_CONTRACT_END_DATE)?;
    let end = if deal_terms.player_contract_years > 0 {
        today
            .checked_add_months(chrono::Months::new(
                12 * u32::from(deal_terms.player_contract_years),
            ))
            .ok_or(ERR_UNABLE_TO_CALCULATE_CONTRACT_END_DATE)?
    } else {
        standard_end
    };
    Ok((buyer, wage, end))
}

/// Whether the board would let `buyer` pay `player` his standard wage, for the sweep
/// that asks it of many players for one buyer: the buyer's bill and senior counts come
/// in already worked out, so nothing here scans the world.
pub(super) fn buyer_can_pay_standard_wage(
    player: &Player,
    buyer: &Team,
    facts: &BuyerWageFacts,
    today: NaiveDate,
    deal_terms: &TransferTerms,
) -> bool {
    standard_contract_terms(player, buyer, today, deal_terms.player_weekly_wage)
        .is_some_and(|(wage, _)| facts.purchase_verdict(buyer, player, wage).permits())
}

/// [`buyers_standard_terms`], if the board lets the buyer pay them, through the one
/// wage rule. `Err` is the board's refusal, in the same words a renewal gets.
pub(super) fn buyers_contract_terms(
    game: &Game,
    player: &Player,
    buyer_team_id: &str,
    deal_terms: &TransferTerms,
) -> Result<(Team, u32, NaiveDate), String> {
    let (buyer, wage, end) = buyers_agreed_terms(game, player, buyer_team_id, deal_terms)?;
    if !purchase_wage_policy_verdict(game, &buyer, player, wage).permits() {
        return Err(renewal_wage_policy_error_message(&buyer));
    }
    ensure_place_for(game, player, buyer_team_id)?;
    Ok((buyer, wage, end))
}

/// Whether `buyer_team_id` has a place on its senior list for `player`: the same limit every
/// signing meets, with the places taken by purchases agreed and waiting to register reserved,
/// except the player's own deal. A player already registered with the club (a loan that becomes a
/// purchase) needs no new place.
fn ensure_place_for(game: &Game, player: &Player, buyer_team_id: &str) -> Result<(), String> {
    if player.team_id.as_deref() == Some(buyer_team_id) {
        return Ok(());
    }
    match super::registration::signing_place_refusal(game, buyer_team_id, &player.id) {
        None => Ok(()),
        // The manager's own list keeps the "your list" wording; any other club's list is named, so
        // a sale blocked by a buyer is never reported as the manager's own squad being full.
        Some(refusal) if game.manager.team_id.as_deref() == Some(buyer_team_id) => Err(refusal),
        Some(refusal) => Err(buyer_list_full_error(game, buyer_team_id, &refusal)),
    }
}

/// The refusal for a buyer other than the manager's club whose senior list has no place:
/// `be.error.transfers.buyerSquadFull` with the club's name and the count and limit the list
/// reported. The name is percent-encoded because club names carry spaces and punctuation.
fn buyer_list_full_error(game: &Game, buyer_team_id: &str, list_full_refusal: &str) -> String {
    let figures = list_full_refusal
        .split_once('?')
        .map_or("", |(_, figures)| figures);
    let figure = |name: &str| {
        figures
            .split('&')
            .find_map(|pair| {
                pair.strip_prefix(name)
                    .and_then(|rest| rest.strip_prefix('='))
            })
            .unwrap_or("")
    };
    format!(
        "{ERR_BUYER_SQUAD_FULL}?club={}&count={}&max={}",
        percent_encode(&game.team_name_or_id(buyer_team_id)),
        figure("count"),
        figure("max"),
    )
}

/// RFC 3986 percent-encoding of everything but unreserved characters, for a parameter value in an
/// error key (the frontend reads it back with `URLSearchParams`).
fn percent_encode(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

/// Whether `buyer_team_id` could be given the contract it would need to buy this
/// player. For the checks made before a deal is agreed, so that refusing afterwards
/// cannot leave one agreed with the player still at his club.
pub(super) fn ensure_buyer_can_pay_standard_wage(
    game: &Game,
    player_id: &str,
    buyer_team_id: &str,
    deal_terms: &TransferTerms,
) -> Result<(), String> {
    let player = ensure_wage_policy_permits(game, player_id, buyer_team_id, deal_terms)?;
    ensure_place_for(game, player, buyer_team_id)
}

/// The wage half of [`ensure_buyer_can_pay_standard_wage`], for the step before the player is
/// heard: the clubs may agree a fee while the senior list is full, because nothing is signed or
/// reserved until a contract is put to him, and that step asks for the place.
pub(super) fn ensure_wage_policy_permits<'game>(
    game: &'game Game,
    player_id: &str,
    buyer_team_id: &str,
    deal_terms: &TransferTerms,
) -> Result<&'game Player, String> {
    let player = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .ok_or("be.error.playerNotFound")?;
    let (buyer, wage, _) = buyers_agreed_terms(game, player, buyer_team_id, deal_terms)?;
    if !BuyerWageFacts::of_committed(game, buyer_team_id)
        .purchase_verdict(&buyer, player, wage)
        .permits()
    {
        return Err(renewal_wage_policy_error_message(&buyer));
    }
    Ok(player)
}

/// Whether the purchase of `player_id` would be refused for any reason other than a place on the
/// buyer's senior list, judged now and with nothing moved. A club that frees a place for a
/// signing asks this first: it does not let a player go for a purchase that was going to fail
/// anyway. The checks are the ones [`execute_transfer_with_terms`] makes, in its order, minus the
/// place.
pub(super) fn purchase_refusal_but_for_a_place(
    game: &Game,
    player_id: &str,
    to_team_id: &str,
    from_team_id: &str,
    fee: u64,
    terms: &TransferTerms,
) -> Result<(), String> {
    crate::squad_floor::ensure_departure_keeps_floor(game, player_id)?;
    let player = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .ok_or("be.error.playerNotFound")?;
    if player_has_active_or_pending_loan(player) {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }
    let (buyer, wage, _) = buyers_agreed_terms(game, player, to_team_id, terms)?;
    if !purchase_wage_policy_verdict(game, &buyer, player, wage).permits() {
        return Err(renewal_wage_policy_error_message(&buyer));
    }
    terms::validate_terms(terms)?;
    terms::ensure_completion_postable(game, player_id, to_team_id, from_team_id, fee, terms)
}

/// Moves a player between clubs with what the buyer attached to the fee: instalments, a sell-on clause, a
/// signing bonus, a promise to the player. The cash goes in one atomic posting, so a refusal
/// anywhere before it leaves nothing half done.
pub(super) fn execute_transfer_with_terms(
    game: &mut Game,
    player_id: &str,
    to_team_id: &str,
    from_team_id: &str,
    fee: u64,
    terms: &domain::transfer_terms::TransferTerms,
) -> Result<(), String> {
    // First, before anything moves: an agreement struck while the club had
    // players to spare can fall due after it has lost some.
    crate::squad_floor::ensure_departure_keeps_floor(game, player_id)?;
    let player_snapshot = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .cloned()
        .ok_or("be.error.playerNotFound")?;

    if player_has_active_or_pending_loan(&player_snapshot) {
        return Err(ERR_PLAYER_ALREADY_LOANED.into());
    }

    let from_team_name = game.team_name_or_id(from_team_id);
    let to_team_name = game.team_name_or_id(to_team_id);
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    let departing_starter_ids: Vec<String> = game
        .teams
        .iter()
        .find(|team| team.id == from_team_id)
        .filter(|team| team.starting_xi_ids.iter().any(|id| id == player_id))
        .map(|team| {
            team.starting_xi_ids
                .iter()
                .filter(|id| id.as_str() != player_id)
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    let resolved_jersey_number = game
        .teams
        .iter()
        .find(|team| team.id == to_team_id)
        .and_then(|team| crate::roster::resolve_jersey_for(game, &player_snapshot, team));

    // The buyer's terms, and the board's say on them, settled before any money moves so
    // that a refusal here cannot leave a half-done transfer.
    let (buying_team, new_wage, new_contract_end) =
        buyers_contract_terms(game, &player_snapshot, to_team_id, terms)?;

    terms::validate_terms(terms)?;
    let date = game.clock.current_date.date_naive();
    let deal = terms::Deal {
        player_id,
        to_team_id,
        from_team_id,
        fee,
        terms,
        date,
    };
    let settlement = terms::settle_cash(game, &deal)?;

    // Move player
    if let Some(p) = game.players.iter_mut().find(|p| p.id == player_id) {
        p.team_id = Some(to_team_id.to_string());
        p.jersey_number = resolved_jersey_number;
        p.transfer_listed = false;
        p.loan_listed = false;
        // The buyer's place for him was checked above (`ensure_place_for`): a player the seller had
        // left off its list is registered by the club that signed him.
        if p.squad_role == domain::player::SquadRole::Unregistered {
            p.squad_role = domain::player::SquadRole::Senior;
        }
        // Joining a club is signing with it: a new contract on the buyer's terms from
        // the day the move happens. Nothing of the seller's contract is carried over.
        record_movement(
            p,
            PlayerMovementEntry {
                from_team_id: Some(from_team_id.to_string()),
                from_team_name: Some(from_team_name.clone()),
                fee: Some(fee),
                ..contract_entry(
                    PlayerMovementKind::PermanentTransfer,
                    date,
                    &buying_team,
                    contract_record(date, new_contract_end, new_wage, ContractSource::Transfer),
                )
            },
        );
        // Remove from any starting XI
    }

    if !departing_starter_ids.is_empty() {
        for player in &mut game.players {
            if player.team_id.as_deref() == Some(from_team_id)
                && departing_starter_ids.iter().any(|id| id == &player.id)
            {
                player.morale = (i16::from(player.morale) - 4).clamp(0, 100) as u8;
            }
        }
    }

    // Envelope (transfer_budget) still mutates here. Cash is posted above.
    // Transfer fees do not change season income/expenses (same as develop).
    terms::apply_budgets(game, &deal, &settlement);
    if let Some(t) = game.teams.iter_mut().find(|t| t.id == to_team_id)
        && let Some(pos) = t.starting_xi_ids.iter().position(|id| id == player_id)
    {
        t.starting_xi_ids.remove(pos);
    }

    crate::turn::squad::refill_saved_eleven_slot(game, from_team_id, player_id);
    if let Some(t) = game.teams.iter_mut().find(|t| t.id == from_team_id) {
        // A departing player gives up every role, not just his place in the XI. Trimming the XI by
        // hand here used to leave him as the old club's captain and penalty taker.
        t.remove_player_references(player_id);
    }

    if should_generate_major_transfer_news(&player_snapshot, fee) {
        let article_id = format!(
            "transfer_news_{}_{}_{}_{}",
            player_id, from_team_id, to_team_id, today
        );
        if !game.news.iter().any(|article| article.id == article_id) {
            game.news.push(crate::news::major_transfer_article(
                &article_id,
                player_id,
                &player_snapshot.full_name,
                from_team_id,
                &from_team_name,
                to_team_id,
                &to_team_name,
                fee,
                &today,
            ));
        }
    }

    // Route through the competition log rather than writing straight to `game.league`.
    // `Game::sync_legacy_league` replaces that field with a clone of a competition, so a record
    // written only there is discarded the next time it runs, not merely misfiled. The loan
    // buy-option path has always gone through here.
    log_completed_transfer(
        game,
        CompletedTransfer {
            date: today,
            from_team_id: from_team_id.to_string(),
            to_team_id: to_team_id.to_string(),
            player_id: player_id.to_string(),
            fee,
        },
    );
    terms::record_obligations(game, &deal, &settlement);
    on_player_sold(game, player_id, from_team_id, to_team_id, fee);

    Ok(())
}

pub(super) fn finalize_successful_transfer_offer(
    game: &mut Game,
    player_id: &str,
    accepted_offer_id: &str,
) -> Result<(), String> {
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    let player = game
        .players
        .iter_mut()
        .find(|player| player.id == player_id)
        .ok_or("be.error.playerNotFound")?;

    for offer in &mut player.transfer_offers {
        if offer.id != accepted_offer_id && offer.status == TransferOfferStatus::Pending {
            close_transfer_offer(offer, TransferOfferStatus::Withdrawn, &today);
        }
    }

    for offer in &mut player.loan_offers {
        if offer.status == LoanOfferStatus::Pending {
            close_loan_offer(offer, LoanOfferStatus::Withdrawn, &today);
        }
    }

    Ok(())
}
pub(super) fn competition_contains_team(
    competition: &domain::league::League,
    team_id: &str,
) -> bool {
    competition
        .participant_ids
        .iter()
        .any(|participant_id| participant_id == team_id)
        || competition
            .standings
            .iter()
            .any(|entry| entry.team_id == team_id)
}
/// Files a completed move in exactly one competition's transfer log, which is what the save and
/// the transfer screens read. `game.league` is a mirror rebuilt from `game.competitions`, so it is
/// the last resort and only serves a legacy save that has no competitions yet.
pub(crate) fn log_completed_transfer(game: &mut Game, transfer: CompletedTransfer) {
    // A deal the user's club is part of goes in the user's own competition, because that is the one
    // `sync_legacy_league` copies into `game.league` — the only transfer log the news roundup and
    // the world transfer tab read. Picking by club order instead lets the two disagree: a sale to
    // another division files under the buyer, and a club playing a cup listed before its league
    // files under the cup. Either way the record exists and nothing ever shows it.
    let user_is_involved =
        game.manager.team_id.as_deref().is_some_and(|team_id| {
            team_id == transfer.from_team_id || team_id == transfer.to_team_id
        });

    let target_competition_index = user_is_involved
        .then(|| game.user_competition_index())
        .flatten()
        .or_else(|| {
            game.competitions.iter().position(|competition| {
                competition_contains_team(competition, &transfer.to_team_id)
            })
        })
        .or_else(|| {
            game.competitions.iter().position(|competition| {
                competition_contains_team(competition, &transfer.from_team_id)
            })
        })
        // Neither club plays anywhere the world knows about. Any competition keeps the record;
        // `game.league` does not, so reaching for it here would lose the move on the next sync.
        .or_else(|| (!game.competitions.is_empty()).then_some(0));

    if let Some(index) = target_competition_index {
        game.competitions[index].transfer_log.push(transfer);
        game.sync_legacy_league();
    } else if let Some(league) = &mut game.league {
        league.transfer_log.push(transfer);
    }
}
pub(super) fn should_generate_major_transfer_news(
    player: &domain::player::Player,
    fee: u64,
) -> bool {
    fee >= 1_000_000 || player.market_value >= 1_000_000
}
type DueTransferRegistration = (
    String,
    String,
    String,
    u64,
    domain::transfer_terms::TransferTerms,
);

/// The agreed purchases whose registration day has come, in the order of the players.
fn due_transfer_registrations(
    game: &Game,
    current_date: NaiveDate,
) -> Vec<DueTransferRegistration> {
    game.players
        .iter()
        .flat_map(|player| {
            player.transfer_offers.iter().filter_map(|offer| {
                if offer.status != TransferOfferStatus::PendingRegistration {
                    return None;
                }

                let registration_date = offer.registration_date.as_deref()?;
                let registration_date =
                    NaiveDate::parse_from_str(registration_date, "%Y-%m-%d").ok()?;
                if registration_date > current_date {
                    return None;
                }

                Some((
                    player.id.clone(),
                    offer.id.clone(),
                    offer.from_team_id.clone(),
                    offer.fee,
                    offer.terms.clone(),
                ))
            })
        })
        .collect()
}

pub fn process_pending_transfer_registrations(game: &mut Game) {
    if !transfer_window_is_open(game) {
        return;
    }

    let current_date = game.clock.current_date.date_naive();
    let today = current_date.format("%Y-%m-%d").to_string();
    let user_team_id = game.manager.team_id.clone();
    for (player_id, offer_id, buyer_team_id, fee, terms) in
        due_transfer_registrations(game, current_date)
    {
        let player_snapshot = game
            .players
            .iter()
            .find(|player| player.id == player_id)
            .cloned();
        let from_team_id = player_snapshot.as_ref().and_then(|player| {
            player
                .team_id
                .as_deref()
                .filter(|team_id| *team_id != buyer_team_id)
                .map(str::to_string)
        });
        use domain::player::TransferRegistrationFailureReason as Failure;
        // What the refusal was exactly, for the manager's message; the saved reason keeps its
        // four values, so an earlier version of the game still opens the career.
        let mut refusal: Option<String> = None;
        let registration_result = (|| {
            let player = player_snapshot.as_ref().ok_or(Failure::PlayerUnavailable)?;
            if player_has_active_or_pending_loan(player) {
                return Err(Failure::LoanConflict);
            }
            let from_team_id = from_team_id.as_deref().ok_or(Failure::PlayerUnavailable)?;
            if !transfer_buyer_can_register(game, &buyer_team_id, fee, &terms) {
                return Err(Failure::InsufficientFunds);
            }
            if !still_agrees(game, &player_id, &buyer_team_id, &terms) {
                refusal = Some(super::consent::ERR_PLAYER_REFUSES_MOVE.to_string());
                return Err(Failure::RegistrationBlocked);
            }
            execute_transfer_with_terms(
                game,
                &player_id,
                &buyer_team_id,
                from_team_id,
                fee,
                &terms,
            )
            .map_err(|error| {
                refusal = Some(error);
                Failure::RegistrationBlocked
            })?;
            finalize_successful_transfer_offer(game, &player_id, &offer_id)
                .map_err(|_| Failure::RegistrationBlocked)
        })();
        let failure_reason = registration_result.err();
        let executed = failure_reason.is_none();

        if let Some(player) = game
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            && let Some(offer) = player
                .transfer_offers
                .iter_mut()
                .find(|offer| offer.id == offer_id)
        {
            if executed {
                offer.status = TransferOfferStatus::Accepted;
                offer.registration_date = Some(today.clone());
                offer.registration_failure_reason = None;
                offer.suggested_counter_fee = None;
            } else {
                // The agreement lapsed months after it was struck, so retention has to run from
                // the withdrawal rather than from an arrival date already outside the window.
                close_transfer_offer(offer, TransferOfferStatus::Withdrawn, &today);
                offer.registration_failure_reason = failure_reason;
            }
        }
        if executed && let Some(seller_team_id) = from_team_id.as_deref() {
            notify_transfer_agreement(game, &player_id, &offer_id, seller_team_id);
        }

        if let Some(reason) = failure_reason
            && let Some(player) = player_snapshot.as_ref()
            && let Some(offer) = player
                .transfer_offers
                .iter()
                .find(|offer| offer.id == offer_id)
            && let Some(user_club_id) = user_team_id.as_deref()
            && (user_club_id == buyer_team_id || Some(user_club_id) == player.contract_club_id())
        {
            let message = crate::messages::transfer_registration_failed_message(
                offer,
                player,
                user_club_id,
                &game.team_name_or_id(&buyer_team_id),
                crate::messages::RegistrationRefusal {
                    reason,
                    error: refusal.as_deref(),
                },
                &today,
            );
            crate::inbox::emit(game, message);
        }
    }
}
type DueLoanRegistration = (String, String, String, String, String, u8, Option<u64>);

/// The agreed loans whose first day has come, in the order of the players.
fn due_loan_registrations(game: &Game, current_date: NaiveDate) -> Vec<DueLoanRegistration> {
    game.players
        .iter()
        .flat_map(|player| {
            player.loan_offers.iter().filter_map(|offer| {
                if offer.status != LoanOfferStatus::PendingRegistration {
                    return None;
                }

                let start_date = NaiveDate::parse_from_str(&offer.start_date, "%Y-%m-%d").ok()?;
                if start_date > current_date {
                    return None;
                }

                Some((
                    player.id.clone(),
                    offer.id.clone(),
                    offer.parent_team_id.clone(),
                    offer.from_team_id.clone(),
                    offer.end_date.clone(),
                    offer.wage_contribution_pct,
                    offer.buy_option_fee,
                ))
            })
        })
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum LoanStartRefusal {
    /// He has moved, is on loan elsewhere, or the dates no longer fit his contract.
    NotPossible,
    /// Everything else holds and the borrower cannot carry his wage any more.
    NoWageRoom,
}

/// Whether a loan agreed earlier can still start today. The wage is judged last: it is the reason
/// only when it is the one thing in the way.
fn loan_can_start(
    game: &Game,
    player_id: &str,
    parent_team_id: &str,
    loan_team_id: &str,
    end_date: &str,
    wage_contribution_pct: u8,
) -> Result<(), LoanStartRefusal> {
    let today = game.clock.current_date.date_naive();
    let player = game
        .players
        .iter()
        .find(|player| player.id == player_id)
        .filter(|player| {
            player.team_id.as_deref() == Some(parent_team_id) && player.active_loan.is_none()
        })
        .ok_or(LoanStartRefusal::NotPossible)?;
    NaiveDate::parse_from_str(end_date, "%Y-%m-%d")
        .ok()
        .filter(|end| *end > today && validate_loan_end_before_contract(player, *end).is_ok())
        .ok_or(LoanStartRefusal::NotPossible)?;
    // Every borrower, not only the user's club, as `transfer_buyer_can_register` does for
    // permanent moves: finances can sink between agreement and window.
    validate_loan_borrower_affordability(game, loan_team_id, player, wage_contribution_pct)
        .map_err(|_| LoanStartRefusal::NoWageRoom)
}

pub fn process_pending_loan_registrations(game: &mut Game) {
    if !transfer_window_is_open(game) {
        return;
    }

    let current_date = game.clock.current_date.date_naive();
    let today = current_date.format("%Y-%m-%d").to_string();
    for (
        player_id,
        offer_id,
        parent_team_id,
        loan_team_id,
        end_date,
        wage_contribution_pct,
        buy_option_fee,
    ) in due_loan_registrations(game, current_date)
    {
        let start = loan_can_start(
            game,
            &player_id,
            &parent_team_id,
            &loan_team_id,
            &end_date,
            wage_contribution_pct,
        );
        let wage_room_gone = start == Err(LoanStartRefusal::NoWageRoom);

        let executed = start.is_ok()
            && execute_loan(
                game,
                &player_id,
                &parent_team_id,
                &loan_team_id,
                &today,
                &end_date,
                wage_contribution_pct,
                buy_option_fee,
            )
            .is_ok();

        if let Some(player) = game
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            && let Some(offer) = player
                .loan_offers
                .iter_mut()
                .find(|offer| offer.id == offer_id)
        {
            if executed {
                offer.status = LoanOfferStatus::Accepted;
                offer.start_date = today.clone();
                // `execute_loan` withdraws every live loan offer on the player, including this
                // one, so the agreement arrives here carrying a closure stamp it did not earn.
                offer.closed_on = None;
            } else {
                // See the permanent path above: retention runs from the withdrawal.
                close_loan_offer(offer, LoanOfferStatus::Withdrawn, &today);
            }
        }
        if !executed {
            notify_loan_registration_failed(
                game,
                &player_id,
                &offer_id,
                &parent_team_id,
                &loan_team_id,
                wage_room_gone,
            );
        }
    }
}

/// Tells the manager that a loan his club agreed, either way, did not start when it was due. A
/// failed purchase always said so; a failed loan only disappeared (RC32).
fn notify_loan_registration_failed(
    game: &mut Game,
    player_id: &str,
    offer_id: &str,
    parent_team_id: &str,
    loan_team_id: &str,
    wage_room_gone: bool,
) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    if club != parent_team_id && club != loan_team_id {
        return;
    }
    let Some(player) = game.players.iter().find(|p| p.id == player_id) else {
        return;
    };
    let message = crate::messages::loan_registration_failed_message(
        player,
        offer_id,
        &club,
        &game.team_name_or_id(loan_team_id),
        wage_room_gone,
        &game.clock.current_date.format("%Y-%m-%d").to_string(),
    );
    crate::inbox::emit(game, message);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfers::tests::{make_game, sample_attributes};

    fn pending_transfer_game(user_is_seller: bool) -> Game {
        let mut game = make_game();
        let seller = if user_is_seller { "team1" } else { "team2" };
        let buyer = if user_is_seller { "team2" } else { "team1" };
        game.players[0].team_id = Some(seller.to_string());
        game.players[0].adopt_legacy_contract();
        game.players[0].transfer_offers.push(
            serde_json::from_value(serde_json::json!({
                "id": "registration-offer", "from_team_id": buyer, "fee": 800_000,
                "wage_offered": 0, "status": "PendingRegistration", "date": "2025-12-01",
                "registration_date": "2026-01-12"
            }))
            .unwrap(),
        );
        for (position, count) in [
            (Position::Goalkeeper, 3),
            (Position::Defender, 5),
            (Position::Midfielder, 5),
            (Position::Forward, 3),
        ] {
            for index in 0..count {
                let id = format!("depth-{position:?}-{index}");
                let mut player = Player::new(
                    id.clone(),
                    id.clone(),
                    id,
                    "1998-01-01".to_string(),
                    "England".to_string(),
                    position.clone(),
                    sample_attributes(),
                );
                player.team_id = Some(seller.to_string());
                game.players.push(player);
            }
        }
        game
    }

    fn assert_registration_failure(game: &Game, reason: &str) {
        assert_registration_failure_worded(game, reason, reason);
    }

    /// The same, for a refusal whose message names its cause more exactly than the saved reason.
    fn assert_registration_failure_worded(game: &Game, reason: &str, wording: &str) {
        let offer = &game.players[0].transfer_offers[0];
        assert_eq!(offer.status, TransferOfferStatus::Withdrawn);
        assert_eq!(offer.closed_on.as_deref(), Some("2026-01-12"));
        assert_eq!(
            serde_json::to_value(offer).unwrap()["registration_failure_reason"],
            reason
        );
        let messages: Vec<_> = game
            .messages
            .iter()
            .filter(|message| {
                message.subject_key.as_deref() == Some("be.msg.transferRegistrationFailed.subject")
            })
            .collect();
        assert_eq!(messages.len(), 1);
        assert_eq!(
            messages[0].context.player_id.as_deref(),
            Some("player-award")
        );
        assert_eq!(
            messages[0].context.team_id.as_deref(),
            game.manager.team_id.as_deref()
        );
        assert_eq!(messages[0].i18n_params["player"], "Golden Boot");
        assert_eq!(
            messages[0].i18n_params.get("start").map(String::as_str),
            Some("2026-01-12")
        );
        assert_eq!(
            messages[0].i18n_params["buyer"],
            game.team_name_or_id(&offer.from_team_id)
        );
        assert_eq!(
            messages[0].body_key.as_deref(),
            Some(format!("be.msg.transferRegistrationFailed.{wording}").as_str())
        );
    }

    /// Given an agreed transfer and reduced cash, when registration is due, then the buyer gets a funds explanation without being charged.
    #[test]
    fn a_buyer_with_insufficient_cash_is_told_why_registration_failed() {
        let mut game = pending_transfer_game(false);
        game.teams[0].finance = 799_999;
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure(&game, "InsufficientFunds");
        assert_eq!(game.players[0].team_id.as_deref(), Some("team2"));
        assert_eq!(game.teams[0].finance, 799_999);
        assert_eq!(game.teams[0].transfer_budget, 5_000_000);
    }

    /// Given an agreed transfer and reduced transfer budget, when registration is due, then the buyer gets a funds explanation.
    #[test]
    fn a_buyer_with_insufficient_budget_is_told_why_registration_failed() {
        let mut game = pending_transfer_game(false);
        game.teams[0].transfer_budget = 799_999;
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure(&game, "InsufficientFunds");
        assert_eq!(game.teams[0].finance, 5_000_000);
        assert_eq!(game.teams[0].transfer_budget, 799_999);
    }

    /// Given competing due agreements, when the first consumes the remaining budget, then the second fails with an explicit funds reason.
    #[test]
    fn competing_registrations_explain_the_deal_that_cannot_be_funded() {
        let mut game = pending_transfer_game(false);
        let mut other = game.players[0].clone();
        other.id = "second-player".to_string();
        other.transfer_offers[0].id = "second-offer".to_string();
        game.players.push(other);
        game.teams[0].transfer_budget = 1_000_000;
        process_pending_transfer_registrations(&mut game);
        assert_eq!(
            game.players[0].transfer_offers[0].status,
            TransferOfferStatus::Accepted
        );
        assert_eq!(game.teams[0].transfer_budget, 200_000);
        let failed = game.players.last().unwrap();
        assert_eq!(failed.team_id.as_deref(), Some("team2"));
        assert_eq!(
            serde_json::to_value(&failed.transfer_offers[0]).unwrap()["registration_failure_reason"],
            "InsufficientFunds"
        );
        assert_eq!(
            game.messages
                .iter()
                .filter(|m| m.subject_key.as_deref()
                    == Some("be.msg.transferRegistrationFailed.subject"))
                .count(),
            1
        );
    }

    /// Given an agreed transfer and an active loan, when registration is due, then the manager gets a loan-conflict explanation.
    #[test]
    fn an_active_loan_explains_a_failed_transfer_registration() {
        let mut game = pending_transfer_game(false);
        game.players[0].active_loan = Some(ActiveLoan {
            parent_team_id: "team2".to_string(),
            loan_team_id: "team1".to_string(),
            loan_team_name: None,
            start_date: "2026-01-01".to_string(),
            end_date: "2026-05-01".to_string(),
            wage_contribution_pct: 50,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: domain::player::LoanTermsSource::Agreed,
            return_place_held: true,
        });
        game.players[0].team_id = Some("team1".to_string());
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure(&game, "LoanConflict");
        assert!(game.players[0].active_loan.is_some());
    }

    /// Given an agreed transfer and a pending loan, when registration is due, then the manager gets a loan-conflict explanation.
    #[test]
    fn a_pending_loan_explains_a_failed_transfer_registration() {
        let mut game = pending_transfer_game(false);
        game.players[0].loan_offers.push(
            serde_json::from_value(serde_json::json!({
                "id":"pending-loan", "from_team_id":"team1", "parent_team_id":"team2",
                "start_date":"2026-01-12", "end_date":"2026-05-01", "wage_contribution_pct":50,
                "status":"PendingRegistration", "date":"2025-12-01"
            }))
            .unwrap(),
        );
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure(&game, "LoanConflict");
    }

    /// Given a player no longer at a selling club, when registration is due, then the manager gets an availability explanation.
    #[test]
    fn an_unavailable_player_explains_a_failed_transfer_registration() {
        let mut game = pending_transfer_game(false);
        game.players[0].team_id = None;
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure(&game, "PlayerUnavailable");
        assert!(game.players[0].team_id.is_none());
    }

    /// Given a seller whose squad can no longer spare the player, when execution refuses registration, then the manager is notified without a debit.
    #[test]
    fn a_final_registration_refusal_is_not_silent() {
        let mut game = pending_transfer_game(false);
        game.players.truncate(1);
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure_worded(&game, "RegistrationBlocked", "SellerSquadShort");
        assert_eq!(game.players[0].team_id.as_deref(), Some("team2"));
        assert_eq!(game.teams[0].finance, 5_000_000);
    }

    /// Registers `count` more seniors at team1.
    fn fill_buyers_list(game: &mut Game, count: usize) {
        for index in 0..count {
            let mut senior = game.players[1].clone();
            senior.id = format!("filler-{index}");
            senior.team_id = Some("team1".to_string());
            game.players.push(senior);
        }
    }

    /// Given an agreed purchase and a senior list that has since filled
    /// When registration is due, and again the next day
    /// Then the manager is told, once, that no senior place was free; no money or player moves.
    #[test]
    fn a_full_senior_list_is_named_as_the_reason_a_registration_failed() {
        let mut game = pending_transfer_game(false);
        let registered = crate::contracts::squad_capacity(&game, "team1").registered_seniors;
        fill_buyers_list(&mut game, 30 - registered);
        process_pending_transfer_registrations(&mut game);
        game.clock.advance_days(1);
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure_worded(&game, "RegistrationBlocked", "NoSeniorPlace");
        assert_eq!(game.players[0].team_id.as_deref(), Some("team2"));
        assert_eq!(game.teams[0].finance, 5_000_000);
    }

    /// Given the same agreement and full list
    /// When a place is freed before the day and the registrations are run twice
    /// Then he registers exactly once: one fee, one club, no failure message.
    #[test]
    fn a_place_freed_in_time_registers_the_deal_exactly_once() {
        let mut game = pending_transfer_game(false);
        let registered = crate::contracts::squad_capacity(&game, "team1").registered_seniors;
        fill_buyers_list(&mut game, 30 - registered);
        assert!(signing_place_refusal(&game, "team1", "player-award").is_some());
        game.players.pop();
        let places = crate::signing_place::signing_place(&game, "team1", "player-award").unwrap();
        assert!(places.own_place_held && places.places_to_free == 0);

        process_pending_transfer_registrations(&mut game);
        process_pending_transfer_registrations(&mut game);

        assert_eq!(game.players[0].team_id.as_deref(), Some("team1"));
        assert_eq!(game.teams[0].finance, 5_000_000 - 800_000);
        assert_eq!(
            crate::contracts::squad_capacity(&game, "team1").registered_seniors,
            30
        );
        assert!(
            game.messages
                .iter()
                .all(|m| m.subject_key.as_deref()
                    != Some("be.msg.transferRegistrationFailed.subject"))
        );
    }

    /// A loan agreed by `team1` for a player of `team2`, due on the first day of the window.
    fn pending_loan_game(user_is_seller: bool) -> Game {
        let mut game = pending_transfer_game(user_is_seller);
        game.players[0].transfer_offers.clear();
        game.players[0].loan_offers.push(
            serde_json::from_value(serde_json::json!({
                "id":"pending-loan", "from_team_id":"team1", "parent_team_id":"team2",
                "start_date":"2026-01-12", "end_date":"2026-05-01", "wage_contribution_pct":100,
                "status":"PendingRegistration", "date":"2025-12-01"
            }))
            .unwrap(),
        );
        game
    }

    fn loan_failures(game: &Game) -> Vec<&str> {
        game.messages
            .iter()
            .filter(|m| m.subject_key.as_deref() == Some("be.msg.loanRegistrationFailed.subject"))
            .filter_map(|m| m.body_key.as_deref())
            .collect()
    }

    /// Given an agreed loan whose player has moved meanwhile, and a borrower without wage room
    /// When it is due
    /// Then the club that lends or borrows is told it was not possible, not that wages stopped it.
    #[test]
    fn a_loan_whose_player_has_moved_is_not_blamed_on_wages() {
        for lending in [false, true] {
            let mut game = pending_loan_game(lending);
            game.players[0].team_id = Some("elsewhere".to_string());
            game.teams[0].wage_budget = 0;
            game.teams[0].finance = -1_000_000;
            process_pending_loan_registrations(&mut game);
            assert_eq!(
                loan_failures(&game),
                ["be.msg.loanRegistrationFailed.NotPossible"],
                "lending: {lending}"
            );
        }
    }

    /// Given a loan agreed between two clubs neither of which is the manager's
    /// When it cannot start
    /// Then it is withdrawn and he hears nothing of it.
    #[test]
    fn a_failed_loan_between_other_clubs_is_not_told() {
        let mut game = pending_loan_game(false);
        game.manager.team_id = Some("team3".to_string());
        game.players[0].team_id = Some("elsewhere".to_string());
        process_pending_loan_registrations(&mut game);
        assert_eq!(
            game.players[0].loan_offers[0].status,
            LoanOfferStatus::Withdrawn
        );
        assert!(loan_failures(&game).is_empty());
    }

    /// Given a loan agreed by the manager's club and wage room that has since gone
    /// When the loan is due to start, and again the next day
    /// Then it is withdrawn and he is told once, by name, that the wage room was gone.
    #[test]
    fn a_loan_that_cannot_start_is_not_silent() {
        let mut game = pending_loan_game(false);
        game.teams[0].wage_budget = 0;
        game.teams[0].finance = -1_000_000;
        process_pending_loan_registrations(&mut game);
        game.clock.advance_days(1);
        process_pending_loan_registrations(&mut game);
        assert_eq!(
            game.players[0].loan_offers[0].status,
            LoanOfferStatus::Withdrawn
        );
        let told: Vec<_> = game
            .messages
            .iter()
            .filter(|m| m.subject_key.as_deref() == Some("be.msg.loanRegistrationFailed.subject"))
            .collect();
        assert_eq!(told.len(), 1);
        assert_eq!(
            told[0].body_key.as_deref(),
            Some("be.msg.loanRegistrationFailed.NoWageRoom")
        );
        assert_eq!(told[0].i18n_params["player"], "Golden Boot");
    }

    /// Given the user's agreed sale to an unaffordable AI buyer, when registration is due, then the seller also receives the failure explanation.
    #[test]
    fn the_user_selling_club_is_told_why_registration_failed() {
        let mut game = pending_transfer_game(true);
        game.teams[1].transfer_budget = 0;
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure(&game, "InsufficientFunds");
    }

    /// Given an AI-to-AI agreement, when registration cannot be funded, then the reason is retained without messaging an unrelated manager.
    #[test]
    fn an_ai_registration_failure_keeps_its_reason_without_an_unrelated_message() {
        let mut game = pending_transfer_game(false);
        let mut unrelated_team = game.teams[0].clone();
        unrelated_team.id = "team3".to_string();
        game.teams.push(unrelated_team);
        game.manager.team_id = Some("team3".to_string());
        game.teams[0].finance = 0;
        process_pending_transfer_registrations(&mut game);
        assert_eq!(
            serde_json::to_value(&game.players[0].transfer_offers[0]).unwrap()["registration_failure_reason"],
            "InsufficientFunds"
        );
        assert!(game.messages.is_empty());
    }

    /// Given a failed agreement saved and reloaded, when registration runs again after its inbox message is deleted, then its reason survives and no duplicate is emitted.
    #[test]
    fn a_failed_registration_survives_reload_without_duplicate_notifications() {
        let mut game = pending_transfer_game(false);
        game.teams[0].finance = 0;
        process_pending_transfer_registrations(&mut game);
        assert_registration_failure(&game, "InsufficientFunds");
        game.messages.clear();
        let mut loaded: Game =
            serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();
        process_pending_transfer_registrations(&mut loaded);
        assert!(loaded.messages.is_empty());
        assert_eq!(
            serde_json::to_value(&loaded.players[0].transfer_offers[0]).unwrap()["registration_failure_reason"],
            "InsufficientFunds"
        );
    }

    /// Given an affordable agreement read from JSON without the new reason field, when registration succeeds, then no failure reason or failure notification is added.
    #[test]
    fn a_successful_registration_has_no_failure_reason() {
        let mut game = pending_transfer_game(false);
        process_pending_transfer_registrations(&mut game);
        assert_eq!(
            game.players[0].transfer_offers[0].status,
            TransferOfferStatus::Accepted
        );
        assert!(serde_json::to_value(&game.players[0].transfer_offers[0]).unwrap()["registration_failure_reason"].is_null());
        assert_eq!(game.teams[0].finance, 4_200_000);
        assert_eq!(game.messages.len(), 1);
        assert_eq!(
            game.messages[0].subject_key.as_deref(),
            Some("be.msg.transferComplete.subject")
        );
    }

    /// Given a future registration date, when today's registration sweep runs, then the agreement stays pending and no failure is reported.
    #[test]
    fn a_future_agreement_is_not_reported_as_a_registration_failure() {
        let mut game = pending_transfer_game(false);
        game.players[0].transfer_offers[0].registration_date = Some("2026-01-13".to_string());
        game.teams[0].finance = 0;
        process_pending_transfer_registrations(&mut game);
        assert_eq!(
            game.players[0].transfer_offers[0].status,
            TransferOfferStatus::PendingRegistration
        );
        assert!(game.messages.is_empty());
    }

    /// Given a closed window, when the registration sweep runs, then the agreement stays pending without a failure notice.
    #[test]
    fn a_closed_window_does_not_report_a_registration_failure() {
        let mut game = pending_transfer_game(false);
        game.season_context.transfer_window.status = TransferWindowStatus::Closed;
        game.teams[0].finance = 0;
        process_pending_transfer_registrations(&mut game);
        assert_eq!(
            game.players[0].transfer_offers[0].status,
            TransferOfferStatus::PendingRegistration
        );
        assert!(game.messages.is_empty());
    }
}

#[cfg(test)]
mod acceptance_tests {
    use super::super::tests::{acceptance_game, assert_acceptance_notice};
    use super::*;
    use chrono::{TimeZone, Utc};
    fn due_game(user_buys: bool) -> Game {
        let mut game = acceptance_game(if user_buys { "team2" } else { "team1" }, false);
        let buyer = if user_buys { "team1" } else { "team2" };
        super::super::bids::upsert_transfer_offer(
            &mut game.players[0],
            buyer,
            600_001,
            TransferOfferStatus::PendingRegistration,
            "2025-12-12",
            None,
            1,
            None,
            Some("2026-01-12".into()),
        );
        game
    }
    fn completes(user_buys: bool) {
        let mut game = due_game(user_buys);
        process_pending_transfer_registrations(&mut game);
        let message = assert_acceptance_notice(
            &game,
            if user_buys {
                "be.msg.transferComplete.body"
            } else {
                "be.msg.transferComplete.bodySold"
            },
            "",
        );
        assert_eq!(message.i18n_params["fee"], "600001");
        assert_eq!(
            game.players[0].transfer_offers[0].status,
            TransferOfferStatus::Accepted
        );
    }
    /// Given a due purchase, when registered, then the user buyer receives one completion notice.
    #[test]
    fn a_registered_purchase_notifies_the_buyer() {
        completes(true);
    }
    /// Given a due sale, when registered, then the user seller receives one departure notice.
    #[test]
    fn a_registered_sale_notifies_the_seller() {
        completes(false);
    }
    /// Given an unaffordable due transfer, when registration fails, then no completion notice is sent.
    #[test]
    fn a_failed_registration_sends_no_completion_notice() {
        let mut game = due_game(true);
        game.teams[0].finance = 0;
        process_pending_transfer_registrations(&mut game);
        assert!(
            !game
                .messages
                .iter()
                .any(|m| m.subject_key.as_deref() == Some("be.msg.transferComplete.subject"))
        );
    }
    /// Given a due AI-to-AI transfer, when registered, then an unrelated manager receives no notice.
    #[test]
    fn an_unrelated_manager_receives_no_completion_notice() {
        let mut game = due_game(true);
        game.manager.team_id = Some("unrelated".into());
        process_pending_transfer_registrations(&mut game);
        assert!(game.messages.is_empty());
    }
    /// Given a completed transfer whose notice was deleted, when the save reloads and processing repeats, then the ledger prevents a duplicate.
    #[test]
    fn a_deleted_completion_notice_stays_deleted_after_reload() {
        let mut game = due_game(true);
        process_pending_transfer_registrations(&mut game);
        assert_acceptance_notice(&game, "be.msg.transferComplete.body", "");
        let id = game.messages[0].id.clone();
        game.messages.clear();
        let mut loaded: Game =
            serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();
        process_pending_transfer_registrations(&mut loaded);
        assert!(loaded.messages.is_empty());
        assert!(loaded.emitted_events.contains(&id));
    }
    /// Given a deferred purchase and its agreement notice, when registration falls due, then a distinct completion notice is sent.
    #[test]
    fn a_deferred_agreement_gets_a_separate_completion_notice() {
        let mut game = acceptance_game("team2", true);
        make_transfer_bid(&mut game, "player-award", 2_000_001).unwrap();
        assert_acceptance_notice(&game, "be.msg.transferAgreed.body", "2026-07-02");
        let id = game.messages[0].id.clone();
        game.clock.current_date = Utc.with_ymd_and_hms(2026, 7, 2, 12, 0, 0).unwrap();
        game.season_context.transfer_window.status = TransferWindowStatus::Open;
        process_pending_transfer_registrations(&mut game);
        assert_eq!(game.messages.len(), 2);
        assert_ne!(game.messages[1].id, id);
        assert_eq!(
            game.messages[1].body_key.as_deref(),
            Some("be.msg.transferComplete.body")
        );
    }
}
