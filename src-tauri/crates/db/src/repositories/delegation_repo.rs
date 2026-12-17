use domain::delegation::DelegationState;
use rusqlite::{Connection, OptionalExtension, params};

const GAME_PERSISTENCE_LOAD_ERROR: &str = "be.error.gamePersistence.loadFailed";
const GAME_PERSISTENCE_WRITE_ERROR: &str = "be.error.gamePersistence.writeFailed";

/// Stores what the manager has delegated to the staff. Runs in the caller's transaction.
pub fn replace_delegation(conn: &Connection, state: &DelegationState) -> Result<(), String> {
    let json =
        serde_json::to_string(state).map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    conn.execute(
        "INSERT OR REPLACE INTO staff_delegation (id, state_json) VALUES (1, ?1)",
        params![json],
    )
    .map_err(|_| GAME_PERSISTENCE_WRITE_ERROR.to_string())?;
    Ok(())
}

/// The stored delegation; a save from before delegation existed has none and gets the default
/// (nothing delegated).
pub fn load_delegation(conn: &Connection) -> Result<DelegationState, String> {
    let json: Option<String> = conn
        .query_row(
            "SELECT state_json FROM staff_delegation WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;
    match json {
        Some(json) => {
            let mut state: DelegationState =
                serde_json::from_str(&json).map_err(|_| GAME_PERSISTENCE_LOAD_ERROR.to_string())?;
            // A save from before a duty existed has no setting for it.
            state.complete_settings();
            Ok(state)
        }
        None => Ok(DelegationState::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game_database::GameDatabase;
    use domain::delegation::{Duty, ProposalAction};

    /// Given a delegation saved before F5.4 (no sales memory, no protected players, no Total
    /// authority) in the database's own JSON
    /// When it is loaded
    /// Then it loads with none of them: nothing is granted that was not asked for.
    #[test]
    fn a_delegation_saved_before_total_authority_loads_without_it() {
        let db = GameDatabase::open_in_memory().unwrap();
        let old = r#"{"settings":[{"duty":"Offers","delegated":true,"confirm_major":false}],
            "limits":{"max_staff_wage":5000,"max_player_wage":15000,"max_commitment":3000000,
            "max_transfer_fee":0}}"#;
        db.conn()
            .execute(
                "INSERT OR REPLACE INTO staff_delegation (id, state_json) VALUES (1, ?1)",
                params![old],
            )
            .unwrap();
        let loaded = load_delegation(db.conn()).unwrap();
        assert!(!loaded.limits.finance_bound);
        assert!(loaded.protected_players.is_empty());
        assert!(loaded.sales.offers.is_empty() && loaded.sales.listed.is_empty());
    }

    /// Given a "Full" delegation saved before the tactical duty existed
    /// When the save is loaded
    /// Then it is still "Full" and the new duty is delegated like the others.
    #[test]
    fn a_full_delegation_saved_before_the_tactics_duty_loads_as_full() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut state = DelegationState::default();
        state.apply_mode(domain::delegation::DelegationMode::Full);
        state.settings.retain(|s| s.duty != Duty::Tactics);
        replace_delegation(db.conn(), &state).unwrap();

        let loaded = load_delegation(db.conn()).unwrap();

        assert_eq!(loaded.mode(), domain::delegation::DelegationMode::Full);
        assert!(loaded.is_delegated(Duty::Tactics));
    }

    /// Given an override in force and a fingerprint of what the assistant last wrote
    /// When the game is saved and loaded
    /// Then both are kept: the assistant still stands back after a reload.
    #[test]
    fn an_override_survives_a_reload() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut state = DelegationState::default();
        state.set(Duty::Lineup, true, false);
        state.record_applied(Duty::Lineup, "a,b,c");
        state.stand_back(Duty::Lineup, "2026-08-12");
        replace_delegation(db.conn(), &state).unwrap();

        let loaded = load_delegation(db.conn()).unwrap();

        assert_eq!(loaded.applied(Duty::Lineup), Some("a,b,c"));
        assert!(loaded.is_standing_back(Duty::Lineup, "2026-08-11"));
    }

    /// Given training owned by a named coach, with a proposal for a raised load waiting
    /// When the game is saved and loaded
    /// Then the owner and the proposal are kept: nothing reverts to the assistant on a reload.
    #[test]
    fn a_named_duty_owner_survives_a_reload() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut state = DelegationState::default();
        state.set(Duty::Training, true, true);
        state
            .settings
            .iter_mut()
            .find(|s| s.duty == Duty::Training)
            .unwrap()
            .owner = Some("coach-7".into());
        replace_delegation(db.conn(), &state).unwrap();

        let loaded = load_delegation(db.conn()).unwrap();

        assert_eq!(loaded.owner(Duty::Training), Some("coach-7"));
        assert_eq!(loaded.owner(Duty::Youth), None);
    }

    /// Given a delegation saved before duties had owners
    /// When it is loaded
    /// Then every duty is the assistant's, which is what it always was.
    #[test]
    fn a_delegation_saved_before_owners_loads_with_the_assistant_in_charge() {
        let db = GameDatabase::open_in_memory().unwrap();
        let old = r#"{"settings":[{"duty":"Training","delegated":true,"confirm_major":true}]}"#;
        db.conn()
            .execute(
                "INSERT OR REPLACE INTO staff_delegation (id, state_json) VALUES (1, ?1)",
                params![old],
            )
            .unwrap();
        let loaded = load_delegation(db.conn()).unwrap();
        assert!(loaded.is_delegated(Duty::Training));
        assert_eq!(loaded.owner(Duty::Training), None);
    }

    /// Given a delegation saved before negotiation policies existed
    /// When it is loaded
    /// Then it negotiates as balanced, for twenty-five players, replacements first.
    #[test]
    fn a_delegation_saved_before_policies_negotiates_as_balanced() {
        let db = GameDatabase::open_in_memory().unwrap();
        let old = r#"{"settings":[],"recruitment":{"shelved":[],"active":[],"approaches":[]}}"#;
        db.conn()
            .execute(
                "INSERT OR REPLACE INTO staff_delegation (id, state_json) VALUES (1, ?1)",
                params![old],
            )
            .unwrap();
        let loaded = load_delegation(db.conn()).unwrap();
        assert_eq!(
            loaded.negotiation,
            domain::negotiation_policy::NegotiationPolicy::default()
        );
        assert_eq!(loaded.recruitment.last_search, None);
        assert_eq!(
            loaded.recruitment.replacement, None,
            "a save from before the exchange has no plan"
        );
    }

    #[test]
    fn delegation_round_trips_and_a_missing_row_means_nothing_delegated() {
        let db = GameDatabase::open_in_memory().unwrap();
        assert_eq!(
            load_delegation(db.conn()).unwrap(),
            DelegationState::default()
        );

        let mut state = DelegationState::default();
        state.set(Duty::Scouting, true, false);
        state.mark_run(Duty::Scouting, "2026-08-01");
        state.propose(
            Duty::StaffRecruitment,
            "2026-08-02",
            ProposalAction::HireStaff {
                staff_id: "s1".into(),
                wage: 900,
                years: 2,
            },
            "t",
            vec![("name".into(), "X".into())],
            "r",
        );
        // The assistant coach's additions, at values that are not their defaults.
        state.apply_mode(domain::delegation::DelegationMode::Full);
        state.limits = domain::delegation::DelegationLimits {
            max_staff_wage: 1_111,
            max_player_wage: 2_222,
            max_commitment: 3_333_333,
            max_transfer_fee: 444_444,
            finance_bound: true,
        };
        // F5.4: the manager's protected players, and what the assistant has in hand on the selling
        // side, all at values that are not their defaults.
        state.set_protected("keeper-1", true);
        // PLAYTEST16: the manager's negotiation policy, and what the recruiter last found.
        state.negotiation = domain::negotiation_policy::NegotiationPolicy {
            selling: domain::negotiation_policy::SellingStance::VeryFirm,
            buying: domain::negotiation_policy::BuyingStance::Ambitious,
            preferred_squad_size: 28,
            secure_replacements: false,
        };
        state.recruitment.last_search = Some(domain::delegation::SearchSummary {
            date: "2026-08-07".into(),
            weighed: 12,
            overpriced: 5,
            unaffordable: 4,
            unwilling: 2,
            not_possible: 1,
            // PLAYTEST24: the causes and the upgrade search, non-default so the round trip proves them.
            not_worth_it: 3,
            no_better_player: 7,
            looked_for_upgrades: true,
            upgrade_waits_for_place: true,
            reported: Some("2026-08-07".into()),
            // GAMEPLAY28: the exchange, at values that are not their defaults.
            exchange_blocker: "waitingForBuyer".into(),
        });
        state.recruitment.replacement = Some(domain::delegation::ReplacementPlan {
            target_id: "star-9".into(),
            outgoing_id: "spare-2".into(),
            stage: domain::delegation::ReplacementStage::Buying,
            role: "Striker".into(),
            gain: 12,
            started: "2026-08-07".into(),
            expires: "2026-09-21".into(),
            listed_by_assistant: true,
            asked: true,
        });
        state.propose(
            Duty::PlayerRecruitment,
            "2026-08-08",
            ProposalAction::LoanPlayer {
                player_id: "p-loan".into(),
                wage_contribution_pct: 75,
                end_date: "2027-06-30".into(),
            },
            "delegation.proposal.loanPlayer",
            vec![],
            "delegation.reason.recruitDepth",
        );
        state.sales.record_mut("offer-7", "2026-08-05").counters = 2;
        state.sales.listed.push("surplus-3".into());
        state.sales.last_listing_review = Some("2026-08-05".into());
        state.sales.shelve(
            "star-2",
            "2026-11-01",
            domain::delegation::ShelveReason::ManagerDeclined,
        );
        state
            .recruitment
            .replace(domain::delegation::ActiveApproach {
                player_id: "target-4".into(),
                started: "2026-08-06".into(),
                need: "Forward".into(),
                max_fee: 9_000_000,
                next_fee: 8_100_000,
                wage: 20_000,
                years: 3,
                rounds: 2,
                role: "Striker".into(),
                gain: 14,
                reason: "starter".into(),
            });
        state.last_digest = Some("2026-08-14".into());
        state.last_proposal_notice = Some("2026-08-10".into());
        state.propose(
            Duty::PlayerRenewals,
            "2026-08-03",
            ProposalAction::RenewPlayer {
                player_id: "p9".into(),
                wage: 7_000,
                years: 3,
            },
            "delegation.proposal.renewPlayer",
            vec![],
            "delegation.reason.aboveLimit",
        );
        state.push_log(domain::delegation::DelegationLogEntry {
            date: "2026-08-04".into(),
            duty: Duty::Lineup,
            title_key: "delegation.log.lineupChosen".into(),
            params: vec![("changes".into(), "2".into())],
            outcome: domain::delegation::DecisionOutcome::Declined,
        });
        replace_delegation(db.conn(), &state).unwrap();
        replace_delegation(db.conn(), &state).unwrap();
        assert_eq!(load_delegation(db.conn()).unwrap(), state);
    }
}
