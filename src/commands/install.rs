use crate::Env;
use crate::cli::Install;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::resolve_packages;
use anyhow::Context;
use std::collections::HashSet;
use std::io::Write;
use std::process::{ExitStatus, Stdio};
use std::{io, thread};

struct TeeWriter<'a, W0: Write, W1: Write> {
    w0: &'a mut W0,
    w1: &'a mut W1,
}

impl<'a, W0: Write, W1: Write> TeeWriter<'a, W0, W1> {
    fn new(w0: &'a mut W0, w1: &'a mut W1) -> Self {
        Self { w0, w1 }
    }
}

impl<'a, W0: Write, W1: Write> Write for TeeWriter<'a, W0, W1> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // We have to use write_all() otherwise what happens if different
        // amounts are written?
        self.w0.write_all(buf)?;
        self.w1.write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.w0.flush()?;
        self.w1.flush()?;
        Ok(())
    }
}

impl Command for Install {
    fn execute(self, env: &mut Env, config: &Config) -> anyhow::Result<()> {
        for package in resolve_packages(&self.packages, &env.source, env.fs)? {
            println!(
                "Installing {package_name}...",
                package_name = package.name()
            );

            let config = match package.local_config(env.fs, config) {
                Ok(config) => config,
                Err(e) => {
                    match e.source() {
                        Some(s) => {
                            eprintln!(
                                "Skipping {package_name}: {e}; {s}",
                                package_name = package.name(),
                            );
                        }
                        None => {
                            eprintln!(
                                "Skipping {package_name}: {e}",
                                package_name = package.name()
                            );
                        }
                    }
                    continue;
                }
            };

            if let Some(mut command) = package.pre_install(env, &config) {
                println!("execute {command}");
                command.stdout(Stdio::piped());

                let mut child = command.spawn().context("failed to execute process")?;
                let mut child_stdout = child.stdout.take().expect("logic error getting stdout");
                let process_result = thread::scope(|s| {
                    let stdout_thread = s.spawn(|| -> io::Result<Vec<u8>> {
                        let stdout = io::stdout();
                        let mut stdout = stdout.lock();
                        let mut stdout_log = Vec::<u8>::new();
                        let mut tee = TeeWriter::new(&mut stdout, &mut stdout_log);
                        io::copy(&mut child_stdout, &mut tee)?;
                        Ok(stdout_log)
                    });

                    let status = child.wait().expect("child wasn't running");

                    let stdout_log = stdout_thread.join().expect("stdout thread panicked")?;

                    Ok::<(ExitStatus, Vec<u8>), anyhow::Error>((status, stdout_log))
                });

                match process_result {
                    Ok((status, stdout, ..)) => {
                        if !status.success() {
                            println!(
                                "{command} returned non-zero status code, skipping {package_name}",
                                package_name = package.name()
                            );
                            continue;
                        }
                        for line in str::from_utf8(&stdout)
                            .expect("stdout is utf-8")
                            .split('\n')
                            .filter_map(|l| l.strip_prefix("strow:"))
                        {
                            if let Some((cmd, args)) = line.split_once(':') {
                                match cmd {
                                    "link" => {
                                        todo!("parse args")
                                    }
                                    other => eprintln!("Unknown command {other}"),
                                }
                            } else {
                                eprintln!("Missing command");
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!(
                            "Could not execute {command}, skipping package {package_name}: {e}",
                            package_name = package.name(),
                        );
                        continue;
                    }
                }
            }

            let fileset = package.collect_files(env, &config)?;
            let mut directories = HashSet::with_capacity(fileset.len());

            for file in fileset.iter() {
                if env.fs.exists(&file.target) {
                    if !env.fs.are_same(&file.target, &file.source) {
                        eprintln!(
                            "{} already exists and is different; skipping",
                            file.target.display()
                        );
                    }
                    continue;
                }

                let target_dir = file.target.parent().expect("the file is in a directory");

                if !directories.contains(target_dir) {
                    if !env.fs.is_dir(target_dir)
                        && let Err(e) = env.fs.create_dir(target_dir)
                    {
                        eprintln!(
                            "Failed to install {} -> {}: could not create {}: {e}",
                            file.target.display(),
                            file.source.display(),
                            target_dir.display()
                        );
                        continue;
                    }

                    directories.insert(target_dir);
                }

                if let Err(e) = file.mode.apply(&file.source, &file.target, env.fs) {
                    eprintln!(
                        "Failed to install {} -> {}: {e}",
                        file.target.display(),
                        file.source.display()
                    );
                }
            }

            if let Some(mut command) = package.post_install(env, &config) {
                println!("execute {command}");
                match command.status() {
                    Ok(status) => {
                        if !status.success() {
                            eprintln!("{command} returned non-zero status code");
                        }
                    }
                    Err(e) => {
                        eprintln!("Could not execute {command}: {e}");
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::assert_result;
    use crate::config::{ConfigBuilder, Mode};
    use crate::env;
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use crate::tests_helpers::Dirs;
    use crate::tests_helpers::Tree;
    use insta::assert_snapshot;

    #[test]
    fn test_install_creates_symlink() {
        let root = Dirs::new();

        root.create_source_file("package/package.conf", "package.conf content")
            .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_install_creates_hardlink() {
        let root = Dirs::new();

        root.create_source_file("package/package.conf", "package.conf content")
            .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &ConfigBuilder::default().with_mode(Mode::Hardlink).build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_install_creates_copy() {
        let root = Dirs::new();

        root.create_source_file("package/package.conf", "package.conf content")
            .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &ConfigBuilder::default().with_mode(Mode::Copy).build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_install_skips_existing_files() {
        let root = Dirs::new();
        root.create_source_file("package/package.conf", "package.conf contents")
            .unwrap();
        root.create_target_file("package.conf", "existing file contents")
            .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_install_reports_existing_identical_files() {
        let root = Dirs::new();
        root.create_source_file("package/package.conf", "package.conf contents")
            .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_install_fails_create_directory() {
        let root = Dirs::new();
        root.create_source_file("package/dir/package.conf", "package.conf contents")
            .unwrap();
        root.create_target_file("dir", "existing file").unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();
        Install {
            packages: vec!["package".into()],
        }
        .execute(&mut env, &Config::default())
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_pre_install_hook() {
        let root = Dirs::new();
        let path = root
            .create_source_file(
                "package/strow.d/pre_install",
                "#!/usr/bin/env bash\nenv | grep STROW | sort> env",
            )
            .unwrap();
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target)
            .add_cli_env("cli_var", "cli_val")
            .add_cli_env("arch", "arch")
            .add_cli_env("desktop_env", "desktop_env")
            .add_cli_env("platform", "platform")
            .add_cli_env("distro", "distro")
            .add_cli_env("hostname", "hostname")
            .add_cli_env("source", "source")
            .add_cli_env("target", "target")
            .add_cli_env("home", "home")
            .build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &ConfigBuilder::default()
                .with_env(crate::config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_pre_install_hook_and_skips_if_fails() {
        let root = Dirs::new();
        root.create_source_file("package/package.conf", "package.conf contents")
            .unwrap();
        let path = root
            .create_source_file("package/strow.d/pre_install", "#!/usr/bin/env bash\nexit 1")
            .unwrap();
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &ConfigBuilder::default()
                .with_env(crate::config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_post_install_hook() {
        let root = Dirs::new();
        let path = root
            .create_source_file(
                "package/strow.d/post_install",
                "#!/usr/bin/env bash\nenv | grep STROW | sort > env",
            )
            .unwrap();
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))
            .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target)
            .add_cli_env("cli_var", "cli_val")
            .add_cli_env("arch", "arch")
            .add_cli_env("desktop_env", "desktop_env")
            .add_cli_env("platform", "platform")
            .add_cli_env("distro", "distro")
            .add_cli_env("hostname", "hostname")
            .add_cli_env("source", "source")
            .add_cli_env("target", "target")
            .add_cli_env("home", "home")
            .build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &ConfigBuilder::default()
                .with_env(crate::config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }
}
