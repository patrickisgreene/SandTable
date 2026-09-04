use std::path::PathBuf;

use bevy::{
    log::{DEFAULT_FILTER, Level, LogPlugin},
    prelude::*,
};
use clap::{Parser, Subcommand, ValueEnum};

/// Restructured from the old flat `CliArgs` (single `open`-only shape) into subcommands, per
/// `design/app/CliArgs.md` -- accommodates `run`'s headless execution mode without overloading one
/// flag set. `sandtable [FILE]` with no subcommand keyword stays equivalent to
/// `sandtable open [FILE]` (see [`CliArgs::command`]) -- clap allows a struct to carry both its own
/// top-level positional/args and an `Option<Subcommand>` field, matching first against the
/// subcommand names before falling back to the top-level shape, so this needs no custom
/// pre-parsing of `argv`.
#[derive(Debug, Parser, Clone, Resource)]
#[command(version, about)]
pub struct CliArgs {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Only meaningful when no subcommand keyword was given -- see [`CliArgs::command`].
    #[arg(name = "FILE")]
    pub file: Option<PathBuf>,

    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    pub verbose: u8,

    /// Log filter to append to the default log filter.
    #[arg(short = 'l', long, default_value = "", global = true)]
    pub log_filter: String,

    /// Remove Bevy's default log filter.
    #[arg(short = 'r', long, global = true)]
    pub remove_default_log_filter: bool,

    /// Loads extensions from this directory **in addition to** the default platform user-data
    /// directory (`design/DirectoryStructure.md`) -- doesn't replace it. Intended for
    /// developing/testing a loadable extension without installing it to the default location.
    #[arg(long, global = true)]
    pub extensions_dir: Option<PathBuf>,
}

#[derive(Debug, Subcommand, Clone, PartialEq, Eq)]
pub enum Command {
    /// Launches the editor GUI. `sandtable [FILE]` with no subcommand keyword is equivalent.
    Open {
        #[arg(name = "FILE")]
        file: Option<PathBuf>,

        /// Enables the authenticated development MCP listener on loopback.
        #[arg(long)]
        mcp: bool,

        /// Fixed loopback port for development MCP. Omit to choose an available port.
        #[arg(long, requires = "mcp")]
        mcp_port: Option<u16>,

        /// Development bearer token. Omit to generate a high-entropy token.
        #[arg(long, requires = "mcp", hide_env_values = true)]
        mcp_token: Option<String>,

        /// Enables Bevy's Remote Protocol (BRP) HTTP listener on loopback, for external dev
        /// tooling -- a different, already-existing protocol from the MCP flags above, not to be
        /// confused with them.
        #[arg(long)]
        remote: bool,

        /// Fixed loopback port for BRP. Omit to use Bevy's default (15702).
        #[arg(long, requires = "remote")]
        remote_port: Option<u16>,
    },
    /// Runs a System graph's target(s) headlessly and exits -- no window opened. See
    /// `design/system/SystemExecution.md` for the run algorithm this drives (pre-flight
    /// verification, compile, dispatch) and `design/app/CliArgs.md` for this subcommand's own
    /// exit-code/graph-resolution rules.
    Run {
        #[arg(name = "FILE")]
        file: PathBuf,

        /// The graph to run, as either its `GraphId` (UUID) or its label -- see
        /// `design/app/CliArgs.md`'s "Graph label" section. The UUID form wins if both happen to
        /// match different graphs.
        #[arg(long)]
        graph: String,

        /// The push/pull-targeted node to run, identified the same way a `--graph` UUID is (a
        /// `GraphNodeId`). Omitting this runs every push/pull-targeted node in the graph.
        #[arg(long)]
        target: Option<String>,

        #[arg(long, value_enum, default_value_t = RunDirection::Push)]
        direction: RunDirection,

        /// Run multiple targets one at a time (in an unspecified-but-deterministic order) instead
        /// of the default parallel scheduling. Only meaningful when `--target` is omitted and more
        /// than one target exists.
        #[arg(long)]
        sequential: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RunDirection {
    Push,
    Pull,
}

impl CliArgs {
    pub fn get() -> CliArgs { CliArgs::parse() }

    /// Normalizes the bare-`FILE`-defaults-to-`open` shape (no subcommand keyword given) into a
    /// concrete [`Command`], so every other consumer only ever has to deal with one shape.
    pub fn command(&self) -> Command {
        self.command.clone().unwrap_or_else(|| Command::Open {
            file:        self.file.clone(),
            mcp:         false,
            mcp_port:    None,
            mcp_token:   None,
            remote:      false,
            remote_port: None,
        })
    }

    /// The file this invocation operates on, regardless of which subcommand -- `Run`'s `FILE` is
    /// required, `Open`'s is optional.
    pub fn file(&self) -> Option<PathBuf> {
        match self.command() {
            Command::Open { file, .. } => file,
            Command::Run { file, .. } => Some(file),
        }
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

    /// The directory the app treats as its Bevy asset root: `FILE`'s parent directory if one was
    /// given, or the current working directory otherwise. Always absolute -- resolved against
    /// `current_dir()`, not returned as-is, since `FILE`'s parent may be relative (`subdir/x.snd`)
    /// or even empty (`x.snd` on its own: `Path::parent()` returns `Some("")` for a bare
    /// filename, *not* `None`, so leaving it unresolved silently pointed the asset root at
    /// wherever Bevy's own default base path happens to be rather than the directory the command
    /// was actually run from).
    pub fn workspace_dir(&self) -> PathBuf {
        let cwd = std::env::current_dir().unwrap();
        match self.file() {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_file_defaults_to_open() {
        let cli = CliArgs::try_parse_from(["sandtable", "project.snd"]).unwrap();
        assert_eq!(
            cli.command(),
            Command::Open {
                file:        Some(PathBuf::from("project.snd")),
                mcp:         false,
                mcp_port:    None,
                mcp_token:   None,
                remote:      false,
                remote_port: None,
            }
        );
    }

    #[test]
    fn no_args_defaults_to_open_with_no_file() {
        let cli = CliArgs::try_parse_from(["sandtable"]).unwrap();
        assert_eq!(
            cli.command(),
            Command::Open {
                file:        None,
                mcp:         false,
                mcp_port:    None,
                mcp_token:   None,
                remote:      false,
                remote_port: None,
            }
        );
    }

    #[test]
    fn explicit_open_subcommand() {
        let cli = CliArgs::try_parse_from(["sandtable", "open", "project.snd"]).unwrap();
        assert_eq!(
            cli.command(),
            Command::Open {
                file:        Some(PathBuf::from("project.snd")),
                mcp:         false,
                mcp_port:    None,
                mcp_token:   None,
                remote:      false,
                remote_port: None,
            }
        );
    }

    #[test]
    fn run_subcommand_parses_every_flag() {
        let cli = CliArgs::try_parse_from([
            "sandtable",
            "run",
            "project.snd",
            "--graph",
            "main",
            "--target",
            "abc",
            "--direction",
            "pull",
            "--sequential",
        ])
        .unwrap();
        assert_eq!(
            cli.command(),
            Command::Run {
                file:       PathBuf::from("project.snd"),
                graph:      "main".into(),
                target:     Some("abc".into()),
                direction:  RunDirection::Pull,
                sequential: true,
            }
        );
    }

    #[test]
    fn run_requires_graph() {
        assert!(CliArgs::try_parse_from(["sandtable", "run", "project.snd"]).is_err());
    }

    #[test]
    fn mcp_options_require_explicit_activation() {
        assert!(CliArgs::try_parse_from(["sandtable", "open", "--mcp-port", "9000"]).is_err());
        let cli = CliArgs::try_parse_from([
            "sandtable",
            "open",
            "project.snd",
            "--mcp",
            "--mcp-port",
            "9000",
        ])
        .unwrap();
        assert!(matches!(
            cli.command(),
            Command::Open {
                mcp: true,
                mcp_port: Some(9000),
                ..
            }
        ));
    }

    #[test]
    fn remote_options_require_explicit_activation() {
        assert!(CliArgs::try_parse_from(["sandtable", "open", "--remote-port", "9001"]).is_err());
        let cli = CliArgs::try_parse_from([
            "sandtable",
            "open",
            "project.snd",
            "--remote",
            "--remote-port",
            "9001",
        ])
        .unwrap();
        assert!(matches!(
            cli.command(),
            Command::Open {
                remote: true,
                remote_port: Some(9001),
                ..
            }
        ));
    }

    #[test]
    fn global_flags_work_after_the_subcommand() {
        let cli =
            CliArgs::try_parse_from(["sandtable", "open", "project.snd", "-v", "-v"]).unwrap();
        assert_eq!(cli.verbose, 2);
    }

    #[test]
    fn workspace_dir_resolves_against_run_files_parent() {
        let cli =
            CliArgs::try_parse_from(["sandtable", "run", "subdir/project.snd", "--graph", "main"])
                .unwrap();
        let expected = std::env::current_dir().unwrap().join("subdir");
        assert_eq!(cli.workspace_dir(), expected);
    }
}
