use crate::config::Mode;
use crate::domain::Package;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

pub fn parse_args() -> CliArgs {
    CliArgs::parse()
}

#[derive(Debug, Parser)]
#[command(version, about, long_about = None)]
#[allow(clippy::struct_excessive_bools)]
pub struct CliArgs {
    #[clap(short, long)]
    pub dry: bool,

    #[clap(short, long)]
    pub verbose: bool,

    #[clap(short, long)]
    pub config: Option<String>,

    #[clap(short, long)]
    pub source: Option<PathBuf>,

    #[clap(short, long)]
    pub target: Option<PathBuf>,

    #[clap(short, long)]
    pub env: Vec<String>,

    #[clap(long)]
    pub dotfiles: bool,

    /// Creates symlinks (default)
    #[clap(long, conflicts_with_all = &["hardlink", "copy"])]
    pub symlink: bool,

    /// Create hardlinks
    #[clap(long, conflicts_with_all = &["symlink", "copy"])]
    pub hardlink: bool,

    /// Copy files
    #[clap(long, conflicts_with_all = &["symlink", "hardlink"])]
    pub copy: bool,

    #[clap(subcommand)]
    pub command: Commands,
}

impl CliArgs {
    pub fn mode(&self) -> Option<Mode> {
        match (self.symlink, self.hardlink, self.copy) {
            (false, false, false) => None,
            (true, false, false) => Some(Mode::Symlink),
            (false, true, false) => Some(Mode::Hardlink),
            (false, false, true) => Some(Mode::Copy),
            _ => unreachable!("incompatible arguments"),
        }
    }
}

#[derive(Debug, Clone, Subcommand)]
pub enum Commands {
    /// List packages
    List(List),
    /// Install packages
    Install(Install),
    /// Reinstall packages, i.e. executes a `delete --full` followed by an `install`
    Reinstall(Reinstall),
    /// Uninstall packages
    Uninstall(Uninstall),
    /// Collects files into a package
    Collect(Collect),
    /// Checks (and optionally clean) invalid symlinks
    Check(Check),
}

#[derive(Debug, Clone, Parser)]
pub struct List;

#[derive(Debug, Clone, Parser)]
pub struct Install {
    pub packages: Vec<Package>,
}

#[derive(Debug, Clone, Parser)]
pub struct Reinstall {
    pub packages: Vec<Package>,
}

#[derive(Debug, Clone, Parser)]
pub struct Uninstall {
    /// Scan target and delete links to file not existing in source anymore
    #[clap(short, long)]
    pub full: bool,
    pub packages: Vec<Package>,
}

#[derive(Debug, Clone, Parser)]
pub struct Collect {
    pub package: Package,
    pub files: Vec<PathBuf>,
}

#[derive(Debug, Clone, Parser)]
pub struct Check {
    /// Automatically delete invalid symlinks
    #[clap(short, long)]
    pub clean: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mode() {
        let args = CliArgs {
            dry: false,
            verbose: false,
            config: None,
            source: None,
            target: None,
            env: vec![],
            dotfiles: false,
            symlink: false,
            hardlink: false,
            copy: false,
            command: Commands::List(List),
        };
        assert_eq!(args.mode(), None);

        let args = CliArgs {
            dry: false,
            verbose: false,
            config: None,
            source: None,
            target: None,
            env: vec![],
            dotfiles: false,
            symlink: true,
            hardlink: false,
            copy: false,
            command: Commands::List(List),
        };
        assert_eq!(args.mode(), Some(Mode::Symlink));

        let args = CliArgs {
            dry: false,
            verbose: false,
            config: None,
            source: None,
            target: None,
            env: vec![],
            dotfiles: false,
            symlink: false,
            hardlink: true,
            copy: false,
            command: Commands::List(List),
        };
        assert_eq!(args.mode(), Some(Mode::Hardlink));

        let args = CliArgs {
            dry: false,
            verbose: false,
            config: None,
            source: None,
            target: None,
            env: vec![],
            dotfiles: false,
            symlink: false,
            hardlink: false,
            copy: true,
            command: Commands::List(List),
        };
        assert_eq!(args.mode(), Some(Mode::Copy));
    }
}
