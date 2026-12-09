#![allow(dead_code)]
#![warn(clippy::pedantic)]
extern crate core;

use crate::cli::Commands;
use crate::commands::Command;
use std::env;
use std::io::{Stderr, Stdout, stderr, stdout};
use std::path::PathBuf;
use std::process::exit;

mod cli;
mod commands;
mod domain;

fn main() {
    let cli_args = cli::parse_args();
    let mut env = Env::from_env();

    let _ = match cli_args.command {
        Commands::List(list) => list.execute(&mut env),
        Commands::Install(install) => install.execute(&mut env),
        Commands::Uninstall(uninstall) => uninstall.execute(&mut env),
        Commands::Gather(gather) => gather.execute(&mut env),
    }
    .inspect_err(|e| {
        match e.source() {
            Some(s) => eprintln!("{e}: {s}"),
            None => eprintln!("{e}"),
        }

        exit(1)
    });
}

pub struct Env<O, E> {
    pub current_dir: Option<PathBuf>,
    pub strow_home: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub stdout: O,
    pub stderr: E,
}

impl Env<Stdout, Stderr> {
    fn from_env() -> Self {
        Self {
            current_dir: env::current_dir().ok(),
            strow_home: env::var("STROW_HOME").ok().map(PathBuf::from),
            home: env::var("HOME").ok().map(PathBuf::from),
            stdout: stdout(),
            stderr: stderr(),
        }
    }
}

#[cfg(test)]
impl Env<Vec<u8>, Vec<u8>> {
    pub(crate) fn from_str(
        current_dir: Option<&str>,
        strow_home: Option<&str>,
        home: Option<&str>,
    ) -> Self {
        Self {
            current_dir: current_dir.map(PathBuf::from),
            strow_home: strow_home.map(PathBuf::from),
            home: home.map(PathBuf::from),
            stdout: Vec::new(),
            stderr: Vec::new(),
        }
    }

    pub(crate) fn empty() -> Self {
        Self {
            current_dir: None,
            strow_home: None,
            home: None,
            stdout: Vec::new(),
            stderr: Vec::new(),
        }
    }

    pub(crate) fn stdout_as_str(&self) -> &str {
        str::from_utf8(&self.stdout).unwrap()
    }

    pub(crate) fn stderr_as_str(&self) -> &str {
        str::from_utf8(&self.stderr).unwrap()
    }
}
