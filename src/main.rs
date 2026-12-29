mod config;
mod download;
mod project;
mod sdk;
mod tool;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::{env, ffi::OsString, path::PathBuf, process::Command};

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser)]
#[command(
    version,
    about = "Manage Go SDKs, project dependencies and global tools"
)]
struct Cli {
    /// Print commands, paths and downloads
    #[arg(short, long, global = true)]
    verbose: bool,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Print the gom version
    Version,
    /// Manage gom itself
    #[command(name = "self", subcommand)]
    Self_(Maintenance),
    /// Manage Go SDKs
    #[command(subcommand)]
    Go(Sdk),
    /// Manage global Go tools
    #[command(subcommand)]
    Tool(tool::Tool),
    /// Create a Go project
    Init {
        #[arg(default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        module: Option<String>,
        #[arg(long)]
        no_git: bool,
        /// Allow a non-empty directory
        #[arg(long)]
        force: bool,
    },
    /// Pass flags and packages to go build
    #[command(disable_help_flag = true)]
    Build {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<OsString>,
    },
    /// Add dependencies with go get
    Add {
        #[arg(short, long)]
        upgrade: bool,
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// Drop module requirements
    Remove {
        #[arg(required = true)]
        packages: Vec<String>,
    },
    /// Tidy and download dependencies
    Sync {
        /// Report differences without modifying module files
        #[arg(long)]
        check: bool,
    },
}

#[derive(Subcommand)]
enum Maintenance {
    /// Print version and executable path
    Version,
    /// Install the latest gom release
    Update,
}

#[derive(Subcommand)]
enum Sdk {
    /// List installed and available SDKs
    List,
    /// Download stable SDKs
    Install {
        #[arg(required = true)]
        versions: Vec<String>,
    },
    /// Pin an installed SDK for this project or globally
    Use {
        version: String,
        #[arg(long)]
        global: bool,
    },
    /// Remove gom-managed SDKs
    Uninstall {
        #[arg(required = true)]
        versions: Vec<String>,
    },
}

fn run(cmd: &mut Command, verbose: bool) -> Result<()> {
    if verbose {
        eprintln!("{cmd:?}");
    }
    let status = cmd.status()?;
    anyhow::ensure!(
        status.success(),
        "{:?} failed ({status})",
        cmd.get_program()
    );
    Ok(())
}

fn main() -> Result<()> {
    let Cli { verbose, action } = Cli::parse();
    let cwd = env::current_dir()?;
    match action {
        Action::Version => println!("{VERSION}"),
        Action::Self_(Maintenance::Version) => {
            println!("gom {VERSION}\nbinary: {}", env::current_exe()?.display())
        }
        Action::Self_(Maintenance::Update) => download::update(verbose)?,
        Action::Go(Sdk::List) => sdk::list(verbose)?,
        Action::Go(Sdk::Install { versions }) => download::install(&versions, verbose)?,
        Action::Go(Sdk::Uninstall { versions }) => {
            for v in versions {
                sdk::uninstall(&v)?
            }
        }
        Action::Go(Sdk::Use { version, global }) => {
            let v = sdk::find(&version)?.version.to_string();
            if global {
                config::set_global(&v)?;
                println!("Global default Go version set to {v}");
            } else {
                project::pin(&cwd, &v)?;
                println!("Project Go version set to {v}");
            }
        }
        Action::Tool(action) => tool::execute(action, &cwd, verbose)?,
        Action::Init {
            dir,
            module,
            no_git,
            force,
        } => project::init(&dir, module, no_git, force, verbose)?,
        other => project::execute(other, &cwd, verbose)?,
    }
    Ok(())
}
