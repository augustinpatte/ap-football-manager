//! Installs the FM24 world exactly as the game's button does (`install::install_world`), into a
//! directory of the caller's choosing, and prints the status before and after.
//!
//! `cargo run --release -p fm24-adapter --example data17_install -- <world.db> <app-data-dir>`
//!
//! `<app-data-dir>` receives `databases/`, `fm24-import/` and the marker, as the app's own data
//! directory does. Never point it at the real one while testing.

use fm24_adapter::install;
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [world_db, app_data] = args.as_slice() else {
        return Err("usage: data17_install <world.db> <app-data-dir>".to_string());
    };
    let databases = app_data.join("databases");
    println!("before: {:?}", install::install_status(&databases));
    let installed = install::install_world(world_db, &app_data.join("fm24-import"), &databases)?;
    println!(
        "installed {} sha256 {} ({} bytes, {} checks)",
        installed.world_path.display(),
        installed.sha256,
        installed.bytes,
        installed.checks_total
    );
    println!("after: {:?}", install::install_status(&databases));
    Ok(())
}
