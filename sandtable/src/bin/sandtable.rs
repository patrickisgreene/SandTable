use bevy::{app::AppExit, prelude::*};
use sandtable::SandTablePlugins;
use snd_app::{CliArgs, Command};

/// `AppExit` implements `std::process::Termination`, so returning it here is enough to get the
/// right process exit code -- `design/app/CliArgs.md`'s exit-code rules (`run` returns `1` on any
/// error, `0` on success; `open` never exits non-zero for a bad/missing `FILE`) are entirely
/// `sandtable::headless::HeadlessRunPlugin`'s (and the GUI's own default-`Success`) concern, not
/// this `main`'s.
fn main() -> AppExit {
    let args = CliArgs::get();
    match args.command() {
        Command::Open { .. } => App::new().add_plugins(SandTablePlugins::default()).run(),
        Command::Run { .. } => App::new()
            .add_plugins(SandTablePlugins::headless(args))
            .run(),
    }
}
