//! The staff as a working organisation: posts and limits, hiring, delegation, the assistant's
//! recommendations and what the staff's quality changes in the simulation.

pub mod ai;
pub mod assistant;
pub mod delegation;
#[cfg(test)]
mod delegation_ambition;
mod delegation_control;
mod delegation_free_agents;
mod delegation_internal;
mod delegation_listing;
mod delegation_loans;
mod delegation_offers;
pub mod delegation_owner;
mod delegation_plan;
#[cfg(test)]
mod delegation_playtest;
pub mod delegation_policy;
#[cfg(test)]
mod delegation_recent_signing_tests;
mod delegation_recruitment;
mod delegation_replacement;
#[cfg(test)]
mod delegation_replacement_tests;
mod delegation_report;
#[cfg(test)]
mod delegation_scenarios;
mod delegation_scouting;
mod delegation_search;
mod delegation_squad;
mod delegation_stance;
pub mod delegation_status;
mod delegation_training;
pub mod market;
pub mod profile;
