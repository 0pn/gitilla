// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Git starts this executable in place of `ssh`, to choose the SSH agent (see ssh_agent.rs).
    if let Some(code) = gitilla_lib::connect_main() {
        std::process::exit(code);
    }
    // It also starts it as its askpass to read HTTPS credentials (see credentials.rs).
    if let Some(code) = gitilla_lib::askpass_main() {
        std::process::exit(code);
    }
    gitilla_lib::run()
}
