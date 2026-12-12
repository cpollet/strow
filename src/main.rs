#![allow(dead_code)]
#![warn(clippy::pedantic)]
extern crate core;

use crate::cli::Commands;
use crate::commands::Command;
use crate::filesystem::Filesystem;
use crate::filesystem::logging::LoggingFilesystem;
use crate::filesystem::physical::PhysicalFilesystem;
use crate::filesystem::readonly::ReadonlyFilesystem;
use std::env;
use std::path::PathBuf;
use std::process::exit;

mod cli;
mod commands;
mod domain;
mod filesystem;

fn main() {
    let cli_args = cli::parse_args();

    let mut fs: Box<dyn Filesystem> = if cli_args.dry {
        if cli_args.verbose {
            Box::new(LoggingFilesystem::from(ReadonlyFilesystem::from(
                PhysicalFilesystem,
            )))
        } else {
            Box::new(ReadonlyFilesystem::from(PhysicalFilesystem))
        }
    } else {
        if cli_args.verbose {
            Box::new(LoggingFilesystem::from(PhysicalFilesystem))
        } else {
            Box::new(PhysicalFilesystem)
        }
    };

    let mut env = Env::from_env(fs.as_mut());

    if let Err(e) = match cli_args.command {
        Commands::List(list) => list.execute(&mut env),
        Commands::Install(install) => install.execute(&mut env),
        Commands::Uninstall(uninstall) => uninstall.execute(&mut env),
        Commands::Gather(gather) => gather.execute(&mut env),
    } {
        match e.source() {
            Some(s) => eprintln!("{e}: {s}"),
            None => eprintln!("{e}"),
        }

        exit(1)
    }
}

pub struct Env<'fs> {
    pub current_dir: Option<PathBuf>,
    pub strow_home: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub fs: &'fs mut dyn Filesystem,
}

impl<'fs> Env<'fs> {
    fn from_env(fs: &'fs mut dyn Filesystem) -> Self {
        Self {
            current_dir: env::current_dir().ok(),
            strow_home: env::var("STROW_HOME").ok().map(PathBuf::from),
            home: env::var("HOME").ok().map(PathBuf::from),
            fs,
        }
    }
}

#[cfg(test)]
pub struct EnvBuilder<'fs> {
    pub current_dir: Option<PathBuf>,
    pub strow_home: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub fs: &'fs mut dyn Filesystem,
}

#[cfg(test)]
impl<'fs> EnvBuilder<'fs> {
    pub fn new(fs: &'fs mut dyn Filesystem) -> Self {
        Self {
            current_dir: None,
            strow_home: None,
            home: None,
            fs,
        }
    }

    #[must_use]
    pub fn with_current_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.current_dir = Some(dir.into());
        self
    }

    #[must_use]
    pub fn with_strow_home(mut self, home: impl Into<PathBuf>) -> Self {
        self.strow_home = Some(home.into());
        self
    }

    #[must_use]
    pub fn with_home(mut self, home: impl Into<PathBuf>) -> Self {
        self.home = Some(home.into());
        self
    }

    fn build(self) -> Env<'fs> {
        Env {
            current_dir: self.current_dir,
            strow_home: self.strow_home,
            home: self.home,
            fs: self.fs,
        }
    }
}
