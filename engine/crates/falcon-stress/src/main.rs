//! falcon-stress: floods an installed Falcon the way a browser can, and measures what it does to the
//! computer: processes, windows, memory, handles, and how fast the window still answers.
//!
//! It is meant for throw-away machines and refuses to run anywhere but on GitHub Actions.
//!
//!   falcon-stress flood   --app falcon.exe --host falcon-host.exe --count 3000 --secs 10 [--not-running] [--silent] [--url BASE]
//!   falcon-stress hung    --app falcon.exe --host falcon-host.exe     starts more Falcons while the first one is frozen
//!   falcon-stress soak    --minutes 60 --url BASE --dir FOLDER         the engine for an hour with stalls, drops and kills
//!   falcon-stress idle    --app falcon.exe --secs 60                  CPU, memory and disk writes in the tray
//!
//! Prints one JSON line with the results.

#[cfg(windows)]
mod soak;
#[cfg(windows)]
mod win;

fn main() {
    if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
        eprintln!("falcon-stress can freeze a computer, so it only runs on GitHub Actions.");
        std::process::exit(2);
    }
    #[cfg(windows)]
    win::main();
    #[cfg(not(windows))]
    eprintln!("falcon-stress is for Windows");
}
