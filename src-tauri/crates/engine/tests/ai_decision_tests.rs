//! What the AI manager decides, and when.
//!
//! `live_match_tests.rs` covers the match machinery; this binary is about the
//! manager standing on the touchline. Every test here builds a situation a
//! supporter would recognise — "two down with twenty minutes left and five subs
//! unused" — and asserts the bench gets used.

use ::engine::ai::{
    AiPersonality, AiProfile, MAX_UNDER_PRICED_DIALS, ai_decide, under_priced_dials,
};
use ::engine::*;
use rand::SeedableRng;
use rand::rngs::StdRng;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn player(id: &str, position: Position, skill: u8, condition: u8) -> PlayerData {
    PlayerData {
        id: id.to_string(),
        name: id.to_string(),
        position,
        ovr: skill,
        condition,
        fitness: 80,
        pace: skill,
        stamina: skill,
        strength: skill,
        agility: skill,
        passing: skill,
        shooting: skill,
        tackling: skill,
        dribbling: skill,
        defending: skill,
        positioning: skill,
        vision: skill,
        decisions: skill,
        composure: skill,
        aggression: skill,
        teamwork: skill,
        leadership: skill,
        handling: skill,
        reflexes: skill,
        aerial: skill,
        traits: vec![],
        role: PlayerRole::Standard,
        mindset: 0,
    }
}

/// A conventional 4-4-2, every player at `skill` and `condition`.
fn eleven(prefix: &str, skill: u8, condition: u8) -> Vec<PlayerData> {
    let mut players = vec![player(
        &format!("{prefix}_gk"),
        Position::Goalkeeper,
        skill,
        condition,
    )];
    for i in 0..4 {
        players.push(player(
            &format!("{prefix}_def{i}"),
            Position::Defender,
            skill,
            condition,
        ));
    }
    for i in 0..4 {
        players.push(player(
            &format!("{prefix}_mid{i}"),
            Position::Midfielder,
            skill,
            condition,
        ));
    }
    for i in 0..2 {
        players.push(player(
            &format!("{prefix}_fwd{i}"),
            Position::Forward,
            skill,
            condition,
        ));
    }
    players
}

fn team(id: &str, players: Vec<PlayerData>) -> TeamData {
    TeamData {
        id: id.to_string(),
        name: id.to_string(),
        formation: "4-4-2".to_string(),
        play_style: PlayStyle::Balanced,
        tactics: TacticsConfig::default(),
        players,
    }
}

/// One of each position, so every replacement search finds cover.
fn bench(prefix: &str, skill: u8) -> Vec<PlayerData> {
    vec![
        player(
            &format!("{prefix}_sub_gk"),
            Position::Goalkeeper,
            skill,
            100,
        ),
        player(&format!("{prefix}_sub_def"), Position::Defender, skill, 100),
        player(
            &format!("{prefix}_sub_mid"),
            Position::Midfielder,
            skill,
            100,
        ),
        player(&format!("{prefix}_sub_fwd"), Position::Forward, skill, 100),
    ]
}

fn profile(experience: u8, personality: AiPersonality) -> AiProfile {
    AiProfile {
        reputation: 500,
        experience,
        personality,
        ..AiProfile::default()
    }
}

/// The same manager with a different appetite for risk (0 cautious, 1 bold).
fn with_risk(profile: AiProfile, risk: f64) -> AiProfile {
    AiProfile { risk, ..profile }
}

/// Every manager the game can produce: the three archetypes at the bottom, the
/// middle and the top of the experience range.
fn every_manager() -> Vec<(String, AiProfile)> {
    let mut all = Vec::new();
    for experience in [20u8, 50, 90] {
        for personality in [
            AiPersonality::Pragmatist,
            AiPersonality::Visionary,
            AiPersonality::Reactive,
        ] {
            all.push((
                format!("{personality:?} on {experience} experience"),
                profile(experience, personality),
            ));
        }
    }
    all
}

/// What the manager did, counted by kind.
#[derive(Default)]
struct Interventions {
    substitutions: usize,
    style_changes: usize,
    formation_changes: usize,
}

impl Interventions {
    fn any(&self) -> bool {
        self.substitutions + self.style_changes + self.formation_changes > 0
    }
}

/// Play out a match in which the home side is `home_goals`–`away_goals` down for
/// as long as it lasts, and report what the home manager did about it.
///
/// The scoreline is re-pinned every minute rather than reached by simulation:
/// the point of these tests is what a manager does in a given position, and a
/// position arrived at by rolling dice makes the test about the seed.
fn a_match_stuck_at(
    home_goals: u8,
    away_goals: u8,
    from_minute: u8,
    profile: &AiProfile,
) -> Interventions {
    let mut state = LiveMatchState::new(
        team("home", eleven("home", 60, 100)),
        team("away", eleven("away", 60, 100)),
        MatchConfig::default(),
        bench("home", 55),
        bench("away", 55),
        false,
    );

    let mut rng = StdRng::seed_from_u64(11);
    let mut did = Interventions::default();

    loop {
        if state.step_minute(&mut rng).is_finished {
            break;
        }
        if state.minute() < from_minute {
            continue;
        }
        state.test_set_score(home_goals, away_goals);
        for cmd in ai_decide(&state, Side::Home, profile, &mut rng) {
            match cmd {
                MatchCommand::Substitute { .. } => did.substitutions += 1,
                MatchCommand::ChangePlayStyle { .. } => did.style_changes += 1,
                MatchCommand::ChangeFormation { .. } => did.formation_changes += 1,
                _ => {}
            }
            let _ = state.apply_command(cmd);
        }
    }

    did
}

// ---------------------------------------------------------------------------
// A manager who is losing does something about it
// ---------------------------------------------------------------------------

/// The report that started this work: *"AI managers seem to be too dumb. They
/// don't change playstyles that much."*
///
/// Two goals down with twenty minutes left and a full bench is the least
/// ambiguous position in football. Every manager in the game reacts to it —
/// there is nothing here for a personality or a thin CV to disagree about, so
/// the sweep is over every profile the game can build.
#[test]
fn two_goals_down_at_seventy_every_manager_uses_the_bench() {
    for (who, profile) in every_manager() {
        let did = a_match_stuck_at(0, 2, 70, &profile);
        assert!(
            did.any(),
            "{who} watched his side lose 0-2 from the seventieth minute with five \
             substitutions and a full bench available, and did not make one \
             substitution, change of style or change of shape."
        );
    }
}

/// The same position, but stop the clock the moment the second half kicks off.
///
/// Half-time is when managers change matches, and the AI used to sit it out
/// entirely: `ai_decide` returned early on any phase that was not being played,
/// and `HalfTime` is a phase of its own.
fn a_first_half_stuck_at(home_goals: u8, away_goals: u8, profile: &AiProfile) -> Interventions {
    let mut state = LiveMatchState::new(
        team("home", eleven("home", 60, 100)),
        team("away", eleven("away", 60, 100)),
        MatchConfig::default(),
        bench("home", 55),
        bench("away", 55),
        false,
    );

    let mut rng = StdRng::seed_from_u64(11);
    let mut did = Interventions::default();

    loop {
        let result = state.step_minute(&mut rng);
        if result.is_finished || state.phase() == MatchPhase::SecondHalf {
            break;
        }
        state.test_set_score(home_goals, away_goals);
        for cmd in ai_decide(&state, Side::Home, profile, &mut rng) {
            match cmd {
                MatchCommand::Substitute { .. } => did.substitutions += 1,
                MatchCommand::ChangePlayStyle { .. } => did.style_changes += 1,
                MatchCommand::ChangeFormation { .. } => did.formation_changes += 1,
                _ => {}
            }
            let _ = state.apply_command(cmd);
        }
    }

    did
}

#[test]
fn two_goals_down_at_half_time_every_manager_uses_the_interval() {
    for (who, profile) in every_manager() {
        let did = a_first_half_stuck_at(0, 2, &profile);
        assert!(
            did.any(),
            "{who} went in two goals down at half time and came back out with the \
             same eleven, the same shape and the same instructions."
        );
    }
}

// ---------------------------------------------------------------------------
// The bench is not a place players come back from
// ---------------------------------------------------------------------------

/// A substituted player is pushed back onto the bench Vec — he has to go
/// somewhere, and the UI lists him — but he cannot come back on, and
/// `do_substitution` rejects it.
///
/// That rejection used to be the only thing standing between the AI and an
/// infinite loop, and it worked by accident: the old per-minute lottery would
/// propose the dead swap, get an `Err` back, and roll again next minute. A
/// manager who decides the same thing every time he looks does not get that
/// second chance — he proposes the same impossible substitution at every
/// checkpoint for the rest of the match, and makes none of the ones he could.
///
/// The trap is worst for exactly the player most likely to be taken off: a tired
/// star outranks every fresh reserve on the bench, so he is the first name the
/// replacement search returns.
#[test]
fn a_player_already_taken_off_is_never_asked_to_come_back_on() {
    let mut starters = eleven("home", 60, 100);
    // Two exhausted midfielders. The first is far the best player in the squad,
    // so once he is on the bench he outranks every reserve there.
    for p in starters.iter_mut() {
        if p.id == "home_mid0" {
            p.condition = 20;
            for attr in [
                &mut p.pace,
                &mut p.stamina,
                &mut p.strength,
                &mut p.passing,
                &mut p.shooting,
                &mut p.tackling,
                &mut p.dribbling,
                &mut p.defending,
                &mut p.positioning,
                &mut p.vision,
                &mut p.decisions,
            ] {
                *attr = 95;
            }
        }
        if p.id == "home_mid1" {
            p.condition = 21;
        }
    }

    let mut state = LiveMatchState::new(
        team("home", starters),
        team("away", eleven("away", 60, 100)),
        MatchConfig::default(),
        bench("home", 40),
        bench("away", 40),
        false,
    );

    let mut rng = StdRng::seed_from_u64(9);
    let profile = profile(90, AiPersonality::Pragmatist);
    let mut taken_off: Vec<String> = Vec::new();

    loop {
        if state.step_minute(&mut rng).is_finished {
            break;
        }
        for cmd in ai_decide(&state, Side::Home, &profile, &mut rng) {
            if let MatchCommand::Substitute {
                ref player_off_id,
                ref player_on_id,
                ..
            } = cmd
            {
                assert!(
                    !taken_off.contains(player_on_id),
                    "the manager asked {player_on_id} to come back on at minute {} \
                     after taking him off. He is on the bench because he is finished.",
                    state.minute()
                );
                taken_off.push(player_off_id.clone());
            }
            let _ = state.apply_command(cmd);
        }
    }

    assert!(
        !taken_off.is_empty(),
        "the fixture is meant to force at least one substitution; it forced none, \
         so the assertion above never ran"
    );
}

// ---------------------------------------------------------------------------
// Five substitutions are five substitutions
// ---------------------------------------------------------------------------

/// Eight players, two of each position, so a side can keep going back to it.
fn deep_bench(prefix: &str, skill: u8) -> Vec<PlayerData> {
    let mut all = Vec::new();
    for spare in 0..2 {
        for (tag, position) in [
            ("gk", Position::Goalkeeper),
            ("def", Position::Defender),
            ("mid", Position::Midfielder),
            ("fwd", Position::Forward),
        ] {
            all.push(player(
                &format!("{prefix}_sub_{tag}{spare}"),
                position,
                skill,
                100,
            ));
        }
    }
    all
}

/// The laws allow five; the tactical branches counted to three.
///
/// `max_subs` has been 5 on `LiveMatchState` all along, and the fatigue branch
/// respected it — but the two branches that exist for exactly this situation,
/// chasing a game and protecting a lead, were both written `subs_made < 3`. A
/// side two goals down spent the last half hour with substitutions in its
/// pocket that the laws of the game said it could use.
#[test]
fn a_side_chasing_the_game_uses_more_than_three_substitutions() {
    let mut state = LiveMatchState::new(
        team("home", eleven("home", 60, 100)),
        team("away", eleven("away", 60, 100)),
        MatchConfig::default(),
        deep_bench("home", 55),
        deep_bench("away", 55),
        false,
    );

    let mut rng = StdRng::seed_from_u64(3);
    let manager = profile(90, AiPersonality::Pragmatist);
    let mut made = 0usize;

    loop {
        if state.step_minute(&mut rng).is_finished {
            break;
        }
        state.test_set_score(0, 2);
        for cmd in ai_decide(&state, Side::Home, &manager, &mut rng) {
            let is_substitution = matches!(cmd, MatchCommand::Substitute { .. });
            if state.apply_command(cmd).is_ok() && is_substitution {
                made += 1;
            }
        }
    }

    assert!(
        made > 3,
        "two goals down for the whole match with a bench of eight, the manager \
         made {made} substitutions out of the five he is allowed"
    );
}

// ---------------------------------------------------------------------------
// The nine dials underneath the play style
// ---------------------------------------------------------------------------

/// The rule the ration counts by is the engine's own, `ai::under_priced_dials`:
/// one copy, which the between-match review in `ofm_core` asks as well. This
/// pins what it counts, setting by setting, so the tests below can use it
/// rather than keep a second copy of the rule to check it against.
#[test]
fn the_ration_counts_exactly_the_four_under_priced_dials() {
    let plan = |change: fn(&mut TacticsConfig)| {
        let mut tactics = TacticsConfig::default();
        change(&mut tactics);
        under_priced_dials(&tactics)
    };
    assert_eq!(plan(|_| {}), 0, "the default plan holds none");

    // Each of the four, alone.
    assert_eq!(plan(|t| t.defensive_line = DefensiveLine::VeryLow), 1);
    assert_eq!(plan(|t| t.defensive_line = DefensiveLine::Low), 1);
    assert_eq!(plan(|t| t.defensive_shape = DefensiveShape::Compact), 1);
    assert_eq!(plan(|t| t.width = TacticsPitchWidth::Narrow), 1);
    assert_eq!(
        plan(|t| t.counter_press_duration = CounterPressDuration::Long),
        1
    );

    // Their opposites and neighbours are not under-priced.
    assert_eq!(plan(|t| t.defensive_line = DefensiveLine::High), 0);
    assert_eq!(plan(|t| t.defensive_shape = DefensiveShape::Stretched), 0);
    assert_eq!(plan(|t| t.width = TacticsPitchWidth::Wide), 0);
    assert_eq!(
        plan(|t| t.counter_press_duration = CounterPressDuration::Short),
        0
    );

    assert_eq!(
        plan(|t| {
            t.defensive_line = DefensiveLine::Low;
            t.defensive_shape = DefensiveShape::Compact;
            t.width = TacticsPitchWidth::Narrow;
            t.counter_press_duration = CounterPressDuration::Long;
        }),
        4
    );
}

/// Play out a stuck scoreline and hand back every dial the home manager turned,
/// paired with the plan as it stood after he turned it.
fn dials_turned_at(
    home: TeamData,
    home_goals: u8,
    away_goals: u8,
    profile: &AiProfile,
) -> Vec<(TacticalDial, TacticsConfig)> {
    let mut state = LiveMatchState::new(
        home,
        team("away", eleven("away", 60, 100)),
        MatchConfig::default(),
        bench("home", 55),
        bench("away", 55),
        false,
    );

    let mut rng = StdRng::seed_from_u64(13);
    let mut turned = Vec::new();

    loop {
        if state.step_minute(&mut rng).is_finished {
            break;
        }
        state.test_set_score(home_goals, away_goals);
        for cmd in ai_decide(&state, Side::Home, profile, &mut rng) {
            let turn = match cmd {
                MatchCommand::ChangeTacticalDial { dial, .. } => Some(dial),
                _ => None,
            };
            let _ = state.apply_command(cmd);
            if let Some(dial) = turn {
                turned.push((dial, state.snapshot().home_team.tactics.clone()));
            }
        }
    }

    turned
}

/// A side already playing the right way had nothing left to say.
///
/// `ChangePlayStyle` is the only tactical instruction the AI could give, and it
/// is a label for a whole approach: a side that is already Attacking and two
/// goals down would emit it, find it equal to what it is already doing, and
/// send nothing. "Push the line up" and "start the whole side attacking" are
/// different instructions, and only one of them was available.
#[test]
fn a_side_already_attacking_still_has_something_to_change() {
    let mut home = team("home", eleven("home", 60, 100));
    home.play_style = PlayStyle::Attacking;

    let turned = dials_turned_at(home, 0, 2, &profile(90, AiPersonality::Pragmatist));

    assert!(
        !turned.is_empty(),
        "two goals down all match, already set up to attack, and the manager \
         never changed a single instruction"
    );
}

/// The blueprints ration the four dials the engine gives away, at most two per
/// club. A manager free to turn them at eighty minutes would undo between the
/// whistles what the weekly review rations between matches — and "see out the
/// lead" reaches for two of the four by name.
#[test]
fn no_instruction_from_the_touchline_breaks_the_ration() {
    let mut home = team("home", eleven("home", 60, 100));
    // Already spending its whole allowance, the way a Counter or Defensive
    // blueprint does.
    home.play_style = PlayStyle::Defensive;
    home.tactics.defensive_line = DefensiveLine::Low;
    home.tactics.width = TacticsPitchWidth::Narrow;

    let turned = dials_turned_at(home, 2, 0, &profile(90, AiPersonality::Pragmatist));

    assert!(
        !turned.is_empty(),
        "a side two up at eighty minutes holding two of the four rationed dials \
         gave no instruction at all, so this test proves nothing about the ration"
    );
    for (dial, plan) in &turned {
        assert!(
            under_priced_dials(plan) <= MAX_UNDER_PRICED_DIALS,
            "{dial:?} left the side holding {} of the four dials the engine \
             under-prices: {plan:?}",
            under_priced_dials(plan)
        );
    }
}

// ---------------------------------------------------------------------------
// Somebody has to go in goal
// ---------------------------------------------------------------------------

/// A dismissed goalkeeper is the one substitution no manager has to think
/// about, and the AI had no branch for it at all: the fatigue search skips
/// goalkeepers by design, and the chasing and lead-protecting branches are
/// about outfield shape. A side played the rest of the match with
/// `pick_goalkeeper` falling through to "the first player who is still on the
/// pitch" — a centre-half in goal, for forty-five minutes, every time.
#[test]
fn a_side_whose_goalkeeper_is_sent_off_puts_another_one_in_goal() {
    let mut state = LiveMatchState::new(
        team("home", eleven("home", 60, 100)),
        team("away", eleven("away", 60, 100)),
        MatchConfig::default(),
        bench("home", 55),
        bench("away", 55),
        false,
    );

    let mut rng = StdRng::seed_from_u64(4);
    let manager = profile(50, AiPersonality::Pragmatist);

    state.step_minute(&mut rng); // kick off
    state.step_minute(&mut rng);
    state.test_send_off("home_gk");

    for _ in 0..10 {
        if state.step_minute(&mut rng).is_finished {
            break;
        }
        for cmd in ai_decide(&state, Side::Home, &manager, &mut rng) {
            let _ = state.apply_command(cmd);
        }
    }

    let snapshot = state.snapshot();
    let keeper = snapshot
        .home_team
        .players
        .iter()
        .find(|p| p.position == Position::Goalkeeper && !snapshot.sent_off.contains(&p.id));

    assert!(
        keeper.is_some(),
        "ten minutes after the goalkeeper was sent off, with a goalkeeper on the \
         bench and five substitutions unused, there is still nobody in goal: {:?}",
        snapshot
            .home_team
            .players
            .iter()
            .map(|p| (&p.id, &p.position))
            .collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// Who comes off
// ---------------------------------------------------------------------------

/// The victim used to be chosen by where the squad list happened to put him:
/// `candidates.last()` for a chasing substitution, `forwards.first()` for a
/// defensive one. Squad order is an artefact of how the side was assembled, so
/// the same player came off every match and it was never the tired one.
///
/// The manager here is at the top of the experience range, where the close-call
/// misjudgement never fires — this is about who he is aiming at, not about how
/// often he misses.
#[test]
fn the_player_taken_off_is_the_one_with_least_left_to_give() {
    let mut starters = eleven("home", 60, 100);
    // Fifteen points down on the rest of them: comfortably the most spent
    // player on the pitch, and comfortably clear of the fatigue threshold all
    // match, so this is the chasing substitution choosing a victim rather than
    // the exhaustion branch firing.
    for p in starters.iter_mut() {
        if p.id == "home_mid0" {
            p.condition = 85;
        }
    }

    let mut state = LiveMatchState::new(
        team("home", starters),
        team("away", eleven("away", 60, 100)),
        MatchConfig::default(),
        bench("home", 55),
        bench("away", 55),
        false,
    );

    let mut rng = StdRng::seed_from_u64(5);
    let manager = profile(100, AiPersonality::Pragmatist);

    loop {
        if state.step_minute(&mut rng).is_finished {
            break;
        }
        state.test_set_score(0, 2);
        for cmd in ai_decide(&state, Side::Home, &manager, &mut rng) {
            if let MatchCommand::Substitute {
                ref player_off_id, ..
            } = cmd
            {
                assert_eq!(
                    player_off_id, "home_mid0",
                    "the manager took off {player_off_id}, who was as fresh as \
                     everyone else, and left the one player who had been running \
                     on empty since kick-off out there"
                );
                return;
            }
        }
    }

    panic!("two goals down for a whole match and not one substitution was made");
}

// ---------------------------------------------------------------------------
// The manager's appetite for risk moves when he acts, not how well
// ---------------------------------------------------------------------------

/// What the home manager did, as (minute, command), while his side was held at
/// `home_goals`-`away_goals`, from `from_minute` to `until_minute` inclusive.
///
/// Nobody tires and nobody is hurt in this match (`fatigue_per_minute` and `injury_probability`
/// are zero), so nothing in it is forced: every command is a decision about the score.
fn commands_while_stuck_at(
    home_goals: u8,
    away_goals: u8,
    from_minute: u8,
    until_minute: u8,
    profile: &AiProfile,
) -> Vec<(u8, MatchCommand)> {
    let mut state = LiveMatchState::new(
        team("home", eleven("home", 60, 100)),
        team("away", eleven("away", 60, 100)),
        MatchConfig {
            fatigue_per_minute: 0.0,
            injury_probability: 0.0,
            ..MatchConfig::default()
        },
        bench("home", 55),
        bench("away", 55),
        false,
    );
    let mut rng = StdRng::seed_from_u64(11);
    let mut minutes = Vec::new();
    loop {
        if state.step_minute(&mut rng).is_finished || state.minute() > until_minute {
            break;
        }
        if state.minute() < from_minute {
            continue;
        }
        state.test_set_score(home_goals, away_goals);
        for cmd in ai_decide(&state, Side::Home, profile, &mut rng) {
            minutes.push((state.minute(), cmd.clone()));
            let _ = state.apply_command(cmd);
        }
    }
    minutes
}

/// The minutes of the substitutions among [`commands_while_stuck_at`].
fn substitution_minutes_while_stuck_at(
    home_goals: u8,
    away_goals: u8,
    from_minute: u8,
    until_minute: u8,
    profile: &AiProfile,
) -> Vec<u8> {
    commands_while_stuck_at(home_goals, away_goals, from_minute, until_minute, profile)
        .into_iter()
        .filter(|(_, command)| matches!(command, MatchCommand::Substitute { .. }))
        .map(|(minute, _)| minute)
        .collect()
}

/// The minutes of the changes of play style among [`commands_while_stuck_at`].
fn style_change_minutes_while_stuck_at(
    home_goals: u8,
    away_goals: u8,
    from_minute: u8,
    until_minute: u8,
    profile: &AiProfile,
) -> Vec<u8> {
    commands_while_stuck_at(home_goals, away_goals, from_minute, until_minute, profile)
        .into_iter()
        .filter(|(_, command)| matches!(command, MatchCommand::ChangePlayStyle { .. }))
        .map(|(minute, _)| minute)
        .collect()
}

/// Given two managers who differ only in their appetite for risk, one goal ahead
/// When the game reaches the seventieth minute
/// Then the cautious one starts protecting the lead and the bold one is still playing to win it:
///      he leaves it until the last ten minutes.
#[test]
fn a_cautious_manager_protects_a_lead_earlier_than_a_bold_one() {
    let manager = profile(90, AiPersonality::Pragmatist);

    let cautious =
        substitution_minutes_while_stuck_at(1, 0, 61, 79, &with_risk(manager.clone(), 0.0));
    let bold = substitution_minutes_while_stuck_at(1, 0, 61, 79, &with_risk(manager, 1.0));

    assert!(
        cautious.iter().any(|minute| *minute <= 72),
        "the cautious manager took no precaution with a lead at seventy: {cautious:?}"
    );
    assert!(
        bold.is_empty(),
        "the bold manager substituted before the last ten minutes: {bold:?}"
    );
}

/// Given two managers who differ only in their appetite for risk, one goal behind
/// When the game reaches the hour
/// Then the bold one reaches for the bench and the cautious one waits another ten minutes.
#[test]
fn a_bold_manager_chases_one_goal_before_a_cautious_one() {
    let manager = profile(90, AiPersonality::Pragmatist);

    let cautious =
        substitution_minutes_while_stuck_at(0, 1, 59, 66, &with_risk(manager.clone(), 0.0));
    let bold = substitution_minutes_while_stuck_at(0, 1, 59, 66, &with_risk(manager, 1.0));

    assert!(
        cautious.is_empty(),
        "the cautious manager chased a one-goal deficit at the hour: {cautious:?}"
    );
    assert!(
        bold.iter().any(|minute| *minute <= 61),
        "the bold manager did not chase at the hour: {bold:?}"
    );
}

/// Given a manager of average appetite for risk, one goal behind
/// When the game runs from the fiftieth minute to the sixty-fifth
/// Then he reaches for the bench at the hour and not before: the default is the old rule.
#[test]
fn an_average_appetite_for_risk_chases_one_goal_at_the_hour_as_before() {
    let manager = profile(90, AiPersonality::Pragmatist);
    assert!((manager.risk - 0.5).abs() < f64::EPSILON);

    let chasing = substitution_minutes_while_stuck_at(0, 1, 50, 65, &manager);

    assert_eq!(chasing, vec![60]);
}

/// Given a manager of average appetite for risk, one goal ahead
/// When the game runs from the sixty-first minute to the eighty-fifth
/// Then he starts protecting the lead at eighty and not before: the default is the old rule.
#[test]
fn an_average_appetite_for_risk_protects_a_lead_at_eighty_as_before() {
    let manager = profile(90, AiPersonality::Pragmatist);

    let protecting = substitution_minutes_while_stuck_at(1, 0, 61, 85, &manager);

    assert_eq!(protecting, vec![80]);
}

/// Given two managers who differ only in their appetite for risk, one goal behind
/// When the game reaches the hour
/// Then the bold one changes his side's play style and the cautious one leaves it.
#[test]
fn a_bold_manager_changes_play_style_for_one_goal_before_a_cautious_one() {
    let manager = profile(90, AiPersonality::Pragmatist);

    let cautious =
        style_change_minutes_while_stuck_at(0, 1, 59, 66, &with_risk(manager.clone(), 0.0));
    let bold = style_change_minutes_while_stuck_at(0, 1, 59, 66, &with_risk(manager, 1.0));

    assert!(cautious.is_empty(), "{cautious:?}");
    assert!(bold.contains(&60), "{bold:?}");
}

/// Given two managers who differ only in their appetite for risk, one goal ahead
/// When the game reaches the seventieth minute
/// Then the cautious one changes to a defensive play style and the bold one does not.
#[test]
fn a_cautious_manager_protects_a_lead_with_his_play_style_before_a_bold_one() {
    let manager = profile(90, AiPersonality::Pragmatist);

    let cautious =
        style_change_minutes_while_stuck_at(1, 0, 61, 79, &with_risk(manager.clone(), 0.0));
    let bold = style_change_minutes_while_stuck_at(1, 0, 61, 79, &with_risk(manager, 1.0));

    assert!(cautious.contains(&70), "{cautious:?}");
    assert!(bold.is_empty(), "{bold:?}");
}

// ---------------------------------------------------------------------------
// A player hurt in the match is not left on the pitch while there is a bench
// ---------------------------------------------------------------------------

/// A match to the thirtieth minute, a home player hurt in it, and the home manager asked what he
/// does about it. An unknown id hurts nobody.
fn commands_after_a_home_player_is_hurt(player_id: &str) -> (LiveMatchState, Vec<MatchCommand>) {
    let mut state = LiveMatchState::new(
        team("home", eleven("home", 60, 100)),
        team("away", eleven("away", 60, 100)),
        MatchConfig::default(),
        bench("home", 55),
        bench("away", 55),
        false,
    );
    let mut rng = StdRng::seed_from_u64(11);
    while state.minute() < 30 {
        state.step_minute(&mut rng);
    }
    state.test_injure(player_id, Side::Home);
    let commands = ai_decide(
        &state,
        Side::Home,
        &profile(50, AiPersonality::Pragmatist),
        &mut rng,
    );
    (state, commands)
}

/// Given a midfielder injured in the thirtieth minute and a full bench
/// When the manager is next asked
/// Then he takes the injured player off for the bench midfielder, without waiting for a
///      checkpoint.
#[test]
fn a_player_hurt_in_the_match_is_replaced_by_one_of_his_position() {
    let (state, commands) = commands_after_a_home_player_is_hurt("home_mid1");

    assert!(
        commands.iter().any(|command| matches!(command,
            MatchCommand::Substitute { player_off_id, player_on_id, .. }
                if player_off_id == "home_mid1" && player_on_id == "home_sub_mid")),
        "the injured player was left on the pitch at minute {}: {commands:?}",
        state.minute()
    );
}

/// Given the goalkeeper injured in the match and a goalkeeper on the bench
/// When the manager is next asked
/// Then the bench goalkeeper goes on for him.
#[test]
fn a_goalkeeper_hurt_in_the_match_is_replaced_by_the_other_goalkeeper() {
    let (_, commands) = commands_after_a_home_player_is_hurt("home_gk");

    assert!(
        commands.iter().any(|command| matches!(command,
            MatchCommand::Substitute { player_off_id, player_on_id, .. }
                if player_off_id == "home_gk" && player_on_id == "home_sub_gk")),
        "{commands:?}"
    );
}

/// Given nobody on the pitch is hurt and nobody is tired
/// When the manager is asked at an ordinary minute
/// Then he does nothing: an injury is the only reason for this branch.
#[test]
fn a_manager_with_a_fit_side_makes_no_unforced_substitution() {
    let (_, commands) = commands_after_a_home_player_is_hurt("nobody-is-called-this");

    assert!(
        !commands
            .iter()
            .any(|command| matches!(command, MatchCommand::Substitute { .. })),
        "{commands:?}"
    );
}

// ---------------------------------------------------------------------------
// A sending-off changes what a side can do
// ---------------------------------------------------------------------------

/// The home side, `skill` everywhere, with `sent_off` of its defenders already off the pitch.
fn a_side_a_man_down(sent_off: usize) -> LiveMatchState {
    let mut state = LiveMatchState::new(
        team("home", eleven("home", 60, 100)),
        team("away", eleven("away", 60, 100)),
        MatchConfig {
            fatigue_per_minute: 0.0,
            injury_probability: 0.0,
            ..MatchConfig::default()
        },
        bench("home", 55),
        bench("away", 55),
        false,
    );
    for index in 0..sent_off {
        state.test_send_off(&format!("home_def{index}"));
    }
    state
}

/// Given a side that has had a player sent off and is level with the hour gone
/// When its manager takes stock
/// Then it stops pressing and absorbs: with ten men the press is a player short everywhere it
///      goes, and the shape is what is left to defend with.
#[test]
fn a_side_a_man_down_stops_pressing_and_absorbs() {
    let mut state = a_side_a_man_down(1);
    state.test_set_score(1, 1);
    let minute = 60;
    while state.minute() < minute {
        let mut rng = StdRng::seed_from_u64(u64::from(state.minute()));
        if state.step_minute(&mut rng).is_finished {
            break;
        }
    }
    state.test_set_score(1, 1);

    let mut rng = StdRng::seed_from_u64(3);
    let commands = ai_decide(
        &state,
        Side::Home,
        &profile(70, AiPersonality::Pragmatist),
        &mut rng,
    );
    assert!(
        commands.iter().any(|command| matches!(
            command,
            MatchCommand::ChangePlayStyle {
                play_style: PlayStyle::Defensive,
                ..
            }
        )),
        "a side a man down and level at the hour did not absorb: {commands:?}"
    );
}

/// Given an eleven-a-side side that is level with the hour gone
/// When its manager takes stock
/// Then it is not told to absorb: the sending-off is what calls for that, not the clock.
#[test]
fn a_side_with_eleven_men_level_at_the_hour_does_not_absorb() {
    let mut state = a_side_a_man_down(0);
    let minute = 60;
    while state.minute() < minute {
        let mut rng = StdRng::seed_from_u64(u64::from(state.minute()));
        if state.step_minute(&mut rng).is_finished {
            break;
        }
    }
    state.test_set_score(1, 1);

    let mut rng = StdRng::seed_from_u64(3);
    let commands = ai_decide(
        &state,
        Side::Home,
        &profile(70, AiPersonality::Pragmatist),
        &mut rng,
    );
    assert!(
        !commands.iter().any(|command| matches!(
            command,
            MatchCommand::ChangePlayStyle {
                play_style: PlayStyle::Defensive,
                ..
            }
        )),
        "an eleven-a-side side that was level at the hour was told to defend: {commands:?}"
    );
}

/// Given a side whose opponent has had a player sent off, level with the hour gone
/// When its manager takes stock
/// Then it pushes the advantage: an extra man is worth more than holding a shape against ten.
#[test]
fn a_side_a_man_up_pushes_the_advantage() {
    let mut state = a_side_a_man_down(0);
    state.test_send_off("away_def0");
    let minute = 60;
    while state.minute() < minute {
        let mut rng = StdRng::seed_from_u64(u64::from(state.minute()));
        if state.step_minute(&mut rng).is_finished {
            break;
        }
    }
    state.test_set_score(1, 1);

    let mut rng = StdRng::seed_from_u64(3);
    let commands = ai_decide(
        &state,
        Side::Home,
        &profile(70, AiPersonality::Pragmatist),
        &mut rng,
    );
    assert!(
        commands.iter().any(|command| matches!(
            command,
            MatchCommand::ChangePlayStyle {
                play_style: PlayStyle::Attacking,
                ..
            }
        )),
        "a side a man up and level at the hour did not push: {commands:?}"
    );
}
