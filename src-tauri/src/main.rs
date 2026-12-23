// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// A played day allocates and frees several buffers the size of the whole career (the answer to the
/// screen, the encoded save). macOS's allocator keeps freed blocks of that size for a long time;
/// this one gives them back.
#[cfg(target_os = "macos")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    openfootmanager_lib::run()
}
