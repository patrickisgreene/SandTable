use std::path::PathBuf;

use bevy::{
    log::{DEFAULT_FILTER, Level, LogPlugin},
    prelude::*,
};
use clap::Parser;

#[derive(Debug, Parser, Clone, Resource)]
#[command(version, about)]
pub struct CliArgs {
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,

    /// Log filter to append to the default log filter.
    #[arg(short = 'l', long, default_value = "")]
    pub log_filter: String,

    ///Remove Bevys default log filter.
    #[arg(short = 'r', long)]
    pub remove_default_log_filter: bool,

    #[arg(name = "FILE")]
    pub file: Option<PathBuf>,
}

impl CliArgs {
    pub fn get() -> CliArgs { CliArgs::parse() }

    pub fn log_level(&self) -> Level {
        match self.verbose {
            0 => Level::INFO, // default
            1 => Level::DEBUG,
            2.. => Level::TRACE, // 2 or more → Trace
        }
    }

    pub fn log_filter(&self) -> String {
        if self.remove_default_log_filter {
            self.log_filter.clone()
        } else {
            format!("{},{}", DEFAULT_FILTER, self.log_filter)
        }
    }

    pub fn log_plugin(&self) -> LogPlugin {
        LogPlugin {
            filter: self.log_filter(),
            level: self.log_level(),
            ..Default::default()
        }
    }

    /// The directory the app treats as its Bevy asset root: `FILE`'s parent directory if one was
    /// given, or the current working directory otherwise. Always absolute -- resolved against
    /// `current_dir()`, not returned as-is, since `FILE`'s parent may be relative (`subdir/x.snd`)
    /// or even empty (`x.snd` on its own: `Path::parent()` returns `Some("")` for a bare
    /// filename, *not* `None`, so leaving it unresolved silently pointed the asset root at
    /// wherever Bevy's own default base path happens to be rather than the directory the command
    /// was actually run from).
    pub fn workspace_dir(&self) -> PathBuf {
        let cwd = std::env::current_dir().unwrap();
        match &self.file {
            None => cwd,
            Some(file) => match file
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
            {
                // `Path::join` with an absolute `parent` discards `cwd` and uses `parent`
                // directly, so this also handles an absolute `FILE` correctly without a separate
                // branch.
                Some(parent) => cwd.join(parent),
                None => cwd,
            },
        }
    }
}
