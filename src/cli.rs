use crate::domain::{Package, Source, Target};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

pub fn parse_args() -> CliArgs {
    CliArgs::parse()
}

#[derive(Debug, Parser)]
#[command(version, about, long_about = None)]
pub struct CliArgs {
    #[clap(short, long)]
    pub dry: bool,

    #[clap(short, long)]
    pub verbose: bool,

    #[clap(short, long)]
    pub config: Option<String>,

    #[clap(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Clone, Subcommand)]
pub enum Commands {
    /// List packages
    List(List),
    /// Install packages
    Install(Install),
    /// Reinstall packages, i.e. executes a `delete -f` followed by an `install`
    Reinstall(Reinstall),
    /// Uninstall packages
    Uninstall(Uninstall),
    /// Gathers files into a package
    Gather(Gather),
    /// Checks (and optionally clean) invalid symlinks
    Check(Check),
}

#[derive(Debug, Clone, Parser)]
pub struct List {
    #[clap(short, long)]
    pub source: Option<Source>,
}

#[derive(Debug, Clone, Parser)]
pub struct Install {
    #[clap(short, long)]
    pub source: Option<Source>,

    #[clap(short, long)]
    pub target: Option<Target>,

    pub packages: Vec<Package>,
}

#[derive(Debug, Clone, Parser)]
pub struct Reinstall {
    #[clap(short, long)]
    pub source: Option<Source>,

    #[clap(short, long)]
    pub target: Option<Target>,

    pub packages: Vec<Package>,
}

#[derive(Debug, Clone, Parser)]
pub struct Uninstall {
    #[clap(short, long)]
    pub source: Option<Source>,

    #[clap(short, long)]
    pub target: Option<Target>,

    /// Scan target and delete links to file not existing in source anymore
    #[clap(short, long)]
    pub full: bool,

    pub packages: Vec<Package>,
}

#[derive(Debug, Clone, Parser)]
pub struct Gather {
    #[clap(short, long)]
    pub source: Option<Source>,

    #[clap(short, long)]
    pub target: Option<Target>,

    pub package: Package,

    pub files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Parser)]
pub struct Check {
    #[clap(short, long)]
    pub source: Option<Source>,

    #[clap(short, long)]
    pub target: Option<Target>,

    /// Automatically delete invalid symlinks
    #[clap(short, long)]
    pub clean: bool,
}
