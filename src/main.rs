#![allow(dead_code)]
#![warn(clippy::pedantic)]

use crate::cli::Commands;
use std::process::exit;

mod cli;
mod commands;
mod domain;

fn main() {
    let cli_args = cli::parse_args();

    let _ = match cli_args.command {
        Commands::List(list) => list.execute(),
        Commands::Install(install) => install.execute(),
        Commands::Uninstall(uninstall) => uninstall.execute(),
    }
    .inspect_err(|e| {
        match e.source() {
            Some(s) => eprintln!("{e}: {s}"),
            None => eprintln!("{e}"),
        }

        exit(1)
    });
}
