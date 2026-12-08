//! REALISM18 B4: what AI managers do with their substitutions in the five-zone engine.
//!
//! `ai_substitution_study <matches>`: plays `matches` fixtures between AI clubs of LaLiga (real squads and
//! benches, one `game.seed` each) and reports, per side, how many substitutions were made and when,
//! whether an injured player was replaced, whether the replacement came from the same position
//! group, and how good the player taken off was among his side's eleven. Lines start with `R18S|`.
use std::collections::HashMap;

use engine::EventType;
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::match_study::play_fixture;

fn main() -> Result<(), String> {
    let matches: u64 = std::env::args()
        .nth(1)
        .map_or(200, |s| s.parse().unwrap_or(200));
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game = build_fm24_career(&path, "fm-c-1113", 1)?;
    let league: Vec<String> = game
        .competitions
        .iter()
        .find(|c| c.id == "fm-k-52")
        .ok_or("LaLiga")?
        .participant_ids
        .iter()
        .filter(|id| id.as_str() != "fm-c-1113")
        .cloned()
        .collect();
    let info: HashMap<String, (u8, usize)> = game
        .players
        .iter()
        .map(|p| {
            (
                p.id.clone(),
                (
                    p.ovr,
                    ofm_core::squad_floor::group_index(&p.natural_position),
                ),
            )
        })
        .collect();
    let mut by_count = [0usize; 7];
    let (mut sides, mut subs_total, mut minutes) = (0usize, 0usize, Vec::<u8>::new());
    let (mut injuries, mut injuries_replaced, mut same_group, mut cross_group) =
        (0usize, 0usize, 0usize, 0usize);
    let (mut injury_same, mut injury_cross) = (0usize, 0usize);
    let mut matrix = [[0usize; 4]; 4];
    let mut best_off = [0usize; 11];
    let (mut before_60, mut after_80, mut over_limit) = (0usize, 0usize, 0usize);
    let mut gk_off_without_injury = 0usize;
    for n in 0..matches {
        let home = &league[(n as usize) % league.len()];
        let away = &league[((n as usize) * 7 + 3) % league.len()];
        if home == away {
            continue;
        }
        game.seed = 51_000 + n;
        let fixture = play_fixture(&mut game, home, away)?;
        let report = fixture.report;
        for side in [engine::Side::Home, engine::Side::Away] {
            sides += 1;
            let events: Vec<_> = report.events.iter().filter(|e| e.side == side).collect();
            let subs: Vec<_> = events
                .iter()
                .filter(|e| e.event_type == EventType::Substitution)
                .collect();
            by_count[subs.len().min(6)] += 1;
            if subs.len() > 5 {
                over_limit += 1;
            }
            subs_total += subs.len();
            let injured: Vec<_> = events
                .iter()
                .filter(|e| e.event_type == EventType::Injury)
                .collect();
            for sub in &subs {
                minutes.push(sub.minute);
                before_60 += usize::from(sub.minute < 60);
                after_80 += usize::from(sub.minute >= 80);
                if let (Some(on), Some(off)) = (&sub.player_id, &sub.secondary_player_id)
                    && let (Some(a), Some(b)) = (info.get(on), info.get(off))
                {
                    {
                        matrix[b.1.min(3)][a.1.min(3)] += 1;
                        let hurt = injured
                            .iter()
                            .any(|i| i.player_id.as_deref() == Some(off.as_str()));
                        if a.1 == b.1 {
                            same_group += 1;
                            injury_same += usize::from(hurt);
                        } else {
                            cross_group += 1;
                            injury_cross += usize::from(hurt);
                        }
                        if b.1 == 0 && !injured.iter().any(|i| i.player_id.as_deref() == Some(off))
                        {
                            gk_off_without_injury += 1;
                        }
                    }
                }
            }
            for injury in &injured {
                let Some(hurt) = injury.player_id.as_deref() else {
                    continue;
                };
                if injury.minute >= 88 {
                    continue;
                }
                injuries += 1;
                if subs.iter().any(|s| {
                    s.secondary_player_id.as_deref() == Some(hurt) && s.minute >= injury.minute
                }) {
                    injuries_replaced += 1;
                }
            }
            // rank of each player taken off among the side's starters by rating (0 = the best)
            let starters: Vec<u8> = report
                .player_stats
                .iter()
                .filter(|(id, st)| {
                    st.minutes_played >= 85
                        || subs
                            .iter()
                            .any(|s| s.secondary_player_id.as_deref() == Some(id.as_str()))
                })
                .filter_map(|(id, _)| info.get(id).map(|v| v.0))
                .collect();
            let _ = starters;
            for sub in &subs {
                if let Some(off) = sub.secondary_player_id.as_ref().and_then(|id| info.get(id)) {
                    let team = if side == engine::Side::Home {
                        home
                    } else {
                        away
                    };
                    let mut xi: Vec<u8> = game
                        .players
                        .iter()
                        .filter(|p| p.team_id.as_deref() == Some(team.as_str()))
                        .map(|p| p.ovr)
                        .collect();
                    xi.sort_unstable_by(|a, b| b.cmp(a));
                    let rank = xi.iter().position(|o| *o <= off.0).unwrap_or(10).min(10);
                    best_off[rank] += 1;
                }
            }
        }
    }
    minutes.sort_unstable();
    let med = minutes.get(minutes.len() / 2).copied().unwrap_or(0);
    println!(
        "R18S|sideMatches={sides}|subsPerSide={:.2}|byCount0..5+={by_count:?}|overLimit={over_limit}",
        subs_total as f64 / sides as f64
    );
    println!(
        "R18S|medianMinute={med}|before60={:.2}|from80={:.2}",
        before_60 as f64 / subs_total.max(1) as f64,
        after_80 as f64 / subs_total.max(1) as f64
    );
    println!(
        "R18S|injuries(<88')={injuries}|replaced={injuries_replaced}|share={:.2}",
        injuries_replaced as f64 / injuries.max(1) as f64
    );
    println!(
        "R18S|replacementSameGroup={same_group}|crossGroup={cross_group}|keeperOffWithoutInjury={gk_off_without_injury}"
    );
    println!("R18S|injuryDrivenSameGroup={injury_same}|injuryDrivenCrossGroup={injury_cross}");
    println!("R18S|offGroup(GK,DEF,MID,FWD) -> onGroup matrix={matrix:?}");
    println!("R18S|rankOfPlayerOff(by squad rating, 0=best)={best_off:?}");
    Ok(())
}
