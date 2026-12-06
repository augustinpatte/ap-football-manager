//! End-to-end test on a **synthetic** world.db (no FM data): the schema subset the adapter reads,
//! filled with invented players at real club ids (the city table is keyed by them).
//!
//! It checks what the real run also relies on: ids, positions, goalkeepers, attribute hierarchy,
//! squads below 22 (generated players identified), finance restoration, managers, determinism,
//! and that the source file is never modified.

use fm24_adapter::{Config, checks, pipeline, report};
use rusqlite::{Connection, params};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE import_run (id INTEGER PRIMARY KEY, source_file TEXT, source_sha256 TEXT, game_version TEXT,
  game_date TEXT, start_season INTEGER, importer_version TEXT, imported_at TEXT);
CREATE TABLE nation (id INTEGER PRIMARY KEY, name TEXT);
CREATE TABLE competition (id INTEGER PRIMARY KEY, fm_uid INTEGER, name TEXT, nation_id INTEGER, kind TEXT, playable INTEGER, simulated INTEGER);
CREATE TABLE competition_target (competition_key TEXT PRIMARY KEY, level INTEGER, fm_uid TEXT);
CREATE TABLE competition_rule (competition_key TEXT, rule_key TEXT, value TEXT, status TEXT);
CREATE TABLE competition_season (id INTEGER PRIMARY KEY, competition_id INTEGER, season INTEGER);
CREATE TABLE competition_season_team (competition_season_id INTEGER, team_id INTEGER);
CREATE TABLE club (id INTEGER PRIMARY KEY, fm_uid INTEGER, name TEXT, short_name TEXT, nation_id INTEGER, reputation INTEGER,
  save_ref INTEGER);
CREATE TABLE club_colours (club_id INTEGER PRIMARY KEY, primary_rgb TEXT, secondary_rgb TEXT, source TEXT);
CREATE TABLE club_finance_start (club_id INTEGER PRIMARY KEY, tv_gbp INTEGER, other_revenue_gbp INTEGER, wage_bill_gbp_week INTEGER,
  other_costs_gbp INTEGER, wage_budget_gbp_week INTEGER, transfer_budget_gbp INTEGER, balance_gbp INTEGER, source TEXT);
CREATE TABLE team (id INTEGER PRIMARY KEY, club_id INTEGER, slot INTEGER, is_youth INTEGER);
CREATE TABLE person (id INTEGER PRIMARY KEY, fm_uid INTEGER, first_name TEXT, last_name TEXT, common_name TEXT,
  birth_date TEXT, nation_id INTEGER, height_cm INTEGER, fm_uid_status TEXT);
CREATE TABLE player (person_id INTEGER PRIMARY KEY, ca INTEGER, pa INTEGER, rep_current INTEGER, rep_home INTEGER, rep_world INTEGER,
  foot_left INTEGER, foot_right INTEGER, value_gbp INTEGER, value_source TEXT, registered_team_id INTEGER);
CREATE TABLE player_attributes (person_id INTEGER PRIMARY KEY, %ATTRS%);
CREATE TABLE player_position (person_id INTEGER, position TEXT, rating INTEGER);
CREATE TABLE staff (person_id INTEGER PRIMARY KEY, ca INTEGER, pa INTEGER, rep_current INTEGER);
CREATE TABLE staff_attribute (person_id INTEGER, attr_key TEXT, value_raw INTEGER);
CREATE TABLE contract (id INTEGER PRIMARY KEY, person_id INTEGER, club_id INTEGER, team_id INTEGER, is_current INTEGER,
  role_code TEXT, wage_gbp_week INTEGER, wage_original INTEGER, wage_source TEXT, start_date TEXT, end_date TEXT,
  squad_status_code INTEGER, contract_type_code INTEGER);
";

fn club_team_of(club: i64) -> i64 {
    club * 10
}

fn attribute_columns() -> String {
    fm24_adapter::source::ATTRIBUTE_COLUMNS
        .iter()
        .map(|c| format!("{c} INTEGER"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// One synthetic player: (person id, club, position code, level 0-100 applied to the relevant attributes).
struct Spec {
    id: i64,
    club: i64,
    position: &'static str,
    level: i64,
    ca: i64,
    pa: i64,
    nation: Option<i64>,
    /// Team the save registers him with (`player.registered_team_id`); `None` = no registration.
    registered: Option<i64>,
    born: &'static str,
}

fn build_db(path: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(&SCHEMA.replace("%ATTRS%", &attribute_columns()))
        .unwrap();
    conn.execute(
        "INSERT INTO import_run VALUES (1,'synthetic','0','24.3.0',NULL,2026,'test','2026-01-01')",
        [],
    )
    .unwrap();
    for (id, name) in [(1, "France"), (2, "England")] {
        conn.execute("INSERT INTO nation VALUES (?,?)", params![id, name])
            .unwrap();
    }
    conn.execute(
        "INSERT INTO competition VALUES (12,16,'Ligue 1',1,'league',1,0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO competition_target VALUES ('fr_ligue1',1,'16')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO competition_rule VALUES ('fr_ligue1','season_start','2026-08-21','confirmée')",
        [],
    )
    .unwrap();
    conn.execute("INSERT INTO competition_season VALUES (1,12,2026)", [])
        .unwrap();
    // 498 = a big club with a full squad, 464 = a small club with only 6 players, 466 = a club with none.
    for (club, name, short, rep) in [
        (498, "Paris Saint-Germain", "PSG", 9000),
        (464, "AJ Auxerre", "Auxerre", 3000),
        (466, "AS Monaco", "Monaco", 6000),
    ] {
        conn.execute(
            "INSERT INTO club VALUES (?1,?2,?3,?4,1,?5,?1 + 40)",
            params![club, club + 1000, name, short, rep],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO club_colours VALUES (?, '0000CD', 'FFFFFF', 'saisie')",
            params![club],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO club_finance_start VALUES (?,0,0,100000,0,?,?,?, 'générée')",
            params![club, 1_500_000, 2_000_000, 50_000_000],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO team VALUES (?,?,0,0)",
            params![club * 10, club],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO competition_season_team VALUES (1,?)",
            params![club * 10],
        )
        .unwrap();
    }

    // PSG's youth team, Auxerre's reserve team, and a club the world does not contain with its first team.
    for (team, club, slot, youth) in [(4981, 498, 1, 1), (4641, 464, 1, 1), (77770, 7777, 0, 0)] {
        conn.execute(
            "INSERT INTO team VALUES (?,?,?,?)",
            params![team, club, slot, youth],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO club VALUES (7777,8777,'Outside FC','Outside',1,2000,7817)",
        [],
    )
    .unwrap();

    let mut specs: Vec<Spec> = Vec::new();
    // PSG: 2 keepers, 5 defenders, 5 midfielders, 4 forwards, one with an unknown nationality; a star and a prospect.
    let layout = [("GK", 2), ("DC", 5), ("MC", 5), ("STC", 4)];
    let mut id = 1000;
    for (position, count) in layout {
        for n in 0..count {
            specs.push(Spec {
                id,
                club: 498,
                position,
                level: if n == 0 { 88 } else { 70 },
                ca: if n == 0 { 185 } else { 140 },
                pa: if n == 0 { 190 } else { 150 },
                nation: Some(1),
                registered: Some(club_team_of(498)),
                born: "1998-05-04",
            });
            id += 1;
        }
    }
    specs.push(Spec {
        id: 2000,
        club: 498,
        position: "STC",
        level: 45,
        ca: 70,
        pa: 160,
        nation: None,
        registered: Some(498 * 10),
        born: "1998-05-04",
    });
    // PSG: an under-18 side player (registered with the youth team 4981), a player on loan at Auxerre (a club of the
    // world) and one on loan at a club the world does not contain (7777).
    specs.push(Spec {
        id: 2100,
        club: 498,
        position: "MC",
        level: 50,
        ca: 80,
        pa: 150,
        nation: Some(1),
        registered: Some(4981),
        born: "2008-06-24",
    });
    specs.push(Spec {
        id: 2101,
        club: 498,
        position: "DC",
        level: 60,
        ca: 100,
        pa: 120,
        nation: Some(1),
        registered: Some(464 * 10),
        born: "2003-01-01",
    });
    specs.push(Spec {
        id: 2102,
        club: 498,
        position: "GK",
        level: 60,
        ca: 100,
        pa: 120,
        nation: Some(1),
        registered: Some(77770),
        born: "2005-01-01",
    });
    // Auxerre: 6 players only, lower division level.
    for (n, position) in ["GK", "DC", "DC", "MC", "MC", "STC"]
        .into_iter()
        .enumerate()
    {
        specs.push(Spec {
            id: 3000 + n as i64,
            club: 464,
            position,
            level: 52,
            ca: 80,
            pa: 85,
            nation: Some(2),
            registered: Some(464 * 10),
            born: "1998-05-04",
        });
    }
    // Auxerre's reserve side: two 18-year-olds, one defender and one midfielder.
    for (id, position) in [(3100, "DC"), (3101, "MC")] {
        specs.push(Spec {
            id,
            club: 464,
            position,
            level: 40,
            ca: 60,
            pa: 100,
            nation: Some(2),
            registered: Some(4641),
            born: "2008-03-03",
        });
    }
    for spec in &specs {
        conn.execute(
            "INSERT INTO person VALUES (?,?,?,?,?,?,?,?,'unique')",
            params![
                spec.id,
                spec.id + 500_000,
                format!("First{}", spec.id),
                format!("Last{}", spec.id),
                Option::<String>::None,
                spec.born,
                spec.nation,
                180
            ],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO player VALUES (?,?,?,?,?,?,?,?,?,'save',?)",
            params![
                spec.id,
                spec.ca,
                spec.pa,
                5000,
                5000,
                5000,
                60,
                100,
                10_000_000,
                spec.registered
            ],
        )
        .unwrap();
        let values = vec![spec.level.to_string(); 52].join(",");
        conn.execute_batch(&format!(
            "INSERT INTO player_attributes VALUES ({},{values})",
            spec.id
        ))
        .unwrap();
        for code in [
            "GK", "DC", "DL", "DR", "WBL", "WBR", "DM", "MC", "ML", "MR", "AMC", "AML", "AMR",
            "STC", "SW",
        ] {
            conn.execute(
                "INSERT INTO player_position VALUES (?,?,?)",
                params![spec.id, code, if code == spec.position { 20 } else { 1 }],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO contract VALUES (?,?,?,?,1,NULL,?,?,'save',?,?,?,1)",
            params![
                spec.id,
                spec.id,
                spec.club,
                spec.club * 10,
                50_000,
                50_000,
                "2025-07-01",
                if spec.id % 7 == 0 {
                    None
                } else {
                    Some("2029-06-30")
                },
                13
            ],
        )
        .unwrap();
    }
    // A head coach for PSG, and a scout.
    for (id, role) in [
        (9000_i64, "entraineur_principal"),
        (9001, "recruteur"),
        (9002, "president"),
    ] {
        conn.execute(
            "INSERT INTO person VALUES (?,?,?,?,NULL,'1975-02-02',1,180,'unique')",
            params![id, id + 500_000, format!("S{id}"), "Staff"],
        )
        .unwrap();
        conn.execute("INSERT INTO staff VALUES (?,100,100,6000)", params![id])
            .unwrap();
        for key in [
            "attacking",
            "defending",
            "fitness",
            "mental",
            "tactical",
            "technical",
            "judging_player_ability",
            "judging_player_potential",
            "physiotherapy",
            "sports_science",
        ] {
            conn.execute(
                "INSERT INTO staff_attribute VALUES (?,?,60)",
                params![id, key],
            )
            .unwrap();
        }
        conn.execute("INSERT INTO contract VALUES (?,?,498,4980,1,?,9000,9000,'save','2025-07-01','2028-06-30',NULL,1)", params![9000 + id, id, role]).unwrap();
    }
}

/// The default configuration without the European competitions: their mapping names real clubs of
/// the real source by id, which a synthetic source does not have.
fn synthetic_config() -> Config {
    let mut cfg = Config::default_config();
    cfg.competitions.european = false;
    cfg
}

fn run_once(dir: &Path) -> pipeline::Run {
    let db = dir.join("world.db");
    if !db.exists() {
        build_db(&db);
    }
    pipeline::run(&db, &dir.join("package"), &synthetic_config())
        .expect("the synthetic world imports")
}

#[test]
fn the_synthetic_world_builds_with_real_ids_and_the_source_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    assert_eq!(
        run.source_sha256_before, run.source_sha256_after,
        "world.db is never modified"
    );
    assert_eq!(run.clubs.len(), 3);
    assert!(run.world.players.iter().any(|p| p.id == "fm-p-1000"));
    assert!(run.world.teams.iter().all(|t| t.id.starts_with("fm-c-")));
    assert_eq!(run.world.managers.len(), 1, "only PSG has a head coach");
    assert_eq!(run.manager_clubs_missing.len(), 2);
}

#[test]
fn a_goalkeeper_stays_a_goalkeeper_and_carries_no_weak_foot() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    let keeper = run.plans.iter().find(|p| p.def.id == "fm-p-1000").unwrap();
    assert_eq!(keeper.def.position, domain::player::Position::Goalkeeper);
    assert!(keeper.def.weak_foot.is_none() && keeper.def.alternate_positions.is_empty());
}

#[test]
fn the_hierarchy_of_levels_survives_the_conversion() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    let ovr = |id: &str| run.world.players.iter().find(|p| p.id == id).unwrap().ovr;
    // PSG's level-88 keeper/defender/midfielder/forward all rate above the level-70 team-mates, which
    // rate above Auxerre's level-52 players, in every role.
    for (star, regular, lower) in [
        ("fm-p-1000", "fm-p-1001", "fm-p-3000"),
        ("fm-p-1002", "fm-p-1003", "fm-p-3001"),
        ("fm-p-1007", "fm-p-1008", "fm-p-3003"),
        ("fm-p-1012", "fm-p-1013", "fm-p-3005"),
    ] {
        assert!(
            ovr(star) > ovr(regular) + 5,
            "{star} {} vs {regular} {}",
            ovr(star),
            ovr(regular)
        );
        assert!(
            ovr(regular) > ovr(lower) + 5,
            "{regular} {} vs {lower} {}",
            ovr(regular),
            ovr(lower)
        );
    }
}

#[test]
fn clubs_below_the_floor_get_identified_generated_players_and_an_empty_club_is_not_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    for club in ["fm-c-464", "fm-c-466"] {
        let seniors = run
            .world
            .players
            .iter()
            .filter(|p| {
                p.team_id.as_deref() == Some(club)
                    && p.squad_role == domain::player::SquadRole::Senior
            })
            .count();
        assert!(
            seniors >= ofm_core::squad_floor::MIN_SENIOR_PLAYERS,
            "{club} has {seniors} seniors"
        );
    }
    let generated: Vec<_> = run
        .world
        .players
        .iter()
        .filter(|p| !p.id.starts_with("fm-p-"))
        .collect();
    assert_eq!(
        generated.len(),
        run.generated_players.len(),
        "every generated player is listed"
    );
    // PSG has 17 real players: no more than the floor needs.
    assert!(
        run.generated_players
            .iter()
            .filter(|g| g.club_id == 498)
            .count()
            <= 2
    );
    // Auxerre keeps its 6 real players, plus its 2 reserve players and PSG's loanee.
    assert_eq!(
        run.world
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some("fm-c-464") && p.id.starts_with("fm-p-"))
            .count(),
        9
    );
}

#[test]
fn a_missing_nationality_and_contract_end_are_filled_visibly() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    assert_eq!(
        run.journal.count("player.nation_fallback"),
        1,
        "the player with no nation is journaled"
    );
    let plan = run.plans.iter().find(|p| p.def.id == "fm-p-2000").unwrap();
    assert_eq!(plan.nationality_source, "club (repli)");
    let no_end = run.plans.iter().find(|p| p.def.id == "fm-p-1001").unwrap(); // 1001 % 7 == 0
    assert_eq!(no_end.contract_end_source, "générée");
    assert_eq!(no_end.def.contract_end.as_deref(), Some("2027-06-30"));
}

#[test]
fn finance_is_restored_in_euros_with_provenance() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    let team = run.world.teams.iter().find(|t| t.id == "fm-c-498").unwrap();
    assert_eq!(team.finance, 58_500_000);
    assert_eq!(team.transfer_budget, 2_340_000);
    assert_eq!(team.wage_budget, 1_755_000);
    assert!(run.finance.iter().any(|r| r.club_id == 498
        && r.field == "stadium_capacity"
        && r.provenance == fm24_adapter::finance::Provenance::OfmGenerated));
}

#[test]
fn the_world_file_is_byte_identical_across_independent_runs() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let first = report::canonical_world_json(&run_once(a.path()).world).unwrap();
    let second = report::canonical_world_json(&run_once(b.path()).world).unwrap();
    assert_eq!(
        report::sha256_hex(first.as_bytes()),
        report::sha256_hex(second.as_bytes())
    );
}

#[test]
fn the_integrity_checks_pass_except_the_240_club_perimeter_of_the_real_world() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    let results = checks::run_checks(&run);
    let failed: Vec<_> = results.iter().filter(|c| !c.ok).map(|c| c.name).collect();
    assert_eq!(
        failed,
        vec!["perimeter.clubs", "perimeter.competitions"],
        "{results:?}"
    );
}

/// Given a finished run in which one player appears twice under different ids, when the checks
/// run, then the roster audit names the duplicate identity and, being advisory, does not block.
#[test]
fn the_roster_audit_reports_a_duplicate_identity_without_blocking_the_world() {
    let dir = tempfile::tempdir().unwrap();
    let mut run = run_once(dir.path());
    let mut twin = run.world.players[0].clone();
    twin.id = "fm-p-twin".into();
    run.world.players.push(twin);

    let audit = checks::run_checks(&run)
        .into_iter()
        .find(|check| check.name == "integrity.world_audit")
        .expect("the roster audit is part of the checks");

    assert!(!audit.ok);
    assert!(!audit.blocking);
    assert!(
        audit.detail.contains("duplicate_identity"),
        "{}",
        audit.detail
    );
}

#[test]
fn registered_teams_decide_senior_academy_and_loans() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    let player = |id: &str| run.world.players.iter().find(|p| p.id == id).unwrap();
    // Under-18 side player: academy of his own club.
    let youth = player("fm-p-2100");
    assert_eq!(youth.team_id.as_deref(), Some("fm-c-498"));
    assert_eq!(youth.squad_role, domain::player::SquadRole::Youth);
    // Loan inside the world: plays for Auxerre, owned by PSG, wage and contract stay the owner's.
    let inside = player("fm-p-2101");
    assert_eq!(inside.team_id.as_deref(), Some("fm-c-464"));
    let loan = inside.active_loan.as_ref().expect("on loan");
    assert_eq!(loan.parent_team_id, "fm-c-498");
    assert_eq!(loan.loan_team_id, "fm-c-464");
    assert!(loan.loan_team_name.is_none());
    assert_eq!(inside.contract_club_id(), Some("fm-c-498"));
    // Loan to a club the world does not contain: the borrower keeps its name.
    let outside = player("fm-p-2102");
    assert_eq!(outside.team_id.as_deref(), Some("fm-c-7777"));
    let loan = outside.active_loan.as_ref().expect("on loan");
    assert_eq!(loan.parent_team_id, "fm-c-498");
    assert_eq!(loan.loan_team_name.as_deref(), Some("Outside FC"));
    assert_eq!(outside.contract_club_id(), Some("fm-c-498"));
    assert_eq!(run.loans_applied.len(), 2);
    // The save records where he plays, not the terms: every one is marked as estimated.
    assert!(
        run.world
            .players
            .iter()
            .filter_map(|p| p.active_loan.as_ref())
            .all(|l| l.terms_source == domain::player::LoanTermsSource::Estimated)
    );
    // Nobody else is on loan.
    assert_eq!(
        run.world
            .players
            .iter()
            .filter(|p| p.active_loan.is_some())
            .count(),
        2
    );
}

#[test]
fn a_short_club_promotes_its_own_reserve_before_a_filler_is_generated() {
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());
    // Auxerre: 6 real seniors + 1 loaned in = 7; its two 18-year-old reserve players are promoted first.
    for id in ["fm-p-3100", "fm-p-3101"] {
        assert!(
            run.promoted_academy_players.contains(&id.to_string()),
            "{id}"
        );
        let p = run.world.players.iter().find(|p| p.id == id).unwrap();
        assert_eq!(p.squad_role, domain::player::SquadRole::Senior);
        assert_eq!(p.team_id.as_deref(), Some("fm-c-464"));
    }
    // PSG meets the floor without touching its academy.
    assert!(
        !run.promoted_academy_players
            .contains(&"fm-p-2100".to_string())
    );
}

/// Given the synthetic world, which carries no career records,
/// When it is built,
/// Then every imported player and pool free agent has an unavailable earlier career, and nothing
/// else does (a generated filler keeps the default).
#[test]
fn every_imported_player_has_an_unavailable_earlier_career() {
    use domain::player::EarlierCareer;
    let dir = tempfile::tempdir().unwrap();
    let run = run_once(dir.path());

    let imported: Vec<_> = run
        .world
        .players
        .iter()
        .filter(|p| p.id.starts_with("fm-p-"))
        .collect();

    assert!(!imported.is_empty());
    assert!(
        imported
            .iter()
            .all(|p| p.provenance.earlier_career == EarlierCareer::Unavailable)
    );
    assert!(
        run.world
            .players
            .iter()
            .filter(|p| !p.id.starts_with("fm-p-"))
            .all(|p| p.provenance.earlier_career == EarlierCareer::Generated)
    );
}

/// Given the synthetic world and a configuration that lets a small world be calibrated on,
/// When it is built,
/// Then the valuation model is fitted, every imported player carries the estimate and a provenance
/// label, and the integrity checks agree with the values written.
#[test]
fn the_valuation_pass_is_wired_into_the_pipeline() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("world.db");
    build_db(&db);
    let mut cfg = synthetic_config();
    cfg.valuation.min_samples = 3;

    let run = pipeline::run(&db, &dir.path().join("package"), &cfg).expect("imports");

    assert!(run.valuation.fitted);
    assert!(run.valuation.fitted_on >= 3);
    assert!(
        run.plans
            .iter()
            .all(|p| p.value_estimate_eur.is_some() && p.def.value.is_some())
    );
    // The label and the value agree: a value labelled as the save's is the save's, and one labelled
    // as moved by the model is not (the pass writes the value, not only the label).
    let moved: Vec<_> = run
        .plans
        .iter()
        .filter(|p| p.value_source != "save")
        .collect();
    assert!(
        !moved.is_empty(),
        "the model must move at least one value of a noisy world"
    );
    // At least one moved value really differs from the save's: the pass writes the value, not only
    // the label (a world whose stored values are all alike may leave others within rounding).
    assert!(
        moved.iter().any(|p| p.def.value != p.value_in_source_eur),
        "no moved value differs from the save's"
    );
    assert!(
        run.plans
            .iter()
            .filter(|p| p.value_source == "save")
            .all(|p| p.def.value == p.value_in_source_eur)
    );
    let labels: std::collections::BTreeSet<&str> =
        run.valuation.by_provenance.keys().copied().collect();
    assert!(
        labels
            .iter()
            .all(|l| ["save", "save (ramenée à l'estimation)", "estimée (modèle)"].contains(l)),
        "{labels:?}"
    );
    let failed: Vec<_> = checks::run_checks(&run)
        .into_iter()
        .filter(|c| c.blocking && !c.ok)
        .map(|c| c.name)
        .collect();
    assert_eq!(failed, vec!["perimeter.clubs", "perimeter.competitions"]);
}

/// Given a finished run corrupted in each way the coherence check guards against,
/// When the checks run,
/// Then `squads.academy_and_loans_coherent` fails, blocking, and names the problem: an over-age
/// academy player, a loan whose borrower is not where he plays, a loan to his own club, a borrower
/// that is neither a team nor named, and a loanee still in his owner's lineup.
#[test]
fn the_academy_and_loan_check_fails_for_each_incoherence_it_guards() {
    let dir = tempfile::tempdir().unwrap();
    let mut run = run_once(dir.path());
    let loanee = run
        .world
        .players
        .iter()
        .position(|p| p.id == "fm-p-2101")
        .expect("the loanee");
    let youth = run
        .world
        .players
        .iter()
        .position(|p| p.id == "fm-p-2100")
        .expect("an academy player");
    let detail = |run: &pipeline::Run| {
        let check = checks::run_checks(run)
            .into_iter()
            .find(|c| c.name == "squads.academy_and_loans_coherent")
            .expect("the check exists");
        (check.blocking, check.ok, check.detail)
    };
    assert!(
        detail(&run).1,
        "the premise: the untouched world is coherent"
    );

    let original = run.world.players[loanee].clone();
    let original_youth = run.world.players[youth].clone();

    run.world.players[youth].date_of_birth = "1990-01-01".into();
    let (blocking, ok, text) = detail(&run);
    assert!(
        blocking && !ok && text.contains("past the academy age"),
        "{text}"
    );
    run.world.players[youth] = original_youth;

    run.world.players[loanee].team_id = Some("fm-c-498".into());
    let (blocking, ok, text) = detail(&run);
    assert!(blocking && !ok && text.contains("but plays for"), "{text}");
    run.world.players[loanee] = original.clone();

    if let Some(loan) = run.world.players[loanee].active_loan.as_mut() {
        loan.loan_team_id = "fm-c-9999".into();
    }
    run.world.players[loanee].team_id = Some("fm-c-9999".into());
    let (blocking, ok, text) = detail(&run);
    assert!(
        blocking && !ok && text.contains("neither a team of the world nor named"),
        "{text}"
    );
    run.world.players[loanee] = original.clone();

    if let Some(loan) = run.world.players[loanee].active_loan.as_mut() {
        loan.loan_team_id = loan.parent_team_id.clone();
    }
    run.world.players[loanee].team_id = Some("fm-c-498".into());
    let (blocking, ok, text) = detail(&run);
    assert!(
        blocking && !ok && text.contains("on loan to his own club"),
        "{text}"
    );
    run.world.players[loanee] = original;

    let owner = run
        .world
        .teams
        .iter_mut()
        .find(|t| t.id == "fm-c-498")
        .expect("the owner");
    owner.starting_xi_ids.push("fm-p-2101".into());
    let (blocking, ok, text) = detail(&run);
    assert!(
        blocking && !ok && text.contains("still in his owner's lineup"),
        "{text}"
    );
}

/// A history file for the synthetic world: player 1000 played for Monaco (save reference 506) on
/// loan in 2024/25, and at an outside club before that.
fn write_history(dir: &Path, world_db_sha256: &str) {
    let db = Connection::open(dir.join(fm24_adapter::history::HISTORY_FILE_NAME)).unwrap();
    db.execute_batch(&format!(
        "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE player (person_id INTEGER PRIMARY KEY, birth_date TEXT NOT NULL);
         CREATE TABLE spell (person_id INTEGER, ordinal INTEGER, season INTEGER,
           club_save_ref INTEGER, club_name TEXT NOT NULL, loan INTEGER, youth INTEGER,
           appearances INTEGER, goals INTEGER, assists INTEGER);
         INSERT INTO meta VALUES ('format_version','1'), ('producer','test'), ('scope','league'),
           ('world_db_sha256','{world_db_sha256}');
         INSERT INTO player VALUES (1000,'1998-05-04');
         INSERT INTO spell VALUES (1000,0,2023,9999,'Far Away FC',0,0,30,NULL,NULL),
           (1000,1,2024,506,'Monaco',1,0,12,3,NULL),
           (1000,2,2026,506,'Monaco',0,0,2,0,NULL);"
    ))
    .unwrap();
}

/// Given a history file beside world.db,
/// When the world is built,
/// Then the player it names has his recorded career, mapped to the world's clubs, with no season
/// invented or counted, and the world says what it was built from.
#[test]
fn a_history_file_beside_world_db_gives_a_real_player_his_recorded_career() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("world.db");
    build_db(&db);
    let sha = fm24_adapter::source::Source::sha256(&db).unwrap();
    write_history(dir.path(), &sha);

    let run = run_once(dir.path());

    let player = run
        .world
        .players
        .iter()
        .find(|p| p.id == "fm-p-1000")
        .unwrap();
    assert!(
        player.career.is_empty(),
        "nothing is added to the simulated career"
    );
    let spells = &player
        .background
        .as_ref()
        .expect("a recorded career")
        .spells;
    let read: Vec<_> = spells
        .iter()
        .map(|s| {
            (
                s.season,
                s.club_name.as_str(),
                s.team_id.as_deref(),
                s.loan,
                s.appearances,
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            (2023, "Far Away FC", None, false, Some(30)),
            (2024, "AS Monaco", Some("fm-c-466"), true, Some(12)),
        ]
    );
    let build = run.world.metadata.build.as_ref().expect("build facts");
    assert_eq!(
        build.importer_revision,
        fm24_adapter::install::WORLD_REVISION
    );
    assert_eq!(build.source_sha256, sha);
    assert_eq!(build.source_save_sha256.as_deref(), Some("0"));
    assert_eq!(build.history.as_ref().map(|h| h.players), Some(1));
}

/// Given no history file,
/// When the world is built,
/// Then no player has a recorded career and the world says it carries none.
#[test]
fn without_a_history_file_the_world_records_that_it_has_none() {
    let dir = tempfile::tempdir().unwrap();

    let run = run_once(dir.path());

    assert!(run.world.players.iter().all(|p| p.background.is_none()));
    let build = run.world.metadata.build.as_ref().expect("build facts");
    assert_eq!(build.history, None);
}

/// Given a history file built for another world.db,
/// When the world is built,
/// Then the import stops with a history error rather than silently dropping the careers.
#[test]
fn a_history_file_for_another_source_stops_the_import() {
    let dir = tempfile::tempdir().unwrap();
    build_db(&dir.path().join("world.db"));
    write_history(dir.path(), "another");

    let result = pipeline::run(
        &dir.path().join("world.db"),
        &dir.path().join("package"),
        &synthetic_config(),
    );

    let error = result.err().expect("refused");
    assert!(
        error.starts_with(fm24_adapter::history::HISTORY_ERROR_PREFIX),
        "{error}"
    );
}

/// Given the synthetic world with a history file, installed as the game's button installs it,
/// When the install status and the installed careers are read,
/// Then the marker records how many players have a career and those careers are read back; and a
///      history file for another source is refused by name, keeping the installed world.
#[test]
fn installing_records_the_careers_in_the_marker_and_names_a_bad_history_file() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("world.db");
    build_db(&db);
    write_history(
        dir.path(),
        &fm24_adapter::source::Source::sha256(&db).unwrap(),
    );
    let databases = dir.path().join("databases");

    let run = run_once(dir.path());

    // A synthetic source cannot meet the real perimeter's checks: they are not what is tested.
    let installed = fm24_adapter::install::publish(&run, &[], &dir.path().join("work"), &databases)
        .expect("publishes");

    let status = fm24_adapter::install::install_status(&databases);
    assert_eq!(status.history_players, Some(1));
    let careers = fm24_adapter::install::recorded_careers(&databases).expect("read");
    assert_eq!(
        careers.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        vec!["fm-p-1000"]
    );

    std::fs::remove_file(dir.path().join(fm24_adapter::history::HISTORY_FILE_NAME)).unwrap();
    write_history(dir.path(), "another");
    let before = std::fs::read(&installed.world_path).unwrap();
    let refused = fm24_adapter::install::install_world_with(
        &synthetic_config(),
        &db,
        &dir.path().join("work"),
        &databases,
    );
    assert_eq!(
        refused.err().as_deref(),
        Some("be.error.fm24.historyInvalid")
    );
    assert_eq!(std::fs::read(&installed.world_path).unwrap(), before);
}

/// Given a history file written by the extractor itself (`scripts/fm-history`, run with the
/// system's Python), from lists it would decode out of a save,
/// When the world is built beside it,
/// Then the importer reads it: the two sides agree on the format.
#[test]
fn the_extractors_own_file_is_read_by_the_importer() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("world.db");
    build_db(&db);
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../scripts/fm-history");
    let program = "import sys; sys.path.insert(0, sys.argv[1]); import extract_career_history as x
from pathlib import Path
spells = [x.Spell(2023, False, False, 30, None, 1), x.Spell(2024, True, False, 12, 3, 2),
          x.Spell(2024, False, False, None, 0, 7)]
x.write_sidecar(Path(sys.argv[3]), Path(sys.argv[2]), lists=[spells], owners={501000: 0},
    clubs={1: x.Club(save_ref=None, name='Far Away FC'), 2: x.Club(save_ref=506, name='Monaco')},
    source_sha256='0')";
    let python = std::process::Command::new("python3")
        .args(["-I", "-B", "-c", program])
        .arg(&scripts)
        .arg(&db)
        .arg(dir.path().join(fm24_adapter::history::HISTORY_FILE_NAME))
        .output();
    let output = match python {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("SKIPPED: no python3, so the extractor's format was not checked");
            return;
        }
        other => other.expect("python3 runs"),
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // world.db's import_run names the save it came from; the extractor checks it.
    let run = run_once(dir.path());

    let spells = &run
        .world
        .players
        .iter()
        .find(|p| p.id == "fm-p-1000")
        .unwrap()
        .background
        .as_ref()
        .expect("read")
        .spells;
    let read: Vec<_> = spells
        .iter()
        .map(|s| {
            (
                s.season,
                s.club_name.as_str(),
                s.team_id.as_deref(),
                s.appearances,
                s.goals,
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            (2023, "Far Away FC", None, Some(30), None),
            (2024, "AS Monaco", Some("fm-c-466"), Some(12), Some(3)),
            (2024, "", None, None, Some(0)),
        ]
    );
}
