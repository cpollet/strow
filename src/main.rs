extern crate core;

use crate::cli::{CliArgs, Commands};
use crate::commands::Command;
use crate::config::Config;
use crate::env::Env;
use crate::filesystem::Filesystem;
use crate::filesystem::logging::LoggingFilesystem;
use crate::filesystem::physical::PhysicalFilesystem;
use crate::filesystem::readonly::ReadonlyFilesystem;
use std::path::PathBuf;
use std::process::exit;

mod cli;
mod commands;
pub mod config;
mod domain;
pub mod env;
mod filesystem;
#[cfg(test)]
mod tests_helpers;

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

    let config = read_config(&cli_args).unwrap_or_default();

    let mut env = match Env::new(
        fs.as_mut(),
        &config,
        cli_args.source.clone(),
        cli_args.target.clone(),
        &cli_args.env,
    ) {
        Ok(env) => env,
        Err(e) => {
            match e.source() {
                Some(s) => eprintln!("{e}: {s}"),
                None => eprintln!("{e}"),
            }
            exit(1)
        }
    };

    if let Err(e) = match cli_args.command {
        Commands::List(list) => list.execute(&mut env, &config),
        Commands::Install(install) => install.execute(&mut env, &config),
        Commands::Reinstall(reinstall) => reinstall.execute(&mut env, &config),
        Commands::Uninstall(uninstall) => uninstall.execute(&mut env, &config),
        Commands::Collect(collect) => collect.execute(&mut env, &config),
        Commands::Check(check) => check.execute(&mut env, &config),
    } {
        match e.source() {
            Some(s) => eprintln!("{e}: {s}"),
            None => eprintln!("{e}"),
        }

        exit(1)
    }
}

/// Reads the configuration from, in order of priority:
/// 1. the value passed with the `-c` argument
/// 2. `${XDG_CONFIG_HOME}/strow/config.yml`
/// 3. `${HOME}/.config/strow/config.yml` if `${HOME}/.config` is a directory
/// 4. `${HOME}/.strow.yml`
///
/// If no config file can be found, returns `None` unless `-c` was passed. In that case, we exit.
/// If the config file is invalid, we exit.
fn read_config(cli_args: &CliArgs) -> Option<Config> {
    let config_path = cli_args.config.as_ref();
    config_path
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("XDG_CONFIG_HOME")
                .ok()
                .map(PathBuf::from)
                .map(|mut path| {
                    path.push("strow");
                    path.push("config.yml");
                    path
                })
        })
        .or_else(|| {
            std::env::home_dir().map(|mut path| {
                if path.as_path().join(".config").is_dir() {
                    path.push(".config");
                    path.push("strow.yml");
                } else {
                    path.push(".strow.yml");
                }
                path
            })
        })
        .filter(|path| path.exists() || config_path.is_some())
        .map(|file| match config::load_config(&file) {
            Ok(config) => config,
            Err(e) => {
                match e.source() {
                    Some(s) => eprintln!("{e}: {s}"),
                    None => eprintln!("{e}"),
                }
                exit(1)
            }
        })
        .map(|mut config| {
            if let Some(mode) = cli_args.mode() {
                let _ = config.mode.insert(mode);
            }
            if cli_args.dotfiles {
                let _ = config.dotfiles.insert(true);
            }
            config
        })
}
