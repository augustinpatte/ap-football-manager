//! REALISM18 B3: what the assistant's tactical plan does for a dominant club, all else equal.
//!
//! `realism18_tactics <club_id> <matches_per_variant>`: the club's own eleven and the same opponents
//! (the other clubs of its league, home and away alternately, one `game.seed` per match), played
//! with the plan the club has under each variant. Lines start with `R18T|`.
//!
//! Variants: `neutral` (default Balanced plan, what an undelegated club starts with),
//! `assistant` (the plan the delegated assistant chose for Real Madrid: Possession, short build-up,
//! wide, patient, high line, long counter-press, slow breaks), `assistant_medium_line` (the same
//! with a medium defensive line) and `balanced_assistant_phases` (Balanced style, the same dials).
use domain::team::{
    BreakSpeed, BuildUpStyle, CounterPressDuration, DefensiveLine, DefensiveShape, MarkingStyle,
    PitchWidth, PlayStyle, PressingIntensity, TacticsPhaseSettings, Tempo,
};
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::match_study::{Football, mean_se, play};

fn assistant_plan() -> TacticsPhaseSettings {
    TacticsPhaseSettings {
        build_up_style: BuildUpStyle::Short,
        width: PitchWidth::Wide,
        tempo: Tempo::Patient,
        defensive_line: DefensiveLine::High,
        pressing_intensity: PressingIntensity::Medium,
        defensive_shape: DefensiveShape::Normal,
        marking_style: MarkingStyle::Zonal,
        counter_press_duration: CounterPressDuration::Long,
        break_speed: BreakSpeed::Slow,
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let club = args.first().ok_or("club")?.clone();
    let matches: u64 = args.get(1).ok_or("matches")?.parse().map_err(|_| "n")?;
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game = build_fm24_career(&path, &club, 1)?;
    let opponents: Vec<String> = game
        .competitions
        .iter()
        .find(|c| c.participant_ids.iter().any(|id| *id == club) && c.participant_ids.len() >= 16)
        .ok_or("league")?
        .participant_ids
        .iter()
        .filter(|id| **id != club)
        .cloned()
        .collect();
    let variants: [(&str, PlayStyle, TacticsPhaseSettings); 4] = [
        (
            "neutral",
            PlayStyle::Balanced,
            TacticsPhaseSettings::default(),
        ),
        ("assistant", PlayStyle::Possession, assistant_plan()),
        (
            "assistant_medium_line",
            PlayStyle::Possession,
            TacticsPhaseSettings {
                defensive_line: DefensiveLine::Medium,
                ..assistant_plan()
            },
        ),
        (
            "balanced_assistant_phases",
            PlayStyle::Balanced,
            assistant_plan(),
        ),
    ];
    for (name, style, phases) in variants {
        if let Some(team) = game.teams.iter_mut().find(|t| t.id == club) {
            team.play_style = style;
            team.tactics_phase = phases;
        }
        let results: Vec<_> = (0..matches)
            .map(|n| {
                game.seed = 77_000 + n;
                let opponent = &opponents[(n as usize / 2) % opponents.len()];
                if n % 2 == 0 {
                    play(&mut game, Football::FiveZone, &club, opponent)
                        .expect("plays")
                        .0
                } else {
                    play(&mut game, Football::FiveZone, opponent, &club)
                        .expect("plays")
                        .1
                }
            })
            .collect();
        let col = |f: fn(&season_harness::match_study::SideResult) -> f64| -> (f64, f64) {
            mean_se(&results.iter().map(f).collect::<Vec<_>>())
        };
        let (pts, pts_se) = col(|r| r.points);
        let (gf, _) = col(|r| r.goals_for);
        let (ga, ga_se) = col(|r| r.goals_against);
        let lost = results.iter().filter(|r| r.points == 0.0).count() as f64 / results.len() as f64;
        let (shots, _) = col(|r| r.shots);
        println!(
            "R18T|{club}|{name}|n={}|pts={pts:.3}±{pts_se:.3}|gf={gf:.2}|ga={ga:.2}±{ga_se:.2}|lost={lost:.3}|shots={shots:.1}",
            results.len()
        );
    }
    Ok(())
}
