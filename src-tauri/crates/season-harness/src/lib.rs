//! Plays a generated world through consecutive seasons, by the same code paths
//! the game uses, and checks what has to stay true.
//!
//! The bugs that reach players are whole-world, multi-season bugs: promotion
//! that never runs, a season that cannot be rolled over, a fixture nobody ever
//! plays. A unit test does not see them because it builds the state it then
//! checks. This crate builds a world the way a new career does, advances it a
//! day at a time through `ofm_core::turn`, rolls each finished season over with
//! `ofm_core::end_of_season::advance_to_next_season`, and asks the rules after
//! every step.
//!
//! It drives the game and adds no game logic of its own: a rule that is a game
//! rule lives in `ofm_core` and is called from here, so the harness cannot
//! disagree with the game about what the rule is.
//!
//! * [`worlds`] builds the world a run plays in.
//! * [`calendar`] asks whether a generated calendar is clash-free, and reloads a game.
//! * [`distribution`] reports how many of the world's players are S and A tier, season by season.
//! * [`driver`] is the loop, and the only place that advances the game.
//! * [`economic_health`] judges the whole economy and the AI clubs' daily wage decisions.
//! * [`fm24`] builds a career in the FM24 world file the user imported (`APFM_WORLD_JSON`).
//! * [`fingerprint`] reduces a world to what a replay must reproduce.
//! * [`reputation`] reports where the S and A players play, by the club's reputation.
//! * [`invariants`] are the rules, held to after every day and every rollover.
//! * [`lifecycle`] are the season bookkeeping rules: results applied once, one record and one
//!   archived champion per season, milestone mail sent once.

pub mod ageing;
pub mod calendar;
pub mod career_study;
pub mod distribution;
pub mod driver;
pub mod economic_health;
pub mod eligibility;
pub mod env;
pub mod europe;
pub mod europe_watch;
pub mod finance_study;
pub mod fingerprint;
pub mod fm24;
pub mod invariants;
pub mod lifecycle;
pub mod long_career;
pub mod match_study;
pub mod registration_oracle;
pub mod reputation;
pub mod squad_study;
pub mod strategy_study;
pub mod world_health;
pub mod worlds;
