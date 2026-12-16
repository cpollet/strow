use crate::Env;
use crate::cli::Install;
use crate::commands::Command;
use crate::config::Config;
use crate::domain::resolve_packages;
use crate::filesystem::Filesystem;
use anyhow::Context;
use regex::Regex;
use std::io::Write;
use std::path::Path;
use std::process::{ExitStatus, Stdio};
use std::{io, process, thread};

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
        for package in &resolve_packages(&self.packages, &env.strow_home, env, config)? {
            let package_name = package
                .file_name()
                .expect("has a name")
                .display()
                .to_string();
            println!("Installing {package_name}...");

            let script = package.as_path().join("strow.d").join("pre-install");
            if env.fs.is_file(&script) {
                println!("execute {}", script.display());
                let mut command = process::Command::new(&script);
                command
                    .current_dir(package)
                    .arg(&env.home)
                    .envs(env.hooks_exec_env(config))
                    .stdout(Stdio::piped());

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
                                "{} returned non-zero status code, skipping package",
                                script.display()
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
                            "Could not execute {}, skipping package: {}",
                            script.display(),
                            e
                        );
                        continue;
                    }
                }
            }

            let ignore = Self::build_ignore_list(
                env,
                &package_name,
                &package.as_path().join("strowignore.txt"),
            );
            Self::install_dir(package, &env.home, env.fs, &ignore)?;

            let script = package.as_path().join("strow.d").join("post-install");
            if env.fs.is_file(&script) {
                println!("execute {}", script.display());
                let mut command = process::Command::new(&script);
                match command
                    .current_dir(package)
                    .arg(&env.home)
                    .envs(env.hooks_exec_env(config))
                    .status()
                {
                    Ok(status) => {
                        if !status.success() {
                            eprintln!("{} returned non-zero status code", script.display());
                        }
                    }
                    Err(e) => {
                        eprintln!("Could not execute {}: {}", script.display(), e);
                    }
                }
            }
        }

        Ok(())
    }
}

impl Install {
    fn install_dir(
        source: &Path,
        target: &Path,
        fs: &mut dyn Filesystem,
        ignores: &[Regex],
    ) -> anyhow::Result<()> {
        let entries = fs
            .read_dir(source)
            .with_context(|| format!("Failed to read source {}", source.display()))?;

        for entry in entries.iter().filter(|entry| !entry.matches_any(ignores)) {
            let source = entry.path();

            let mut target = target.to_path_buf();
            target.push(source.file_name().expect("Filename exists"));

            if fs.exists(&target) {
                if fs.is_dir(source) && fs.is_dir(&target) {
                    Self::install_dir(source, &target, fs, ignores)?;
                } else if let Ok(symlink) = fs.read_link(&target)
                    && symlink == source
                {
                    // nothing
                } else {
                    eprintln!("{} already exists", target.display());
                }
            } else if fs.is_dir(source) {
                fs.create_dir(&target)
                    .context(format!("Failed to create {}", source.display()))?;

                Self::install_dir(source, &target, fs, ignores)?;
            } else {
                fs.create_symlink(source, &target).context(format!(
                    "Failed to create symlink {} -> {}",
                    target.display(),
                    source.display()
                ))?;
            }
        }

        Ok(())
    }

    fn build_ignore_list(env: &mut Env, package_name: &str, ignorefile: &Path) -> Vec<Regex> {
        env.fs
            .is_file(ignorefile)
            .then(|| {
                env.fs
                    .read_file(ignorefile)
                    .inspect_err(|e| {
                        eprintln!("Could not read {}: {}", ignorefile.display(), e);
                    })
                    .ok()
            })
            .flatten()
            .unwrap_or_default()
            .split('\n')
            .enumerate()
            .map(|(i, s)| (i, s, ignorefile.display().to_string()))
            .chain(
                include_str!("../strowignore.txt")
                    .split('\n')
                    .enumerate()
                    .map(|(i, line)| (i, line, "hardcoded".to_string())),
            )
            .map(|(index, line, source)| (index, line.trim(), source))
            .filter(|(_, line, _)| !line.starts_with('#'))
            .map(|(index, line, source)| {
                if line.starts_with("\\#") {
                    (index, &line[1..], source)
                } else {
                    (index, line, source)
                }
            })
            .filter_map(|(i, line, source)| match line {
                "" => None,
                line => {
                    match line
                        .strip_prefix(|c| c == '^' || c == '/')
                        .map_or((line, false), |line| (line, true))
                    {
                        (line, true) => Some((
                            i,
                            format!(
                                "{}/{}/{}",
                                regex::escape(env.strow_home.display().to_string().as_str()),
                                regex::escape(package_name),
                                line.strip_prefix("/").unwrap_or(line)
                            ),
                            source,
                        )),
                        (line, false) => Some((
                            i,
                            format!(
                                "{}/{}/(.*/)*{}",
                                regex::escape(env.strow_home.display().to_string().as_str()),
                                regex::escape(package_name),
                                line.strip_prefix("/").unwrap_or(line)
                            ),
                            source,
                        )),
                    }
                }
            })
            .filter_map(|(line, pattern, source)| {
                Regex::new(&pattern)
                    .inspect_err(|e| eprintln!("Invalid pattern at line {line} in {source}: {e}"))
                    .ok()
            })
            .collect::<Vec<_>>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{Tree, assert_result, create_dirs, create_file};
    use crate::filesystem::physical::PhysicalFilesystem;
    use crate::filesystem::recording::{RecordingFilesystem, Records};
    use crate::{config, env};
    use insta::{assert_debug_snapshot, assert_snapshot};
    use std::fs;
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn test_install_creates_symlink() {
        let root = create_dirs();

        create_file(&root.source, "package/package.conf", "package.conf content").unwrap();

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
    fn test_install_creates_symlinks() {
        let root = create_dirs();

        create_file(
            &root.source,
            "package/package1.conf",
            "package1.conf content",
        )
        .unwrap();
        create_file(
            &root.source,
            "package/package2.conf",
            "package2.conf content",
        )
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
    fn test_install_skips_existing_files() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/package.conf",
            "package.conf contents",
        )
        .unwrap();
        create_file(&root.target, "package.conf", "existing file contents").unwrap();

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
    fn test_install_creates_nested_dir() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/nested/package.conf",
            "package.conf contents",
        )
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
    fn test_install_creates_symlink_in_existing_nested_dir() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/nested/package.conf",
            "package.conf contents",
        )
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
    fn test_install_reports_existing_symlink() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/package.conf",
            "package.conf contents",
        )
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
    fn test_install_skips_ignored_files() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/package.conf",
            "package.conf contents",
        )
        .unwrap();
        create_file(&root.source, "package/strow.d/ignored", "ignored contents").unwrap();
        create_file(&root.source, "package/ignored", "ignored contents").unwrap();
        create_file(&root.source, "package/root-ignored", "ignored contents").unwrap();
        create_file(
            &root.source,
            "package/root-other-ignored",
            "ignored contents",
        )
        .unwrap();
        create_file(&root.source, "package/folder/ignored", "ignored contents").unwrap();
        create_file(
            &root.source,
            "package/folder/root-ignored",
            "not ignored contents",
        )
        .unwrap();
        create_file(
            &root.source,
            "package/folder/root-other-ignored",
            "not ignored contents",
        )
        .unwrap();
        create_file(
            &root.source,
            "package/strowignore.txt",
            "ignored\n^root-ignored\n/root-other-ignored",
        )
        .unwrap();
        create_file(
            &root.source,
            "package/nested/strow.d/package.conf",
            "package.conf contents",
        )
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
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_pre_install_hook() {
        let root = create_dirs();
        let path = create_file(
            &root.source,
            "package/strow.d/pre-install",
            "#!/usr/bin/env bash\nenv | grep STROW > env",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target)
            .add_cli_env("cli_var", "cli_val")
            .add_cli_env("arch", "arch")
            .add_cli_env("desktop_env", "desktop_env")
            .add_cli_env("platform", "platform")
            .add_cli_env("distro", "distro")
            .add_cli_env("hostname", "hostname")
            .add_cli_env("target", "target")
            .add_cli_env("home", "home")
            .build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_pre_install_hook_and_skips_if_fails() {
        let root = create_dirs();
        create_file(
            &root.source,
            "package/package.conf",
            "package.conf contents",
        )
        .unwrap();
        let path = create_file(
            &root.source,
            "package/strow.d/pre-install",
            "#!/usr/bin/env bash\nexit 1",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    #[cfg(feature = "i_trust_the_code")]
    fn test_executes_post_install_hook() {
        let root = create_dirs();
        let path = create_file(
            &root.source,
            "package/strow.d/post-install",
            "#!/usr/bin/env bash\nenv | grep STROW > env",
        )
        .unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o755)).unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target)
            .add_cli_env("cli_var", "cli_val")
            .add_cli_env("arch", "arch")
            .add_cli_env("desktop_env", "desktop_env")
            .add_cli_env("platform", "platform")
            .add_cli_env("distro", "distro")
            .add_cli_env("hostname", "hostname")
            .add_cli_env("target", "target")
            .add_cli_env("home", "home")
            .build();

        Install {
            packages: vec!["package".into()],
        }
        .execute(
            &mut env,
            &config::ConfigBuilder::default()
                .with_env(config::EnvBuilder::default().add_env("cfg_var", "cfg_val"))
                .build(),
        )
        .unwrap();

        assert_result!(root.root, fs);
    }

    #[test]
    fn test_build_ignore_list() {
        let root = create_dirs();
        let ignorefile = create_file(
            &root.source,
            "package/strowignore.txt",
            r"
            ignored
            ^root-ignored
            /root-other-ignored
            folder-ignored/
            # a comment
            \#not-a-comment
            ",
        )
        .unwrap();

        let mut fs = RecordingFilesystem::from(PhysicalFilesystem);
        let mut env = env::EnvBuilder::new(&mut fs, &root.source, &root.target).build();

        let prefix = regex::escape(&root.source.display().to_string());
        let regexes = Install::build_ignore_list(&mut env, "package", &ignorefile)
            .iter()
            .map(Regex::as_str)
            .filter_map(|r| r.strip_prefix(&prefix).map(ToOwned::to_owned))
            .collect::<Vec<_>>();

        assert_debug_snapshot!(regexes);
    }
}
