#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The relaunch for the administrator step: no window, fixed command set, then exit.
    let args: Vec<String> = std::env::args().collect();
    if let Some(job) = args.iter().position(|a| a == "--elevated-job").and_then(|i| args.get(i + 1)) {
        std::process::exit(tidyx_core::elevated::elevated_main(std::path::Path::new(job)));
    }
    tidyx_lib::run()
}
