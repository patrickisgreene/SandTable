use std::path::PathBuf;

use bevy::{
    log::{DEFAULT_FILTER, Level, LogPlugin},
    prelude::*,
};
use clap::Parser;

#[derive(Debug, Parser, Clone)]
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
    pub fn get() -> CliArgs {
        CliArgs::parse()
    }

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

    pub fn workspace_dir(&self) -> PathBuf {
        match &self.file {
            None => std::env::current_dir().unwrap(),
            Some(file) => match file.parent() {
                Some(parent) => parent.to_path_buf(),
                None => std::env::current_dir().unwrap(),
            },
        }
    }
}