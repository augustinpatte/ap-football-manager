pub mod atomic_write;
pub(crate) mod compression;
pub mod game_database;
pub mod game_persistence;
pub mod interactive_match_repo;
pub mod legacy_migration;
pub mod manager_profile;
pub mod migrations;
pub mod replay_repo;
pub mod repositories;
pub mod save_backups;
pub mod save_index;
pub mod save_index_manager;
pub mod save_load_error;
pub mod save_manager;
mod scratch_dir;
#[cfg(test)]
pub(crate) mod stored_text;

pub use save_load_error::SaveLoadError;
